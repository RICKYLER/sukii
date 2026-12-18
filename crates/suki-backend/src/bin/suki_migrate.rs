use sqlx::mysql::MySqlPoolOptions;
use suki_api::schema::{MIGRATOR, verify_migrations_applied, verify_runtime_least_privilege};

fn usage() -> &'static str {
    "Usage: suki-migrate [--check | --verify-runtime]\n\n  (default)         Apply pending SQLx migrations using MIGRATION_DATABASE_URL\n  --check           Verify all migrations are applied cleanly (uses MIGRATION_DATABASE_URL or DATABASE_URL)\n  --verify-runtime  Verify DATABASE_URL has DML-only privileges and cannot execute DDL/triggers"
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();

    let mut args = std::env::args().skip(1);
    let mode = args.next();
    if args.next().is_some() {
        return Err(usage().into());
    }

    match mode.as_deref() {
        None => {
            let url = std::env::var("MIGRATION_DATABASE_URL").map_err(|_| {
                "Set MIGRATION_DATABASE_URL before running suki-migrate (runtime DATABASE_URL is not used for schema DDL)"
            })?;
            let pool = MySqlPoolOptions::new()
                .max_connections(4)
                .connect(&url)
                .await?;
            MIGRATOR.run(&pool).await?;
            let applied = MIGRATOR
                .iter()
                .filter(|m| !m.migration_type.is_down_migration())
                .count();
            println!("Database migrations up to date ({applied} migrations verified).");
            Ok(())
        }
        Some("--check") => {
            let url = std::env::var("MIGRATION_DATABASE_URL")
                .or_else(|_| std::env::var("DATABASE_URL"))
                .map_err(|_| "Set MIGRATION_DATABASE_URL or DATABASE_URL for --check")?;
            let pool = MySqlPoolOptions::new()
                .max_connections(4)
                .connect(&url)
                .await?;
            verify_migrations_applied(&pool).await?;
            println!("All compiled database migrations are applied and valid.");
            Ok(())
        }
        Some("--verify-runtime") => {
            let url = std::env::var("DATABASE_URL")
                .map_err(|_| "Set DATABASE_URL before running suki-migrate --verify-runtime")?;
            let pool = MySqlPoolOptions::new()
                .max_connections(4)
                .connect(&url)
                .await?;
            verify_runtime_least_privilege(&pool).await?;
            println!("Runtime DATABASE_URL passed DML-only least-privilege verification.");
            Ok(())
        }
        Some("-h") | Some("--help") => {
            println!("{}", usage());
            Ok(())
        }
        Some(other) => Err(format!("Unknown argument: {other}\n\n{}", usage()).into()),
    }
}
