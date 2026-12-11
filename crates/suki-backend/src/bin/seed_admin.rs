use argon2::{Algorithm, Argon2, Params, Version, password_hash::PasswordHasher};
use sqlx::MySqlPool;
use std::time::{SystemTime, UNIX_EPOCH};
use suki_shared::auth::{ARGON2_ITERATIONS, ARGON2_LANES, ARGON2_MEMORY_KIB};
use uuid::Uuid;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    let database_url =
        std::env::var("DATABASE_URL").expect("DATABASE_URL must be set in environment or .env");
    let pool = MySqlPool::connect(&database_url).await?;

    let email = std::env::var("SEED_ADMIN_EMAIL")
        .unwrap_or_else(|_| "admin@suki.davao".into())
        .trim()
        .to_lowercase();
    let password =
        std::env::var("SEED_ADMIN_PASSWORD").unwrap_or_else(|_| "SukiAdmin2026!Davao".into());
    let name = std::env::var("SEED_ADMIN_NAME").unwrap_or_else(|_| "Suki Administrator".into());
    let phone = std::env::var("SEED_ADMIN_PHONE").unwrap_or_else(|_| "+639170000001".into());

    let params = Params::new(ARGON2_MEMORY_KIB, ARGON2_ITERATIONS, ARGON2_LANES, None)
        .expect("valid argon2 params");
    let hasher = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let password_hash = hasher
        .hash_password(password.as_bytes())
        .expect("password hashing must succeed")
        .to_string();

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let id = Uuid::new_v4().to_string();

    sqlx::query(
        "INSERT INTO users (id, name, email, phone, password_hash, role, status, created_at) \
         VALUES (?, ?, ?, ?, ?, 'admin', 'active', ?) \
         ON DUPLICATE KEY UPDATE \
         name = VALUES(name), \
         phone = VALUES(phone), \
         password_hash = VALUES(password_hash), \
         role = 'admin', \
         status = 'active'",
    )
    .bind(&id)
    .bind(&name)
    .bind(&email)
    .bind(&phone)
    .bind(&password_hash)
    .bind(now)
    .execute(&pool)
    .await?;

    let allowlist = std::env::var("ADMIN_EMAILS").unwrap_or_default();
    let in_allowlist = allowlist
        .split(',')
        .map(|s| s.trim().to_lowercase())
        .any(|s| s == email);

    println!("Seeded active admin account:");
    println!("  Email:    {email}");
    println!("  Password: {password}");
    println!("  Role:     admin");
    println!("  Status:   active");
    if !in_allowlist {
        println!(
            "  Warning:  Add {email} to ADMIN_EMAILS in .env and restart suki-api before signing in."
        );
    }
    Ok(())
}
