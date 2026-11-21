// use sqlx::postgres::{PgPool, PgPoolOptions};
use sqlx::postgres::{PgPool, PgPoolOptions};
use std::time::Duration;

use crate::config::Config;

pub async fn establish_connection(config: &Config) -> anyhow::Result<PgPool> {
    // Production-ready pool configuration
    let pool = PgPoolOptions::new()
        .max_connections(config.db_max_connection)
        .acquire_timeout(Duration::from_secs(config.db_idle_timeout))
        .idle_timeout(Duration::from_secs(10))
        .connect(&config.db_url)
        .await?;

    Ok(pool)
}
