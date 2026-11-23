-- Server-side login sessions. The browser holds the random token in the
-- `auth-token` cookie; only its SHA-256 hash (hex) is stored here.
CREATE TABLE IF NOT EXISTS sessions (
    token_hash    TEXT PRIMARY KEY,
    user_id       UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at    TIMESTAMPTZ NOT NULL,
    revoked_at    TIMESTAMPTZ
);

-- Revoke all sessions of a user.
CREATE INDEX IF NOT EXISTS idx_sessions_user_id ON sessions (user_id);
-- Periodic cleanup of expired sessions.
CREATE INDEX IF NOT EXISTS idx_sessions_expires_at ON sessions (expires_at);
