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

    let email = std::env::var("SEED_VENDOR_EMAIL").unwrap_or_else(|_| "vendor@suki.davao".into());
    let password =
        std::env::var("SEED_VENDOR_PASSWORD").unwrap_or_else(|_| "SukiVendor2026!".into());
    let name = std::env::var("SEED_VENDOR_NAME").unwrap_or_else(|_| "Maria Stall".into());
    let phone = std::env::var("SEED_VENDOR_PHONE").unwrap_or_else(|_| "+639179876543".into());
    let shop_name = std::env::var("SEED_VENDOR_SHOP")
        .unwrap_or_else(|_| "Bankerohan Fresh Produce Stall".into());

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

    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO users (id, name, email, phone, password_hash, role, status, created_at) \
         VALUES (?, ?, ?, ?, ?, 'vendor', 'active', ?) \
         ON DUPLICATE KEY UPDATE \
         name = VALUES(name), \
         phone = VALUES(phone), \
         password_hash = VALUES(password_hash), \
         role = 'vendor', \
         status = 'active'",
    )
    .bind(&id)
    .bind(&name)
    .bind(&email)
    .bind(&phone)
    .bind(&password_hash)
    .bind(now)
    .execute(&mut *tx)
    .await?;

    let user_id: String = sqlx::query_scalar("SELECT id FROM users WHERE email = ?")
        .bind(&email)
        .fetch_one(&mut *tx)
        .await?;

    sqlx::query(
        "INSERT INTO vendor_profiles (user_id, shop_name) VALUES (?, ?) \
         ON DUPLICATE KEY UPDATE shop_name = VALUES(shop_name)",
    )
    .bind(&user_id)
    .bind(&shop_name)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    println!("Seeded active vendor account:");
    println!("  Email:    {email}");
    println!("  Password: {password}");
    println!("  Shop:     {shop_name}");
    println!("  Role:     vendor");
    println!("  Status:   active");
    Ok(())
}
