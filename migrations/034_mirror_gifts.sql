-- Gifted Anky mirrors: a giver can pre-authorize another Farcaster FID to claim an artifact without paying.

CREATE TABLE IF NOT EXISTS mirror_gifts (
    id TEXT PRIMARY KEY,
    giver_fid INTEGER NOT NULL,
    recipient_fid INTEGER NOT NULL,
    reflection_id TEXT,
    corpus_hash TEXT,
    status TEXT NOT NULL DEFAULT 'created',
    claim_url TEXT NOT NULL,
    claimed_artifact_id TEXT,
    created_at TIMESTAMP NOT NULL DEFAULT NOW(),
    claimed_at TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_mirror_gifts_recipient_status
    ON mirror_gifts(recipient_fid, status);

CREATE INDEX IF NOT EXISTS idx_mirror_gifts_reflection
    ON mirror_gifts(reflection_id);
