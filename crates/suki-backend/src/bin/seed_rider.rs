use argon2::{
    Algorithm, Argon2, Params, Version,
    password_hash::PasswordHasher,
};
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

    let email = std::env::var("SEED_RIDER_EMAIL").unwrap_or_else(|_| "rider@suki.davao".into());
    let password =
        std::env::var("SEED_RIDER_PASSWORD").unwrap_or_else(|_| "SukiRider2026!".into());
    let name = std::env::var("SEED_RIDER_NAME").unwrap_or_else(|_| "Juan Rider".into());
    let phone = std::env::var("SEED_RIDER_PHONE").unwrap_or_else(|_| "+639171234567".into());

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
         VALUES (?, ?, ?, ?, ?, 'courier', 'active', ?) \
         ON DUPLICATE KEY UPDATE \
         name = VALUES(name), \
         phone = VALUES(phone), \
         password_hash = VALUES(password_hash), \
         role = 'courier', \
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

    println!("Seeded active delivery rider account:");
    println!("  Email:    {email}");
    println!("  Password: {password}");
    println!("  Role:     courier");
    println!("  Status:   active");
    Ok(())
}
