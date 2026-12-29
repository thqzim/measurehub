-- =========================================
-- MEASUREHUB
-- Migration 004: Authentication Sessions
-- =========================================

CREATE TABLE auth_sessions (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,

    user_id BIGINT NOT NULL,

    token_hash TEXT NOT NULL UNIQUE,

    expires_at TIMESTAMPTZ NOT NULL,

    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    last_seen_at TIMESTAMPTZ,

    revoked_at TIMESTAMPTZ,

    CONSTRAINT auth_sessions_user_fk
        FOREIGN KEY (user_id)
        REFERENCES users(id)
        ON DELETE CASCADE,

    CONSTRAINT auth_sessions_token_format
        CHECK (token_hash ~ '^[0-9a-f]{64}$'),

    CONSTRAINT auth_sessions_expiry_check
        CHECK (expires_at > created_at)
);

CREATE INDEX auth_sessions_user_idx
    ON auth_sessions(user_id);

CREATE INDEX auth_sessions_expiry_idx
    ON auth_sessions(expires_at);