use sqlx::mysql::MySqlPoolOptions;
use std::sync::Arc;
use suki_api::auth::{AdminEmails, bootstrap};
use suki_api::protected::FieldCipher;
use suki_api::schema::{MIGRATOR, verify_migrations_applied, verify_runtime_least_privilege};
use uuid::Uuid;

async fn run_test_body(
    mig_url: &str,
    app_url: &str,
    maint_url: &str,
    customer_id: &str,
    order_id: &str,
) -> Result<(), String> {
    let app_pool = MySqlPoolOptions::new()
        .max_connections(4)
        .connect(app_url)
        .await
        .map_err(|e| format!("connect app_pool: {e}"))?;
    let mig_pool = MySqlPoolOptions::new()
        .max_connections(4)
        .connect(mig_url)
        .await
        .map_err(|e| format!("connect mig_pool: {e}"))?;

    // Before migrations run, the DML-only runtime identity fails the read-only check.
    assert!(
        verify_migrations_applied(&app_pool).await.is_err(),
        "runtime startup must fail before migrations are applied"
    );

    // Apply all migrations strictly with the dedicated migration identity.
    MIGRATOR
        .run(&mig_pool)
        .await
        .map_err(|e| format!("run migrations as migrator: {e}"))?;

    // Now the DML-only runtime identity passes read-only migration verification,
    // key-validation backfill, bootstrap, and negative DDL/trigger checks.
    verify_migrations_applied(&app_pool).await?;
    verify_runtime_least_privilege(&app_pool).await?;

    let field_cipher = Arc::new(
        FieldCipher::from_hex(&"ab".repeat(32)).map_err(|e| format!("field cipher: {e}"))?,
    );
    suki_api::protected::backfill(&app_pool, &field_cipher)
        .await
        .map_err(|e| format!("backfill: {e:?}"))?;
    bootstrap(&app_pool, &AdminEmails::default())
        .await
        .map_err(|e| format!("bootstrap: {e}"))?;

    // Exercise DML + migration-defined triggers (`protected_order_insert` and `integrity_orders_insert`)
    // using only SELECT, INSERT, UPDATE, DELETE on the runtime user.
    sqlx::query(
        "INSERT INTO users(id, name, email, phone, password_hash, role, status, created_at) \
         VALUES (?, 'Priv Test', 'priv@test.local', '+639170000000', 'hash', 'customer', 'active', 1700000000)",
    )
    .bind(customer_id)
    .execute(&app_pool)
    .await
    .map_err(|e| format!("insert user: {e}"))?;

    // Placeholder sealed payload bytes exercise `protected_order_insert` and `integrity_orders_insert` triggers.
    let sealed_address = vec![1_u8; 32];
    let sealed_total = vec![1_u8; 32];

    sqlx::query(
        "INSERT INTO orders(\
            id, customer_id, status, payment_status, distance_meters, delivery_fee_centavos, \
            goods_subtotal_centavos, authorized_goods_centavos, idempotency_key, request_hash, \
            created_at, updated_at, delivery_address_encrypted, total_amount_centavos_encrypted\
         ) VALUES (?, ?, 'awaiting_payment', 'awaiting_payment', 1200, 6000, 45000, 45000, 'priv-idem-1', 'reqhash', 1700000000, 1700000000, ?, ?)",
    )
    .bind(order_id)
    .bind(customer_id)
    .bind(sealed_address)
    .bind(sealed_total)
    .execute(&app_pool)
    .await
    .map_err(|e| format!("insert order: {e}"))?;

    let integrity_rows: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM order_integrity WHERE order_id = ?")
            .bind(order_id)
            .fetch_one(&app_pool)
            .await
            .map_err(|e| format!("select order_integrity: {e}"))?;
    assert_eq!(integrity_rows, 1);

    sqlx::query("DELETE FROM delivery_locations WHERE order_id = ?")
        .bind(order_id)
        .execute(&app_pool)
        .await
        .map_err(|e| format!("delete delivery_locations: {e}"))?;

    // Verify the maintenance account can execute `prune_expired_records()` while the runtime account cannot.
    let maint_pool = MySqlPoolOptions::new()
        .max_connections(2)
        .connect(maint_url)
        .await
        .map_err(|e| format!("connect maint_pool: {e}"))?;
    assert!(
        sqlx::query("CALL prune_expired_records()")
            .execute(&app_pool)
            .await
            .is_err(),
        "runtime DML-only user must not hold EXECUTE on prune_expired_records"
    );
    sqlx::query("CALL prune_expired_records()")
        .execute(&maint_pool)
        .await
        .map_err(|e| format!("maintenance CALL prune_expired_records: {e}"))?;

    // Verify the over-privileged migration identity is rejected by `--verify-runtime`.
    assert!(
        verify_runtime_least_privilege(&mig_pool).await.is_err(),
        "migration identity must fail runtime least-privilege validation"
    );

    Ok(())
}

