-- Continuity (ERC-721 MIRROR on Base) claim records.
-- One row per on-chain claim; token_id arrives from the mint Transfer log,
-- finalize columns fill when the backend calls finalizeMirror.
CREATE TABLE IF NOT EXISTS mirror_claims (
    id TEXT PRIMARY KEY,
    reflection_id TEXT NOT NULL,
    corpus_hash TEXT,
    fid BIGINT NOT NULL,
    wallet TEXT NOT NULL,
    token_id BIGINT,
    claim_tx_hash TEXT,
    gifted BOOLEAN NOT NULL DEFAULT FALSE,
    finalized_at TIMESTAMPTZ,
    finalize_tx_hash TEXT,
    finalize_error TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_mirror_claims_fid ON mirror_claims (fid);
CREATE INDEX IF NOT EXISTS idx_mirror_claims_reflection ON mirror_claims (reflection_id);
