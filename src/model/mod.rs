use crate::config::Config;
use crate::db;
use sqlx::PgPool;

pub mod session;
pub mod ticket;
pub mod user;

#[derive(Clone)]
pub struct ModelController {
    pub pg_pool: PgPool,
    pub cfg: Config,
}

impl ModelController {
    pub async fn new(cfg: Config) -> anyhow::Result<ModelController> {
        let pg_pool = db::establish_connection(&cfg).await?;
        Ok(Self { pg_pool, cfg })
    }
}
