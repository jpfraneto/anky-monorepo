-- Harden Anky Mirrors artifact state machine, provenance, retries, and cost observability.

ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS source_reflection_id TEXT;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS source_corpus_hash TEXT;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS pfp_cues_hash TEXT;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS evidence_objects_json TEXT NOT NULL DEFAULT '[]';
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS generation_started_at TIMESTAMP;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS generation_finished_at TIMESTAMP;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS generation_duration_ms INTEGER;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS generation_attempts INTEGER NOT NULL DEFAULT 0;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS retry_eligible BOOLEAN NOT NULL DEFAULT TRUE;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS last_provider_status INTEGER;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS last_state_transition TEXT;

-- Existing deployments may have NULL status/image fields from older paths.
UPDATE mirror_artifacts SET status = 'ready' WHERE status IS NULL AND image_path IS NOT NULL;
UPDATE mirror_artifacts SET status = 'failed' WHERE status IS NULL AND failure_reason IS NOT NULL;
UPDATE mirror_artifacts SET status = 'created' WHERE status IS NULL;
UPDATE mirror_artifacts SET status = 'failed', failure_reason = COALESCE(failure_reason, 'legacy ready artifact missing image_path') WHERE status = 'ready' AND image_path IS NULL;
UPDATE mirror_artifacts SET source_reflection_id = reflection_id WHERE source_reflection_id IS NULL;
UPDATE mirror_artifacts SET source_corpus_hash = corpus_hash WHERE source_corpus_hash IS NULL;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint
        WHERE conname = 'mirror_artifacts_status_check'
    ) THEN
        ALTER TABLE mirror_artifacts
            ADD CONSTRAINT mirror_artifacts_status_check
            CHECK (status IN ('created', 'generating', 'ready', 'failed'));
    END IF;
END $$;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint
        WHERE conname = 'mirror_artifacts_ready_requires_image_path'
    ) THEN
        ALTER TABLE mirror_artifacts
            ADD CONSTRAINT mirror_artifacts_ready_requires_image_path
            CHECK (status <> 'ready' OR image_path IS NOT NULL);
    END IF;
END $$;

CREATE UNIQUE INDEX IF NOT EXISTS idx_mirror_artifacts_unique_source_prompt
    ON mirror_artifacts(reflection_id, corpus_hash, artifact_schema_version, artifact_prompt_version);

CREATE INDEX IF NOT EXISTS idx_mirror_artifacts_fid_status_created
    ON mirror_artifacts(fid, status, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_mirror_artifacts_generation_started
    ON mirror_artifacts(status, generation_started_at);
