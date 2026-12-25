use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_CNF_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempCnfFile {
    path: PathBuf,
}

impl TempCnfFile {
    fn create(prefix: &str, contents: &str) -> Self {
        let seq = TEMP_CNF_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("{prefix}-{}-{seq}.cnf", std::process::id()));

        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }

        let mut file = opts.open(&path).expect("create temporary cnf file");
        let guard = Self { path };
        file.write_all(contents.as_bytes())
            .expect("write temporary cnf file");
        file.sync_all().expect("sync temporary cnf file");
        guard
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempCnfFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn quote_mysql_ident(ident: &str) -> String {
    format!("`{}`", ident.replace('`', "``"))
}

async fn assert_test_database(pool: &sqlx::MySqlPool, expected_db_name: &str) {
    let active_db: Option<String> = sqlx::query_scalar("SELECT DATABASE()")
        .fetch_one(pool)
        .await
        .expect("query active database");
    let active_db = active_db.expect("active database must be selected");
    assert!(
        active_db.ends_with("_test"),
        "Test database must end in _test, got `{active_db}`"
    );
    assert_eq!(
        active_db, expected_db_name,
        "Connected database `{active_db}` did not match TEST_DATABASE_URL `{expected_db_name}`"
    );
}

async fn reset_test_schema(pool: &sqlx::MySqlPool, expected_db_name: &str) {
    assert_test_database(pool, expected_db_name).await;
    let mut conn = pool.acquire().await.expect("acquire reset connection");

    sqlx::query("SET FOREIGN_KEY_CHECKS = 0")
        .execute(&mut *conn)
        .await
        .expect("disable foreign key checks");

    let objects: Vec<(String, String)> = sqlx::query_as(
        "SELECT CAST(TABLE_NAME AS CHAR), CAST(TABLE_TYPE AS CHAR) \
         FROM information_schema.TABLES \
         WHERE TABLE_SCHEMA = DATABASE()",
    )
    .fetch_all(&mut *conn)
    .await
    .expect("list schema tables and views");

    for (name, table_type) in objects {
        let quoted = quote_mysql_ident(&name);
        let stmt = if table_type == "VIEW" {
            format!("DROP VIEW IF EXISTS {quoted}")
        } else {
            format!("DROP TABLE IF EXISTS {quoted}")
        };
        sqlx::query(sqlx::AssertSqlSafe(stmt.clone()))
            .execute(&mut *conn)
            .await
            .unwrap_or_else(|e| panic!("failed `{stmt}`: {e}"));
    }

    let routines: Vec<(String, String)> = sqlx::query_as(
        "SELECT CAST(ROUTINE_NAME AS CHAR), CAST(ROUTINE_TYPE AS CHAR) \
         FROM information_schema.ROUTINES \
         WHERE ROUTINE_SCHEMA = DATABASE()",
    )
    .fetch_all(&mut *conn)
    .await
    .expect("list schema routines");

    for (name, routine_type) in routines {
        let quoted = quote_mysql_ident(&name);
        let stmt = if routine_type == "FUNCTION" {
            format!("DROP FUNCTION IF EXISTS {quoted}")
        } else {
            format!("DROP PROCEDURE IF EXISTS {quoted}")
        };
        sqlx::query(sqlx::AssertSqlSafe(stmt.clone()))
            .execute(&mut *conn)
            .await
            .unwrap_or_else(|e| panic!("failed `{stmt}`: {e}"));
    }

    let events: Vec<String> = sqlx::query_scalar(
        "SELECT CAST(EVENT_NAME AS CHAR) \
         FROM information_schema.EVENTS \
         WHERE EVENT_SCHEMA = DATABASE()",
    )
    .fetch_all(&mut *conn)
    .await
    .expect("list schema events");

    for name in events {
        let stmt = format!("DROP EVENT IF EXISTS {}", quote_mysql_ident(&name));
        sqlx::query(sqlx::AssertSqlSafe(stmt.clone()))
            .execute(&mut *conn)
            .await
            .unwrap_or_else(|e| panic!("failed `{stmt}`: {e}"));
    }

    sqlx::query("SET FOREIGN_KEY_CHECKS = 1")
        .execute(&mut *conn)
        .await
        .expect("re-enable foreign key checks");
}

struct TestSchemaGuard<'a> {
    rt: &'a tokio::runtime::Runtime,
    pool: &'a sqlx::MySqlPool,
    db_name: String,
    active: bool,
}

