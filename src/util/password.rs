use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};

pub type Result<T> = core::result::Result<T, argon2::password_hash::Error>;

/// Hash `password` with Argon2id (default params).
/// A random salt is generated from the OS RNG for every call.
/// Returns a PHC string (`$argon2id$v=19$m=...,t=...,p=...$<salt>$<hash>`),
/// which embeds the salt and params, so it is all you need to store.
pub fn hash_password(password: &str) -> Result<String> {
    let hash = Argon2::default().hash_password(password.as_bytes())?;
    Ok(hash.to_string())
}

/// Check `password` against a PHC string produced by `hash_password`.
/// Returns `false` for a wrong password or a malformed hash string.
pub fn compare_password(password: &str, password_hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(password_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

// region:    --- Tests
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hash_and_compare() -> Result<()> {
        let hash = hash_password("welcome")?;
        assert!(hash.starts_with("$argon2id$"));
        assert!(compare_password("welcome", &hash));
        assert!(!compare_password("wrong", &hash));
        Ok(())
    }

    #[test]
    fn test_salt_differs() -> Result<()> {
        let h1 = hash_password("welcome")?;
        let h2 = hash_password("welcome")?;
        assert_ne!(h1, h2);
        Ok(())
    }
}
// endregion: --- Tests
