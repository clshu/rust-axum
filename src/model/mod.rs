use crate::config::Config;
use crate::db;
use sqlx::PgPool;

pub use self::error::{Error, Result};
use self::ticket::Ticket;
use self::user::User;

mod error;
pub mod ticket;
pub mod user;

#[cfg(test)]
pub(crate) mod test_support;

/// Holds the per-table CRUD handles, all sharing the same pool.
#[derive(Clone)]
pub struct ModelManager {
    pub ticket: Ticket,
    pub user: User,
}

impl ModelManager {
    pub fn new(pg_pool: PgPool) -> Self {
        Self {
            ticket: Ticket::new(pg_pool.clone()),
            user: User::new(pg_pool),
        }
    }
}

#[derive(Clone)]
pub struct ModelController {
    pub mm: ModelManager,
    pub pg_pool: PgPool,
    pub cfg: Config,
}

impl ModelController {
    pub async fn new(cfg: Config) -> anyhow::Result<ModelController> {
        let pg_pool = db::establish_connection(&cfg).await?;
        let mm = ModelManager::new(pg_pool.clone());
        Ok(Self { mm, pg_pool, cfg })
    }
}
