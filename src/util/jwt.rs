use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};

use crate::config::Config;

pub type Result<T> = core::result::Result<T, jsonwebtoken::errors::Error>;

/// Default token lifetime: 1 hour.
pub const DEFAULT_TTL_SECS: u64 = 60 * 60;

/// JWT claims carried in the token payload.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Claims {
    /// Subject — the user id.
    pub sub: String,
    /// Issued at (seconds since Unix epoch).
    pub iat: u64,
    /// Expiration (seconds since Unix epoch).
    pub exp: u64,
}

/// Generate an HS256-signed JWT for `user_id`, signed with `config.app_secret`,
/// valid for `config.jwt_ttl_secs` seconds.
pub fn generate_token(config: &Config, user_id: &str) -> Result<String> {
    let now = jsonwebtoken::get_current_timestamp();
    let claims = Claims {
        sub: user_id.to_string(),
        iat: now,
        exp: now + config.jwt_ttl_secs,
    };
    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(config.app_secret.as_bytes())?,
    )
}

/// Verify the signature and expiration of `token` against `config.app_secret`,
/// and return its claims.
pub fn validate_token(config: &Config, token: &str) -> Result<Claims> {
    let data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(config.app_secret.as_bytes())?,
        &Validation::new(Algorithm::HS256),
    )?;
    Ok(data.claims)
}

// region:    --- Tests
#[cfg(test)]
mod tests {
    use super::*;

    fn test_config(secret: &str) -> Config {
        Config {
            env: crate::config::Env::Dev,
            app_secret: secret.to_string(),
            jwt_ttl_secs: DEFAULT_TTL_SECS,
            db_max_connection: 1,
            db_acquire_timeout: 1,
            db_idle_timeout: 1,
            db_url: String::new(),
            db_url_test: String::new(),
            web_folder: String::new(),
        }
    }

    #[test]
    fn test_generate_and_validate() -> Result<()> {
        let config = test_config("test-secret");
        let token = generate_token(&config, "user-123")?;
        let claims = validate_token(&config, &token)?;
        assert_eq!(claims.sub, "user-123");
        assert_eq!(claims.exp - claims.iat, config.jwt_ttl_secs);
        Ok(())
    }

    #[test]
    fn test_wrong_secret_fails() -> Result<()> {
        let token = generate_token(&test_config("secret-a"), "user-123")?;
        assert!(validate_token(&test_config("secret-b"), &token).is_err());
        Ok(())
    }

    #[test]
    fn test_expired_token_fails() {
        let config = test_config("test-secret");
        let now = jsonwebtoken::get_current_timestamp();
        // Expired well beyond the default 60s leeway.
        let claims = Claims {
            sub: "user-123".to_string(),
            iat: now - 7200,
            exp: now - 3600,
        };
        let token = encode(
            &Header::new(Algorithm::HS256),
            &claims,
            &EncodingKey::from_secret(config.app_secret.as_bytes()).unwrap(),
        )
        .unwrap();
        let err = validate_token(&config, &token).unwrap_err();
        assert_eq!(
            *err.kind(),
            jsonwebtoken::errors::ErrorKind::ExpiredSignature
        );
    }
}
// endregion: --- Tests
