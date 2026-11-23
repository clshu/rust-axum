use sha2::{Digest, Sha256};
use tower_cookies::Cookie;
use tower_cookies::cookie::SameSite;
use tower_cookies::cookie::time::Duration;

use crate::web::AUTH_TOKEN;

/// Number of random bytes in a session token (256 bits).
const TOKEN_BYTES: usize = 32;

/// Generate a new random session token, hex encoded (64 chars), from the OS RNG.
/// This raw value goes only into the cookie; the database stores `hash_token(token)`.
pub fn generate_token() -> Result<String, getrandom::Error> {
    let mut bytes = [0u8; TOKEN_BYTES];
    getrandom::fill(&mut bytes)?;
    Ok(hex::encode(bytes))
}

/// SHA-256 of `token`, hex encoded. This is the `sessions.token_hash` key.
/// No salt is needed: the token is 256 random bits, not a guessable password.
pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// Build the auth cookie carrying `token`, living for `ttl_secs` (the session lifetime).
pub fn build_session_cookie(token: String, ttl_secs: u64) -> Cookie<'static> {
    let max_age = i64::try_from(ttl_secs).unwrap_or(i64::MAX);

    Cookie::build((AUTH_TOKEN, token))
        // Without it the browser would derive `/api` from the login URL.
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        // Off in debug builds, as local development uses plain HTTP.
        .secure(!cfg!(debug_assertions))
        .max_age(Duration::seconds(max_age))
        .build()
}

/// A cookie to pass to `Cookies::remove`, to delete the auth cookie.
/// The path must match the one of `build_session_cookie`.
pub fn removal_cookie() -> Cookie<'static> {
    Cookie::build((AUTH_TOKEN, "")).path("/").build()
}

// region:    --- Tests
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_token() -> Result<(), getrandom::Error> {
        let token = generate_token()?;

        assert_eq!(token.len(), TOKEN_BYTES * 2);
        assert!(token.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_ne!(token, generate_token()?, "tokens must be random");
        Ok(())
    }

    #[test]
    fn test_hash_token() {
        let hash = hash_token("some-token");

        assert_eq!(hash.len(), 64);
        assert_eq!(hash, hash_token("some-token"), "same token, same hash");
        assert_ne!(hash, hash_token("other-token"));
        assert_ne!(hash, "some-token", "the hash must not be the token");
    }

    #[test]
    fn test_cookie_attributes() {
        let cookie = build_session_cookie("some-token".to_string(), 900);

        assert_eq!(cookie.name(), AUTH_TOKEN);
        assert_eq!(cookie.value(), "some-token");
        assert_eq!(cookie.path(), Some("/"));
        assert_eq!(cookie.http_only(), Some(true));
        assert_eq!(cookie.same_site(), Some(SameSite::Lax));
        assert_eq!(cookie.secure(), Some(!cfg!(debug_assertions)));
        assert_eq!(cookie.max_age(), Some(Duration::seconds(900)));
    }
}
// endregion: --- Tests
