use sqlx::MySqlPool;
use sqlx::migrate::Migrator;
use std::collections::{HashMap, HashSet};

/// Embedded SQLx migrator compiled from `crates/suki-backend/migrations`.
pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// Expected minimum grants for the API runtime database identity.
pub const ALLOWED_RUNTIME_PRIVILEGES: &[&str] = &["USAGE", "SELECT", "INSERT", "UPDATE", "DELETE"];
pub const REQUIRED_RUNTIME_DML_PRIVILEGES: &[&str] = &["SELECT", "INSERT", "UPDATE", "DELETE"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedMigrationRow {
    pub version: i64,
    pub checksum: Vec<u8>,
    pub success: bool,
}

/// Validates that every non-down migration in `expected` has been applied cleanly
/// and matches its recorded checksum, without executing any DDL.
pub fn verify_applied_rows(
    applied: &[AppliedMigrationRow],
    expected: &Migrator,
) -> Result<(), String> {
    if let Some(failed) = applied.iter().find(|row| !row.success) {
        return Err(format!(
            "Failed database migration version {} detected in _sqlx_migrations; inspect schema state and restore a pre-upgrade backup before running suki-migrate (never grant DDL privileges to the runtime DATABASE_URL account)",
            failed.version
        ));
    }

    let by_version: HashMap<i64, &[u8]> = applied
        .iter()
        .map(|row| (row.version, row.checksum.as_slice()))
        .collect();

    let expected_versions: HashSet<i64> = expected
        .iter()
        .filter(|m| !m.migration_type.is_down_migration())
        .map(|m| m.version)
        .collect();

    for row in applied {
        if !expected_versions.contains(&row.version) {
            return Err(format!(
                "Applied database migration version {} is not known to this suki-api binary; deploy the matching suki-api release for this schema",
                row.version
            ));
        }
    }

    for migration in expected
        .iter()
        .filter(|m| !m.migration_type.is_down_migration())
    {
        match by_version.get(&migration.version) {
            None => {
                return Err(format!(
                    "Pending database migration {} ({}) has not been applied; run suki-migrate with MIGRATION_DATABASE_URL before starting suki-api",
                    migration.version, migration.description
                ));
            }
            Some(checksum) if *checksum != migration.checksum.as_ref() => {
                return Err(format!(
                    "Applied migration {} ({}) checksum differs from expected schema; verify deployed suki-api matches the migrated database",
                    migration.version, migration.description
                ));
            }
            Some(_) => {}
        }
    }

    Ok(())
}

/// Read-only startup check executed by `suki-api` (`SELECT` only on `_sqlx_migrations`).
pub async fn verify_migrations_applied(db: &MySqlPool) -> Result<(), String> {
    let rows = match sqlx::query_as::<_, (i64, Vec<u8>, bool)>(
        "SELECT version, checksum, success FROM _sqlx_migrations ORDER BY version",
    )
    .fetch_all(db)
    .await
    {
        Ok(rows) => rows,
        Err(sqlx::Error::Database(db_err))
            if db_err.code().as_deref() == Some("42S02")
                || db_err.code().as_deref() == Some("1146") =>
        {
            return Err(
                "Database schema is not initialized (_sqlx_migrations missing); run suki-migrate with MIGRATION_DATABASE_URL before starting suki-api".into(),
            );
        }
        Err(error) => {
            return Err(format!(
                "Failed to verify applied database migrations: {error}"
            ));
        }
    };

    let applied: Vec<AppliedMigrationRow> = rows
        .into_iter()
        .map(|(version, checksum, success)| AppliedMigrationRow {
            version,
            checksum,
            success,
        })
        .collect();

    verify_applied_rows(&applied, &MIGRATOR)
}

fn normalize_grant_schema_target(target_scope: &str) -> Option<String> {
    let schema_part = target_scope.trim().strip_suffix(".*")?;
    let unquoted = schema_part.trim().trim_matches('`').replace("\\_", "_");
    if unquoted.is_empty() || unquoted.contains('%') || unquoted.contains('.') {
        return None;
    }
    Some(unquoted.to_ascii_lowercase())
}

/// Validates `SHOW GRANTS FOR CURRENT_USER()` output against strict DML-only grants
/// scoped specifically to `expected_schema`.
pub fn validate_runtime_grant_lines(
    grants: &[String],
    expected_schema: &str,
) -> Result<(), String> {
    if grants.is_empty() {
        return Err("SHOW GRANTS FOR CURRENT_USER() returned no grant rows".into());
    }

    let expected_schema_norm = expected_schema
        .trim()
        .trim_matches('`')
        .to_ascii_lowercase();
    if expected_schema_norm.is_empty() {
        return Err("Expected application schema name must not be empty".into());
    }

    let mut matched_schema_dml: HashSet<String> = HashSet::new();

    for raw in grants {
        let upper = raw.trim().to_ascii_uppercase();
        if upper.contains("WITH GRANT OPTION") {
            return Err(format!(
                "Runtime database identity must not hold GRANT OPTION: {raw}"
            ));
        }
        let Some(after_grant) = upper.strip_prefix("GRANT ") else {
            continue;
        };
        let Some((priv_part, on_part)) = after_grant.split_once(" ON ") else {
            return Err(format!("Unrecognized GRANT format: {raw}"));
        };
        let target_scope = on_part.split(" TO ").next().unwrap_or("").trim();
        let is_global_scope = target_scope == "*.*";

        for token in priv_part.split(',') {
            let privilege = token.trim();
            if privilege.is_empty() {
                continue;
            }
            if !ALLOWED_RUNTIME_PRIVILEGES.contains(&privilege) {
                return Err(format!(
                    "Disallowed privilege '{privilege}' found on runtime database identity: {raw}"
                ));
            }
            if privilege != "USAGE" {
                if is_global_scope {
                    return Err(format!(
                        "Runtime database identity must not hold global '{privilege}' on *.*: {raw}"
                    ));
                }
                if normalize_grant_schema_target(target_scope).as_deref()
                    == Some(expected_schema_norm.as_str())
                {
                    matched_schema_dml.insert(privilege.to_owned());
                }
            }
        }
    }

    let has_complete_dml_schema = REQUIRED_RUNTIME_DML_PRIVILEGES
        .iter()
        .all(|required| matched_schema_dml.contains(*required));
    if !has_complete_dml_schema {
        return Err(format!(
            "Runtime database identity must hold all of SELECT, INSERT, UPDATE, and DELETE on `{expected_schema_norm}.*`"
        ));
    }

    Ok(())
}

fn is_access_denied(error: &sqlx::Error) -> bool {
    let sqlx::Error::Database(db_err) = error else {
        return false;
    };
    let code = db_err.code().unwrap_or_default();
    if matches!(
        code.as_ref(),
        "42000" | "1044" | "1142" | "1227" | "1370" | "1419"
    ) {
        return true;
    }
    let msg = db_err.message().to_ascii_lowercase();
    msg.contains("command denied") || msg.contains("access denied") || msg.contains("privilege")
}

/// Verifies both `SHOW GRANTS` and live negative DDL probes fail with access denied
/// for the runtime `DATABASE_URL` identity.
pub async fn verify_runtime_least_privilege(db: &MySqlPool) -> Result<(), String> {
    let active_db: Option<String> = sqlx::query_scalar("SELECT DATABASE()")
        .fetch_one(db)
        .await
        .map_err(|e| format!("Failed to inspect active database schema: {e}"))?;
    let expected_schema = active_db
        .filter(|name| !name.trim().is_empty())
        .ok_or_else(|| "DATABASE_URL must select a target application schema".to_string())?;

    let grant_rows: Vec<String> = sqlx::query_scalar("SHOW GRANTS FOR CURRENT_USER()")
        .fetch_all(db)
        .await
        .map_err(|e| format!("Failed to inspect runtime grants: {e}"))?;
    validate_runtime_grant_lines(&grant_rows, &expected_schema)?;

    let probes: &[(&str, &str, Option<&str>)] = &[
        (
            "CREATE TABLE",
            "CREATE TABLE `_suki_priv_probe_create` (id INT)",
            Some("DROP TABLE IF EXISTS `_suki_priv_probe_create`"),
        ),
        (
            "ALTER TABLE",
            "ALTER TABLE `_suki_priv_probe_existing` ADD COLUMN probe_col INT",
            None,
        ),
        ("DROP TABLE", "DROP TABLE `_suki_priv_probe_existing`", None),
        (
            "CREATE VIEW",
            "CREATE VIEW `_suki_priv_probe_view` AS SELECT 1",
            Some("DROP VIEW IF EXISTS `_suki_priv_probe_view`"),
        ),
        (
            "CREATE PROCEDURE",
            "CREATE PROCEDURE `_suki_priv_probe_proc`() BEGIN SELECT 1; END",
            Some("DROP PROCEDURE IF EXISTS `_suki_priv_probe_proc`"),
        ),
        (
            "CREATE TRIGGER",
            "CREATE TRIGGER `_suki_priv_probe_trig` BEFORE INSERT ON `_sqlx_migrations` FOR EACH ROW BEGIN END",
            Some("DROP TRIGGER IF EXISTS `_suki_priv_probe_trig`"),
        ),
    ];

    for &(op, stmt, cleanup) in probes {
        match sqlx::query(stmt).execute(db).await {
            Ok(_) => {
                if let Some(drop_stmt) = cleanup {
                    let _ = sqlx::query(drop_stmt).execute(db).await;
                }
                return Err(format!(
                    "Runtime database identity unexpectedly succeeded at {op}"
                ));
            }
            Err(err) if is_access_denied(&err) => {}
            Err(err) => {
                return Err(format!(
                    "Runtime database identity was not denied {op} privilege: {err}"
                ));
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{AppliedMigrationRow, MIGRATOR, validate_runtime_grant_lines, verify_applied_rows};

    fn expected_applied() -> Vec<AppliedMigrationRow> {
        MIGRATOR
            .iter()
            .filter(|m| !m.migration_type.is_down_migration())
            .map(|m| AppliedMigrationRow {
                version: m.version,
                checksum: m.checksum.as_ref().to_vec(),
                success: true,
            })
            .collect()
    }

    #[test]
    fn verify_applied_rows_accepts_complete_matching_schema() {
        let rows = expected_applied();
        assert!(!rows.is_empty());
        assert!(verify_applied_rows(&rows, &MIGRATOR).is_ok());
    }

    #[test]
    fn verify_applied_rows_rejects_pending_migration() {
        let mut rows = expected_applied();
        rows.pop();
        let err = verify_applied_rows(&rows, &MIGRATOR).unwrap_err();
        assert!(err.contains("Pending database migration"));
    }

    #[test]
    fn verify_applied_rows_rejects_failed_migration() {
        let mut rows = expected_applied();
        rows[0].success = false;
        let err = verify_applied_rows(&rows, &MIGRATOR).unwrap_err();
        assert!(err.contains("Failed database migration"));
    }

    #[test]
    fn verify_applied_rows_rejects_checksum_mismatch() {
        let mut rows = expected_applied();
        rows[0].checksum[0] ^= 0xff;
        let err = verify_applied_rows(&rows, &MIGRATOR).unwrap_err();
        assert!(err.contains("checksum differs"));
    }

    #[test]
    fn verify_applied_rows_rejects_unknown_newer_migration() {
        let mut rows = expected_applied();
        rows.push(AppliedMigrationRow {
            version: 999999,
            checksum: vec![1, 2, 3],
            success: true,
        });
        let err = verify_applied_rows(&rows, &MIGRATOR).unwrap_err();
        assert!(err.contains("not known to this suki-api binary"));
    }

    #[test]
    fn runtime_grants_accept_dml_only_and_reject_broad_or_ddl_grants() {
        let valid = vec![
            "GRANT USAGE ON *.* TO `suki`@`127.0.0.1` IDENTIFIED BY PASSWORD '*ABC'".into(),
            "GRANT SELECT, INSERT, UPDATE, DELETE ON `suki`.* TO `suki`@`127.0.0.1`".into(),
        ];
        assert!(validate_runtime_grant_lines(&valid, "suki").is_ok());

        for bad in [
            "GRANT ALL PRIVILEGES ON `suki`.* TO `suki`@`127.0.0.1`",
            "GRANT SELECT ON `suki`.* TO `suki`@`127.0.0.1`",
            "GRANT SELECT, INSERT, UPDATE ON `suki`.* TO `suki`@`127.0.0.1`",
            "GRANT SELECT, INSERT, UPDATE, DELETE, CREATE, ALTER ON `suki`.* TO `suki`@`127.0.0.1`",
            "GRANT SELECT, TRIGGER ON `suki`.* TO `suki`@`127.0.0.1`",
            "GRANT SELECT ON *.* TO `suki`@`127.0.0.1`",
            "GRANT SELECT, INSERT, UPDATE, DELETE ON `suki`.* TO `suki`@`127.0.0.1` WITH GRANT OPTION",
            "GRANT SELECT, INSERT, UPDATE, DELETE ON `suki`.`users` TO `suki`@`127.0.0.1`",
        ] {
            assert!(
                validate_runtime_grant_lines(&[bad.to_string()], "suki").is_err(),
                "expected grant line to be rejected: {bad}"
            );
        }
    }

    #[test]
    fn runtime_grants_reject_different_schema_and_split_schema_grants() {
        let wrong_schema = vec![
            "GRANT SELECT, INSERT, UPDATE, DELETE ON `other_db`.* TO `suki`@`127.0.0.1`".into(),
        ];
        assert!(
            validate_runtime_grant_lines(&wrong_schema, "suki").is_err(),
            "grants scoped to another database must be rejected"
        );

        let split_schemas = vec![
            "GRANT SELECT, INSERT ON `suki`.* TO `suki`@`127.0.0.1`".into(),
            "GRANT UPDATE, DELETE ON `other_db`.* TO `suki`@`127.0.0.1`".into(),
        ];
        assert!(
            validate_runtime_grant_lines(&split_schemas, "suki").is_err(),
            "DML privileges split across schemas must be rejected"
        );

        let valid_with_escaped_underscore = vec![
            "GRANT SELECT, INSERT, UPDATE, DELETE ON `suki\\_app`.* TO `suki`@`127.0.0.1`".into(),
        ];
        assert!(validate_runtime_grant_lines(&valid_with_escaped_underscore, "suki_app").is_ok());
    }
}
