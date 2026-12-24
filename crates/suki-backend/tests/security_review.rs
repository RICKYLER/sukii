use std::path::PathBuf;
use std::process::Command;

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

    let temp_cnf = std::env::temp_dir().join(format!(
        "suki-review-check-dummy-{}.cnf",
        std::process::id()
    ));
    std::fs::write(&temp_cnf, "[client]\n").expect("write dummy cnf");

    let bad_db = Command::new("bash")
        .arg(&script_path)
        .env("MYSQL_CNF", &temp_cnf)
        .env("DATABASE_NAME", "suki;DROP TABLE users")
        .output()
        .expect("execute invalid DATABASE_NAME check");
    let _ = std::fs::remove_file(&temp_cnf);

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
    let password = parsed.password().unwrap_or("");
    let db_name = parsed.path().trim_start_matches('/');
    assert!(!db_name.is_empty(), "database name missing in URL");

    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let pool = rt.block_on(async {
        let pool = sqlx::MySqlPool::connect(&database_url)
            .await
            .expect("connect MariaDB");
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
        pool
    });

    let cnf_path =
        std::env::temp_dir().join(format!("suki-review-live-{}.cnf", std::process::id()));
    std::fs::write(
        &cnf_path,
        format!("[client]\nhost={host}\nport={port}\nuser={user}\npassword={password}\n"),
    )
    .expect("write live cnf");

    let script_path = review_script_path();
    let clean = Command::new("bash")
        .arg(&script_path)
        .arg("--strict")
        .env("MYSQL_CNF", &cnf_path)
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
        .env("MYSQL_CNF", &cnf_path)
        .env("DATABASE_NAME", db_name)
        .output()
        .expect("run strict review check expecting failure");
    let _ = std::fs::remove_file(&cnf_path);

    assert_eq!(failed.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&failed.stderr).contains("unsealed order_integrity"),
        "expected unsealed order_integrity failure, got: {}",
        String::from_utf8_lossy(&failed.stderr)
    );
}
