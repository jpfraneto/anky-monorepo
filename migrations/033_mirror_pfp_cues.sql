-- Cached text-only symbolic cues extracted from public profile pictures.
-- The final mirror image generator must never receive the raw pfp as a reference image.

CREATE TABLE IF NOT EXISTS mirror_pfp_cues (
    pfp_hash TEXT NOT NULL,
    pfp_cues_prompt_version INTEGER NOT NULL,
    pfp_cues_schema_version INTEGER NOT NULL,
    pfp_cues_json TEXT NOT NULL,
    model TEXT,
    created_at TIMESTAMP NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMP NOT NULL DEFAULT NOW(),
    PRIMARY KEY (pfp_hash, pfp_cues_prompt_version, pfp_cues_schema_version)
);

CREATE INDEX IF NOT EXISTS idx_mirror_pfp_cues_versions
    ON mirror_pfp_cues(pfp_cues_prompt_version, pfp_cues_schema_version);