impl<'a> TestSchemaGuard<'a> {
    fn new(rt: &'a tokio::runtime::Runtime, pool: &'a sqlx::MySqlPool, db_name: &str) -> Self {
        Self {
            rt,
            pool,
            db_name: db_name.to_string(),
            active: true,
        }
    }

    fn defuse(&mut self) {
        self.active = false;
    }
}

impl Drop for TestSchemaGuard<'_> {
    fn drop(&mut self) {
        if self.active {
            self.rt
                .block_on(reset_test_schema(self.pool, &self.db_name));
        }
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf()
}

fn review_script_path() -> PathBuf {
    repo_root().join("crates/suki-backend/scripts/security-review-check.sh")
}

#[test]
fn recurring_security_review_process_documents_all_required_domains() {
    let doc = std::fs::read_to_string(repo_root().join("docs/RECURRING_SECURITY_REVIEWS.md"))
        .expect("read docs/RECURRING_SECURITY_REVIEWS.md");

    for required in [
        "P3-SEC-004",
        "Weekly",
        "Monthly",
        "Quarterly",
        "Primary Owner",
        "Backup Reviewer",
        "ADMIN_EMAILS",
        "/api/admin/users",
        "SUKI_INTEGRITY_KEY",
        "check-ingress-exposure.sh",
        "/api/admin/payments/pending",
        "/api/admin/reports",
        "restore-test.sh",
        "security-review-check.sh --strict",
        "/api/admin/orders/{id}/integrity",
    ] {
        assert!(
            doc.contains(required),
            "docs/RECURRING_SECURITY_REVIEWS.md must document `{required}`"
        );
    }
}

#[test]
fn security_review_script_validates_inputs_and_avoids_pii_columns() {
    let script_path = review_script_path();
    let script_body = std::fs::read_to_string(&script_path).expect("read review script");
    let query_lines: Vec<&str> = script_body
        .lines()
        .filter(|line| line.contains("run_query"))
        .collect();
    assert!(!query_lines.is_empty(), "expected SQL queries in script");

    for line in &query_lines {
        for forbidden_column in ["email", "phone", "reference", "password", "lat", "lng"] {
            assert!(
                !line.contains(forbidden_column),
                "review SQL line must not query `{forbidden_column}`: {line}"
            );
        }
    }

    let help = Command::new("bash")
        .arg(&script_path)
        .arg("--help")
        .output()
        .expect("execute --help");
    assert!(
        help.status.success(),
        "--help failed: {}",
        String::from_utf8_lossy(&help.stderr)
    );

    let temp_cnf = TempCnfFile::create("suki-review-check-dummy", "[client]\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(temp_cnf.path())
            .expect("stat dummy cnf")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600, "temporary cnf must have mode 0600");
    }
    let temp_cnf_path = temp_cnf.path().to_path_buf();

    let bad_db = Command::new("bash")
        .arg(&script_path)
        .env("MYSQL_CNF", temp_cnf.path())
        .env("DATABASE_NAME", "suki;DROP TABLE users")
        .output()
        .expect("execute invalid DATABASE_NAME check");
    drop(temp_cnf);
    assert!(
        !temp_cnf_path.exists(),
        "temporary cnf must be deleted on drop"
    );

    assert_eq!(bad_db.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&bad_db.stderr).contains("DATABASE_NAME"),
        "expected DATABASE_NAME validation error"
    );

    let missing_cnf = Command::new("bash")
        .arg(&script_path)
        .env("MYSQL_CNF", "/nonexistent/suki-readonly.cnf")
        .env("DATABASE_NAME", "suki")
        .output()
        .expect("execute unreadable MYSQL_CNF check");
    assert_eq!(missing_cnf.status.code(), Some(2));
}