#[tokio::test]
#[ignore = "requires TEST_ADMIN_DATABASE_URL pointing at a disposable MariaDB instance"]
async fn runtime_identity_is_dml_only_and_migrator_runs_all_migrations() {
    let admin_url =
        std::env::var("TEST_ADMIN_DATABASE_URL").expect("TEST_ADMIN_DATABASE_URL required");
    let parsed = reqwest::Url::parse(&admin_url).expect("valid TEST_ADMIN_DATABASE_URL");
    let admin_db = parsed.path().trim_start_matches('/');
    assert!(
        admin_db.ends_with("_test"),
        "TEST_ADMIN_DATABASE_URL database must end with _test"
    );

    let host = parsed.host_str().expect("database host required");
    let port = parsed.port().unwrap_or(3306);

    let admin_pool = MySqlPoolOptions::new()
        .max_connections(2)
        .connect(&admin_url)
        .await
        .expect("connect admin MariaDB pool");

    let suffix = &Uuid::new_v4().simple().to_string()[..8];
    let db_name = format!("suki_priv_{suffix}_test");
    let mig_user = format!("suki_mig_{suffix}");
    let app_user = format!("suki_app_{suffix}");
    let maint_user = format!("suki_mnt_{suffix}");
    let mig_pass = Uuid::new_v4().simple().to_string();
    let app_pass = Uuid::new_v4().simple().to_string();
    let maint_pass = Uuid::new_v4().simple().to_string();

    sqlx::query(sqlx::AssertSqlSafe(format!(
        "CREATE DATABASE `{db_name}` CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci"
    )))
    .execute(&admin_pool)
    .await
    .expect("create disposable database");

    sqlx::query(sqlx::AssertSqlSafe(format!(
        "CREATE USER '{mig_user}'@'%' IDENTIFIED BY '{mig_pass}'"
    )))
    .execute(&admin_pool)
    .await
    .expect("create disposable migrator user");
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "GRANT SELECT, INSERT, UPDATE, DELETE, CREATE, ALTER, DROP, INDEX, REFERENCES, TRIGGER, CREATE VIEW, SHOW VIEW, CREATE ROUTINE, ALTER ROUTINE ON `{db_name}`.* TO '{mig_user}'@'%'"
    )))
    .execute(&admin_pool)
    .await
    .expect("grant migration privileges");

    sqlx::query(sqlx::AssertSqlSafe(format!(
        "CREATE USER '{app_user}'@'%' IDENTIFIED BY '{app_pass}'"
    )))
    .execute(&admin_pool)
    .await
    .expect("create disposable runtime user");
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "GRANT SELECT, INSERT, UPDATE, DELETE ON `{db_name}`.* TO '{app_user}'@'%'"
    )))
    .execute(&admin_pool)
    .await
    .expect("grant runtime DML-only privileges");

    sqlx::query(sqlx::AssertSqlSafe(format!(
        "CREATE USER '{maint_user}'@'%' IDENTIFIED BY '{maint_pass}'"
    )))
    .execute(&admin_pool)
    .await
    .expect("create disposable maintenance user");
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "GRANT EXECUTE ON PROCEDURE `{db_name}`.prune_expired_records TO '{maint_user}'@'%'"
    )))
    .execute(&admin_pool)
    .await
    .expect("grant maintenance procedure execute privilege");

    let mig_url = format!("mysql://{mig_user}:{mig_pass}@{host}:{port}/{db_name}");
    let app_url = format!("mysql://{app_user}:{app_pass}@{host}:{port}/{db_name}");
    let maint_url = format!("mysql://{maint_user}:{maint_pass}@{host}:{port}/{db_name}");
    let customer_id = Uuid::new_v4().to_string();
    let order_id = Uuid::new_v4().to_string();

    let result = run_test_body(&mig_url, &app_url, &maint_url, &customer_id, &order_id).await;

    let _ = sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS `{db_name}`"
    )))
    .execute(&admin_pool)
    .await;
    let _ = sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP USER IF EXISTS '{mig_user}'@'%'"
    )))
    .execute(&admin_pool)
    .await;
    let _ = sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP USER IF EXISTS '{app_user}'@'%'"
    )))
    .execute(&admin_pool)
    .await;
    let _ = sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP USER IF EXISTS '{maint_user}'@'%'"
    )))
    .execute(&admin_pool)
    .await;

    result.expect("disposable MariaDB privilege verification failed");
}
