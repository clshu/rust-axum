// use sqlx::postgres::{PgPool, PgPoolOptions};
use sqlx::postgres::{PgPool, PgPoolOptions};
use std::time::Duration;

pub async fn establish_connection(db_url: &str) -> anyhow::Result<PgPool> {
    // Production-ready pool configuration
    let pool = PgPoolOptions::new()
        .max_connections(50)
        .acquire_timeout(Duration::from_secs(3))
        .idle_timeout(Duration::from_secs(10))
        .connect(db_url)
        .await?;

    Ok(pool)
}
