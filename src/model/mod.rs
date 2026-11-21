use crate::config::Config;
use crate::db;
use sqlx::PgPool;

pub struct ModelController {
    pub db_pool: PgPool,
}

impl ModelController {
    pub async fn new(config: &Config) -> anyhow::Result<ModelController> {
        let pg_pool = db::establish_connection(config).await?;
        Ok(Self { db_pool: pg_pool })
    }
}
