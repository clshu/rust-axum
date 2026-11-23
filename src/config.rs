use std::env;
use std::error::Error;

#[derive(Debug, Clone)]
pub struct Config {
    pub app_secret: String,
    pub jwt_ttl_secs: u64,
    /// Lifetime of a login session (and its cookie). Optional `SESSION_TTL_SECS`, default 1 hour.
    pub session_ttl_secs: u64,
    pub db_max_connection: u32,
    pub db_acquire_timeout: u64,
    pub db_idle_timeout: u64,
    pub db_url: String,
}

/// Load variables from `.env` (if present) and build a `Config`.
pub fn build() -> Result<Config, Box<dyn Error>> {
    // A missing .env file is fine (e.g. in production, vars come from the real env).
    // Any other error (e.g. a malformed line) is reported.
    match dotenvy::dotenv() {
        Ok(_) => {}
        Err(e) if e.not_found() => {}
        Err(e) => return Err(e.into()),
    }

    Ok(Config {
        app_secret: get_env("APP_SECRET")?,
        jwt_ttl_secs: get_env_parse("JWT_TTL_SECS")?,
        session_ttl_secs: get_env_parse_or("SESSION_TTL_SECS", DEFAULT_SESSION_TTL_SECS)?,
        db_max_connection: get_env_parse("DB_MAX_CONNECTION")?,
        db_acquire_timeout: get_env_parse("DB_ACQUIRE_TIMEOUT")?,
        db_idle_timeout: get_env_parse("DB_IDLE_TIMEOUT")?,
        db_url: get_env("DB_URL")?,
    })
}

/// Session lifetime when `SESSION_TTL_SECS` is not set: 1 hour.
const DEFAULT_SESSION_TTL_SECS: u64 = 60 * 60;

/// Like `get_env_parse`, but `default` when the variable is not set.
fn get_env_parse_or<T>(name: &str, default: T) -> Result<T, Box<dyn Error>>
where
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    match env::var(name) {
        Err(env::VarError::NotPresent) => Ok(default),
        _ => get_env_parse(name),
    }
}

fn get_env(name: &str) -> Result<String, Box<dyn Error>> {
    env::var(name).map_err(|e| format!("env var {name}: {e}").into())
}

fn get_env_parse<T>(name: &str) -> Result<T, Box<dyn Error>>
where
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    get_env(name)?
        .parse::<T>()
        .map_err(|e| format!("env var {name}: invalid value ({e})").into())
}
