use tokio::time::{Duration, interval};
use uuid::Uuid;

use crate::error::{Error, Result};
use crate::model::ModelController;
use crate::util::session::{generate_token, hash_token};

/// How often the background task deletes expired and revoked sessions.
const CLEANUP_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// Rows of the `sessions` table (see migrations/000003_sessions_schema.up.sql).
/// Only the SHA-256 hash of a token is stored, never the token itself.
impl ModelController {
    /// Create a session for `user_id`, valid for `cfg.session_ttl_secs`.
    /// Returns the raw token, to send to the browser in the auth cookie.
    pub async fn create_session(&self, user_id: Uuid) -> Result<String> {
        let token = generate_token().map_err(|e| Error::SessionCreateFail { msg: e.to_string() })?;

        sqlx::query(
            r#"
            INSERT INTO sessions (token_hash, user_id, expires_at)
            VALUES ($1, $2, NOW() + make_interval(secs => $3))
            "#,
        )
        .bind(hash_token(&token))
        .bind(user_id)
        .bind(self.cfg.session_ttl_secs as f64)
        .execute(&self.pg_pool)
        .await
        .map_err(|e| Error::SessionCreateFail { msg: e.to_string() })?;

        Ok(token)
    }

    /// The user id of the session for `token`, or `None` if there is no such session,
    /// or it is expired or revoked.
    pub async fn get_session_user_id(&self, token: &str) -> Result<Option<Uuid>> {
        let user_id = sqlx::query_scalar::<_, Uuid>(
            r#"
            SELECT user_id
            FROM sessions
            WHERE token_hash = $1
              AND expires_at > NOW()
              AND revoked_at IS NULL
            "#,
        )
        .bind(hash_token(token))
        .fetch_optional(&self.pg_pool)
        .await
        .map_err(|e| Error::SessionGetFail { msg: e.to_string() })?;

        Ok(user_id)
    }

    /// Revoke the session for `token` (logout). Unknown or already revoked tokens are ignored.
    pub async fn revoke_session(&self, token: &str) -> Result<()> {
        sqlx::query(
            r#"
            UPDATE sessions
            SET revoked_at = NOW()
            WHERE token_hash = $1
              AND revoked_at IS NULL
            "#,
        )
        .bind(hash_token(token))
        .execute(&self.pg_pool)
        .await
        .map_err(|e| Error::SessionRevokeFail { msg: e.to_string() })?;

        Ok(())
    }

    /// Delete the sessions that can no longer authenticate (expired or revoked).
    /// Returns the number of deleted rows.
    pub async fn delete_dead_sessions(&self) -> Result<u64> {
        let result = sqlx::query(
            r#"
            DELETE FROM sessions
            WHERE expires_at < NOW()
               OR revoked_at IS NOT NULL
            "#,
        )
        .execute(&self.pg_pool)
        .await
        .map_err(|e| Error::SessionDeleteFail { msg: e.to_string() })?;

        Ok(result.rows_affected())
    }
}

/// Spawn a background task that calls `delete_dead_sessions` at startup, then every hour.
/// A user who closes the browser without logging out leaves a row behind; this removes it.
pub fn spawn_session_cleanup(mc: ModelController) {
    tokio::spawn(async move {
        let mut ticker = interval(CLEANUP_INTERVAL);
        loop {
            ticker.tick().await;
            match mc.delete_dead_sessions().await {
                Ok(count) => println!("->> {:<12} - deleted {count} dead sessions", "SESSION"),
                Err(e) => println!("->> {:<12} - session cleanup failed: {e:?}", "SESSION"),
            }
        }
    });
}
