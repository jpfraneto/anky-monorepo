-- Mirror artifacts separate the public text mirror from the preserved/revealed image relic.
-- The text reflection is the first gift. This table stores the ritualized artifact layer.

CREATE TABLE IF NOT EXISTS mirror_artifacts (
    id TEXT PRIMARY KEY,
    fid INTEGER NOT NULL,
    reflection_id TEXT NOT NULL,
    corpus_hash TEXT NOT NULL,
    pfp_url TEXT,
    pfp_hash TEXT,
    mint_tx_hash TEXT,
    token_id TEXT,
    artifact_schema_json TEXT NOT NULL,
    image_prompt TEXT NOT NULL,
    image_path TEXT,
    image_model TEXT,
    couch_seed_version INTEGER NOT NULL DEFAULT 1,
    anky_reference_version INTEGER NOT NULL DEFAULT 1,
    artifact_schema_version INTEGER NOT NULL DEFAULT 1,
    artifact_prompt_version INTEGER NOT NULL DEFAULT 1,
    created_at TIMESTAMP NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMP NOT NULL DEFAULT NOW(),
    UNIQUE(reflection_id, artifact_schema_version, artifact_prompt_version)
);

CREATE INDEX IF NOT EXISTS idx_mirror_artifacts_fid_created
    ON mirror_artifacts(fid, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_mirror_artifacts_reflection_id
    ON mirror_artifacts(reflection_id);

CREATE INDEX IF NOT EXISTS idx_mirror_artifacts_corpus_hash
    ON mirror_artifacts(corpus_hash);
