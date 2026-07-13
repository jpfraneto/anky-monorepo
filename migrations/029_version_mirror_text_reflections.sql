-- Version public mirror text cache by prompt/schema so quality iterations do not
-- get trapped behind stale fid+corpus_hash rows.

ALTER TABLE mirror_text_reflections
    ADD COLUMN IF NOT EXISTS mirror_prompt_version INTEGER NOT NULL DEFAULT 1;

ALTER TABLE mirror_text_reflections
    ADD COLUMN IF NOT EXISTS mirror_schema_version INTEGER NOT NULL DEFAULT 1;

ALTER TABLE mirror_text_reflections
    DROP CONSTRAINT IF EXISTS mirror_text_reflections_fid_corpus_hash_key;

CREATE UNIQUE INDEX IF NOT EXISTS idx_mirror_text_reflections_versioned_cache
    ON mirror_text_reflections(fid, corpus_hash, mirror_prompt_version, mirror_schema_version);

CREATE INDEX IF NOT EXISTS idx_mirror_text_reflections_versions
    ON mirror_text_reflections(mirror_prompt_version, mirror_schema_version);
