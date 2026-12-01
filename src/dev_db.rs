//! Database setup for development and tests.
//!
//! - Dev (`SERVICE_ENV=dev`): `init_dev` creates the database and tables if needed,
//!   and loads the seed data into newly created tables. Existing data is kept.
//! - Tests: `init_test` creates the database and tables if needed, and keeps the data.
//!
//! The SQL comes from `migrations/`, applied the way golang-migrate does it
//! (the version goes in `schema_migrations`), so the `make migrate_*` targets still work.

use std::path::{Path, PathBuf};
use std::str::FromStr;

use anyhow::{Context, Result, bail};
use sqlx::postgres::{PgConnectOptions, PgPool};
use sqlx::{AssertSqlSafe, Connection, PgConnection};
use tracing::info;

use crate::config::Config;
use crate::model::ModelController;
use crate::model::ticket::TicketForCreate;
use crate::model::user::UserForCreate;

const MIGRATIONS_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/migrations");

/// Seed users: (username, password).
const SEED_USERS: &[(&str, &str)] = &[("demo1", "hello"), ("demo2", "welcome")];
const SEED_TICKETS: &[&str] = &["Seed ticket 1", "Seed ticket 2", "Seed ticket 3"];

/// Create the dev database and its tables if needed. The seed data is loaded only
/// when the tables are created, so a restart keeps the data of the previous run.
pub async fn init_dev(cfg: &Config) -> Result<()> {
    let db_name = check_db_name(&cfg.db_url, "_dev")?;
    ensure_database(&cfg.db_url).await?;

    let pool = PgPool::connect(&cfg.db_url).await?;
    let previous_version = migrate_up_all(&pool).await?;
    pool.close().await;

    if previous_version == 0 {
        seed(cfg).await?;
        info!("->> DEV DB {db_name} ready (tables created, seed data loaded)");
    } else {
        info!("->> DEV DB {db_name} ready (existing tables kept)");
    }
    Ok(())
}

/// Create the test database and its tables if needed. Existing data is kept.
pub async fn init_test(db_url: &str) -> Result<()> {
    check_db_name(db_url, "_test")?;
    ensure_database(db_url).await?;

    let pool = PgPool::connect(db_url).await?;
    migrate_up_all(&pool).await?;
    pool.close().await;
    Ok(())
}

/// The database name of `db_url`. It must end with `suffix`, as a guard against
/// dropping or reseeding a database with real data.
fn check_db_name(db_url: &str, suffix: &str) -> Result<String> {
    let opts = PgConnectOptions::from_str(db_url)?;
    let name = opts
        .get_database()
        .context("no database name in the DB url")?;
    if !name.ends_with(suffix) {
        bail!("refusing to set up database {name:?}: its name must end with {suffix:?}");
    }
    Ok(name.to_string())
}

/// Create the database of `db_url`, if it does not exist.
async fn ensure_database(db_url: &str) -> Result<()> {
    let opts = PgConnectOptions::from_str(db_url)?;
    let name = opts
        .get_database()
        .context("no database name in the DB url")?
        .to_string();

    // Connect to the `postgres` maintenance database of the same server.
    let mut conn = PgConnection::connect_with(&opts.clone().database("postgres")).await?;
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_database WHERE datname = $1)")
            .bind(&name)
            .fetch_one(&mut conn)
            .await?;
    if !exists {
        let sql = format!(r#"CREATE DATABASE "{}""#, name.replace('"', r#""""#));
        // Two runs may race to create it (e.g. parallel tests): fine if the other won.
        match sqlx::raw_sql(AssertSqlSafe(sql)).execute(&mut conn).await {
            Ok(_) => info!("->> Created database {name}"),
            Err(e) if is_duplicate_database(&e) => {}
            Err(e) => return Err(e).context(format!("create database {name}")),
        }
    }
    conn.close().await?;
    Ok(())
}

fn is_duplicate_database(e: &sqlx::Error) -> bool {
    // Postgres 42P04: duplicate_database. 23505: a concurrent CREATE DATABASE.
    e.as_database_error()
        .and_then(|e| e.code())
        .is_some_and(|code| code == "42P04" || code == "23505")
}

// region:    --- Migrations

struct Migration {
    version: i64,
    up: PathBuf,
}

/// The migrations in `migrations/`, sorted by version.
fn migrations() -> Result<Vec<Migration>> {
    let mut migrations = Vec::new();
    for entry in std::fs::read_dir(MIGRATIONS_DIR).context(MIGRATIONS_DIR)? {
        let path = entry?.path();
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let Some(base) = file_name.strip_suffix(".up.sql") else {
            continue;
        };
        let version = base
            .split('_')
            .next()
            .and_then(|v| v.parse().ok())
            .with_context(|| format!("migration without a version: {file_name}"))?;
        migrations.push(Migration { version, up: path });
    }
    migrations.sort_by_key(|m| m.version);
    Ok(migrations)
}

/// The applied version (golang-migrate's `schema_migrations`), 0 if none.
async fn current_version(pool: &PgPool) -> Result<i64> {
    sqlx::raw_sql(
        "CREATE TABLE IF NOT EXISTS schema_migrations \
         (version BIGINT NOT NULL PRIMARY KEY, dirty BOOLEAN NOT NULL)",
    )
    .execute(pool)
    .await?;

    let row: Option<(i64, bool)> =
        sqlx::query_as("SELECT version, dirty FROM schema_migrations LIMIT 1")
            .fetch_optional(pool)
            .await?;
    match row {
        Some((version, true)) => bail!("schema_migrations is dirty at version {version}"),
        Some((version, false)) => Ok(version),
        None => Ok(0),
    }
}

/// Run the SQL of `file`, then set the version, in one transaction.
async fn apply(pool: &PgPool, file: &Path, new_version: Option<i64>) -> Result<()> {
    let sql = std::fs::read_to_string(file).with_context(|| file.display().to_string())?;

    let mut tx = pool.begin().await?;
    sqlx::raw_sql(AssertSqlSafe(sql))
        .execute(&mut *tx)
        .await
        .with_context(|| format!("run {}", file.display()))?;
    sqlx::query("DELETE FROM schema_migrations")
        .execute(&mut *tx)
        .await?;
    if let Some(version) = new_version {
        sqlx::query("INSERT INTO schema_migrations (version, dirty) VALUES ($1, false)")
            .bind(version)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Apply the migrations not applied yet. Returns the version before, 0 for a new database.
async fn migrate_up_all(pool: &PgPool) -> Result<i64> {
    let current = current_version(pool).await?;
    for m in migrations()?.iter().filter(|m| m.version > current) {
        apply(pool, &m.up, Some(m.version)).await?;
    }
    Ok(current)
}

// endregion: --- Migrations

async fn seed(cfg: &Config) -> Result<()> {
    let mc = ModelController::new(cfg.clone()).await?;
    for (username, password) in SEED_USERS {
        mc.mm
            .user
            .create(&UserForCreate {
                username: username.to_string(),
                password: password.to_string(),
            })
            .await?;
    }
    for title in SEED_TICKETS {
        mc.mm
            .ticket
            .create(&TicketForCreate {
                title: title.to_string(),
            })
            .await?;
    }
    mc.pg_pool.close().await;
    Ok(())
}
