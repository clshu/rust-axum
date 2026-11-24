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
    pub web_folder: String, // from .cargo/config.toml
}

/// Load `.env.local` then `.env` into the process environment.
///
/// Call this first in `main`, before anything reads env vars (e.g. tracing's `RUST_LOG`).
/// Neither file overrides a var that is already set, so precedence is:
/// real env > `.cargo/config.toml [env]` > `.env.local` > `.env`.
pub fn load_env_files() -> Result<(), Box<dyn Error>> {
    for file in [".env.local", ".env"] {
        // A missing file is fine (e.g. in production, vars come from the real env).
        // Any other error (e.g. a malformed line) is reported.
        match dotenvy::from_filename(file) {
            Ok(_) => {}
            Err(e) if e.not_found() => {}
            Err(e) => return Err(format!("{file}: {e}").into()),
        }
    }
    Ok(())
}

/// Build a `Config` from the environment. Call `load_env_files` first.
pub fn build() -> Result<Config, Box<dyn Error>> {
    Ok(Config {
        app_secret: get_env("APP_SECRET")?,
        jwt_ttl_secs: get_env_parse("JWT_TTL_SECS")?,
        db_max_connection: get_env_parse("DB_MAX_CONNECTION")?,
        db_acquire_timeout: get_env_parse("DB_ACQUIRE_TIMEOUT")?,
        db_idle_timeout: get_env_parse("DB_IDLE_TIMEOUT")?,
        db_url: get_env("DB_URL")?,
        web_folder: get_env("SERVICE_WEB_FOLDER")?,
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
