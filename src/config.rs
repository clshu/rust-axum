use std::env;
use std::error::Error;

#[derive(Debug, Clone)]
pub struct Config {
    pub app_secret: String,
    pub jwt_ttl_secs: u64,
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
        db_max_connection: get_env_parse("DB_MAX_CONNECTION")?,
        db_acquire_timeout: get_env_parse("DB_ACQUIRE_TIMEOUT")?,
        db_idle_timeout: get_env_parse("DB_IDLE_TIMEOUT")?,
        db_url: get_env("DB_URL")?,
    })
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
