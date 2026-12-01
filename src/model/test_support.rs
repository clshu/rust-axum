//! Helpers shared by the model unit tests.
//! The tests run against the test database (`DB_URL_TEST` from the env / `.env`),
//! so each test only touches rows it created, and deletes them at the end.

use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Result, anyhow};
use uuid::Uuid;

use crate::config::{self, Config, Env};
use crate::model::{Error, ModelController, ModelManager};
use crate::util::jwt::Claims;

/// A `ModelController` connected to the test database (`DB_URL_TEST`).
/// One per test: each `#[tokio::test]` has its own runtime, so a pool can't be shared.
pub async fn new_mc() -> Result<ModelController> {
    config::load_env_files().map_err(|e| anyhow!("load env files: {e}"))?;
    let cfg = config::build()
        .map_err(|e| anyhow!("build config: {e}"))?
        .with_test_db();

    // Create the test database and tables once per run (the tests run in parallel).
    static TEST_DB_READY: tokio::sync::OnceCell<()> = tokio::sync::OnceCell::const_new();
    TEST_DB_READY
        .get_or_try_init(|| crate::dev_db::init_test(&cfg.db_url))
        .await?;

    ModelController::new(cfg).await
}

/// A `ModelManager` connected to the test database (`DB_URL_TEST`), for the model tests.
pub async fn new_mm() -> Result<ModelManager> {
    Ok(new_mc().await?.mm)
}

/// `prefix` plus a timestamp and a random id, so each run only ever touches its own data.
/// Same as `unique_name` in `tests/common`: the timestamp alone is not unique,
/// as the macOS clock only has microsecond resolution.
pub fn unique_name(prefix: &str) -> Result<String> {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();

    Ok(format!("{prefix}_{nanos}_{}", Uuid::new_v4().simple()))
}

/// Run every delete, even after one fails. An already deleted row (`NotFound`) is fine.
pub async fn delete_all<F>(ids: &[Uuid], delete: F) -> Result<()>
where
    F: AsyncFn(Uuid) -> crate::model::Result<()>,
{
    let mut errors = Vec::new();
    for &id in ids {
        match delete(id).await {
            Ok(()) | Err(Error::NotFound { .. }) => {}
            Err(e) => errors.push(format!("{id}: {e}")),
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(anyhow!("cleanup failed: {}", errors.join(", ")))
    }
}

/// Report a test failure ahead of a cleanup failure.
pub fn test_then_cleanup(test_result: Result<()>, cleanup_result: Result<()>) -> Result<()> {
    if let Err(e) = &cleanup_result {
        eprintln!("failed to clean up the test data: {e:#}");
    }
    test_result?;
    cleanup_result
}

// region:    --- No-database helpers (for the web unit tests)

/// A `Config` that needs no env file, for tests that do not touch the database.
pub fn test_config(app_secret: &str) -> Config {
    Config {
        env: Env::Dev,
        app_secret: app_secret.to_string(),
        jwt_ttl_secs: 60 * 60,
        db_max_connection: 1,
        db_acquire_timeout: 1,
        db_idle_timeout: 1,
        db_url: String::new(),
        db_url_test: String::new(),
        web_folder: String::new(),
    }
}

/// A `ModelController` whose pool never connects, for code that only reads `mc.cfg`
/// (e.g. the auth middleware). Any query on it fails. Needs a tokio runtime.
pub fn mc_without_db(cfg: Config) -> ModelController {
    let pg_pool = sqlx::postgres::PgPoolOptions::new()
        .connect_lazy("postgres://localhost/unused")
        .expect("lazy pool");

    let mm = ModelManager::new(pg_pool.clone());
    ModelController { mm, pg_pool, cfg }
}

/// An HS256 JWT signed with `cfg.app_secret`, with any `sub` and `exp`
/// (`jwt::generate_token` can only make tokens that expire in the future).
pub fn token_with(cfg: &Config, sub: &str, exp: u64) -> String {
    use jsonwebtoken::{EncodingKey, Header, encode};

    let claims = Claims {
        sub: sub.to_string(),
        iat: jsonwebtoken::get_current_timestamp(),
        exp,
    };
    let key = EncodingKey::from_secret(cfg.app_secret.as_bytes()).expect("encoding key");
    encode(&Header::default(), &claims, &key).expect("encode token")
}

/// Seconds since the Unix epoch, shifted by `offset_secs` (negative: in the past).
pub fn now_plus(offset_secs: i64) -> u64 {
    jsonwebtoken::get_current_timestamp().saturating_add_signed(offset_secs)
}

// endregion: --- No-database helpers
