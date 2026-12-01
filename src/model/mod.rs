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
pub struct ModelOps {
    pub ticket: Ticket,
    pub user: User,
}

impl ModelOps {
    pub fn new(pg_pool: PgPool) -> Self {
        Self {
            ticket: Ticket::new(pg_pool.clone()),
            user: User::new(pg_pool),
        }
    }
}

#[derive(Clone)]
pub struct ModelManager {
    pub mm: ModelOps,
    pub pg_pool: PgPool,
    pub cfg: Config,
}

impl ModelManager {
    pub async fn new(cfg: Config) -> anyhow::Result<ModelManager> {
        let pg_pool = db::establish_connection(&cfg).await?;
        let mm = ModelOps::new(pg_pool.clone());
        Ok(Self { mm, pg_pool, cfg })
    }
}
