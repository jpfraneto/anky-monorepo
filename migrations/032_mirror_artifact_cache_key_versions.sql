-- Expand mirror artifact cache identity so image reuse follows the actual visual inputs.
-- pfp_hash is the SHA-256 of downloaded pfp image bytes, not the avatar URL.

ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS pfp_cues_prompt_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS pfp_cues_schema_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS reference_set_version INTEGER NOT NULL DEFAULT 1;

CREATE INDEX IF NOT EXISTS idx_mirror_artifacts_cache_key
    ON mirror_artifacts(
        reflection_id,
        pfp_hash,
        pfp_cues_prompt_version,
        pfp_cues_schema_version,
        reference_set_version,
        image_model,
        artifact_schema_version,
        artifact_prompt_version
    );