#[test]
#[ignore = "requires TEST_DATABASE_URL and mariadb CLI client"]
fn security_review_script_detects_unsealed_integrity_rows_on_mariadb() {
    let database_url = std::env::var("TEST_DATABASE_URL")
        .expect("TEST_DATABASE_URL must be set for ignored MariaDB review test");
    let parsed = reqwest::Url::parse(&database_url).expect("valid TEST_DATABASE_URL");
    let host = parsed.host_str().unwrap_or("127.0.0.1");
    let port = parsed.port().unwrap_or(3306);
    let user = parsed.username();
    let password = parsed.password();
    let db_name = parsed.path().trim_start_matches('/');
    assert!(!db_name.is_empty(), "database name missing in URL");
    assert!(
        db_name.ends_with("_test"),
        "TEST_DATABASE_URL database must end in _test, got `{db_name}`"
    );
    assert!(
        db_name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_'),
        "TEST_DATABASE_URL database must match [a-zA-Z0-9_]+, got `{db_name}`"
    );

    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let pool = rt.block_on(async {
        let pool = sqlx::MySqlPool::connect(&database_url)
            .await
            .expect("connect MariaDB");
        assert_test_database(&pool, db_name).await;
        reset_test_schema(&pool, db_name).await;
        pool
    });
    let mut schema_guard = TestSchemaGuard::new(&rt, &pool, db_name);

    rt.block_on(async {
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .expect("run migrations");
        let now = 1_700_000_000_i64;
        sqlx::query(
            "INSERT INTO users(id,name,email,phone,password_hash,role,status,created_at) VALUES (?,?,?,?,?,?,?,?)",
        )
        .bind("admin-review-1")
        .bind("Review Admin")
        .bind("review-admin@suki.invalid")
        .bind("09170000001")
        .bind("synthetic-hash")
        .bind("admin")
        .bind("active")
        .bind(now)
        .execute(&pool)
        .await
        .expect("insert synthetic admin");
    });

    let mut cnf_contents = format!("[client]\nhost={host}\nport={port}\n");
    if !user.is_empty() {
        cnf_contents.push_str(&format!("user={user}\n"));
    }
    if let Some(password) = password {
        cnf_contents.push_str(&format!("password={password}\n"));
    }
    let cnf_file = TempCnfFile::create("suki-review-live", &cnf_contents);

    let script_path = review_script_path();
    let clean = Command::new("bash")
        .arg(&script_path)
        .arg("--strict")
        .env("MYSQL_CNF", cnf_file.path())
        .env("DATABASE_NAME", db_name)
        .output()
        .expect("run strict review check");
    assert!(
        clean.status.success(),
        "expected clean strict review check to succeed, stderr: {}",
        String::from_utf8_lossy(&clean.stderr)
    );
    let stdout = String::from_utf8_lossy(&clean.stdout);
    assert!(stdout.contains("active_admins=1"));
    assert!(stdout.contains("unsealed_order_integrity_rows=0"));

    // Insert a synthetic customer and order (triggers stage an unsealed order_integrity row).
    rt.block_on(async {
        let now = 1_700_000_001_i64;
        sqlx::query(
            "INSERT INTO users(id,name,email,phone,password_hash,role,status,created_at) VALUES (?,?,?,?,?,?,?,?)",
        )
        .bind("cust-review-1")
        .bind("Review Customer")
        .bind("review-cust@suki.invalid")
        .bind("09170000002")
        .bind("synthetic-hash")
        .bind("customer")
        .bind("active")
        .bind(now)
        .execute(&pool)
        .await
        .expect("insert synthetic customer");

        sqlx::query(
            "INSERT INTO orders(id,customer_id,status,payment_status,delivery_address_encrypted,distance_meters,delivery_fee_centavos,goods_subtotal_centavos,total_amount_centavos_encrypted,authorized_goods_centavos,idempotency_key,request_hash,created_at,updated_at) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
        )
        .bind("ord-review-1")
        .bind("cust-review-1")
        .bind("awaiting_payment")
        .bind("awaiting_payment")
        .bind(b"synthetic-encrypted-address".as_slice())
        .bind(1000_i64)
        .bind(6000_i64)
        .bind(45000_i64)
        .bind(b"synthetic-encrypted-total".as_slice())
        .bind(45000_i64)
        .bind("idem-review-1")
        .bind("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        .bind(now)
        .bind(now)
        .execute(&pool)
        .await
        .expect("insert synthetic order triggering unsealed integrity row");
    });

    let failed = Command::new("bash")
        .arg(&script_path)
        .arg("--strict")
        .env("MYSQL_CNF", cnf_file.path())
        .env("DATABASE_NAME", db_name)
        .output()
        .expect("run strict review check expecting failure");
    drop(cnf_file);

    assert_eq!(failed.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&failed.stderr).contains("unsealed order_integrity"),
        "expected unsealed order_integrity failure, got: {}",
        String::from_utf8_lossy(&failed.stderr)
    );

    rt.block_on(reset_test_schema(&pool, db_name));
    schema_guard.defuse();
}
