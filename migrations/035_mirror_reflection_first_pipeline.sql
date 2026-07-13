-- Reflection-first / artifact-second mirror pipeline hardening.
-- Public corpus and pfp cues are saved before any artifact can be generated.

CREATE TABLE IF NOT EXISTS mirror_public_corpora (
    corpus_hash TEXT PRIMARY KEY,
    fid INTEGER NOT NULL,
    provider TEXT NOT NULL DEFAULT 'neynar',
    corpus_json TEXT NOT NULL,
    raw_corpus_hash TEXT,
    selection_hash TEXT,
    created_at TIMESTAMP NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_mirror_public_corpora_fid_created
    ON mirror_public_corpora(fid, created_at DESC);

ALTER TABLE mirror_text_reflections ADD COLUMN IF NOT EXISTS pfp_hash TEXT;
ALTER TABLE mirror_text_reflections ADD COLUMN IF NOT EXISTS public_corpus_json TEXT;
ALTER TABLE mirror_text_reflections ADD COLUMN IF NOT EXISTS evidence_ledger_json TEXT NOT NULL DEFAULT '[]';
ALTER TABLE mirror_text_reflections ADD COLUMN IF NOT EXISTS signal_map_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE mirror_text_reflections ADD COLUMN IF NOT EXISTS pfp_cues_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE mirror_text_reflections ADD COLUMN IF NOT EXISTS pfp_cues_prompt_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE mirror_text_reflections ADD COLUMN IF NOT EXISTS pfp_cues_schema_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE mirror_text_reflections ADD COLUMN IF NOT EXISTS model_provider TEXT;
ALTER TABLE mirror_text_reflections ADD COLUMN IF NOT EXISTS model_name TEXT;
ALTER TABLE mirror_text_reflections ADD COLUMN IF NOT EXISTS provider_response_id TEXT;

ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS status TEXT NOT NULL DEFAULT 'created';
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS image_provider TEXT;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS provider_response_id TEXT;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS provider_response_json TEXT;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS cost_usd REAL;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS image_prompt_builder_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS failure_reason TEXT;

CREATE INDEX IF NOT EXISTS idx_mirror_artifacts_status
    ON mirror_artifacts(status);

CREATE INDEX IF NOT EXISTS idx_mirror_artifacts_reflection_status
    ON mirror_artifacts(reflection_id, status);
