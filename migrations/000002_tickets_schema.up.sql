CREATE TABLE IF NOT EXISTS tickets (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    title TEXT,  
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
