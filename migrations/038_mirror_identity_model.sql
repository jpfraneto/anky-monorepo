-- Make Anky Mirrors identity semantics explicit.
-- fid remains as a legacy alias for target_fid: the Farcaster identity being reflected.
-- viewer_fid is the Farcaster user performing read/summon/gift actions.

ALTER TABLE mirror_text_reflections ADD COLUMN IF NOT EXISTS target_fid INTEGER;
UPDATE mirror_text_reflections SET target_fid = fid WHERE target_fid IS NULL;
ALTER TABLE mirror_text_reflections ALTER COLUMN target_fid SET NOT NULL;

ALTER TABLE mirror_reflection_reads ADD COLUMN IF NOT EXISTS viewer_fid INTEGER;
ALTER TABLE mirror_reflection_reads ADD COLUMN IF NOT EXISTS target_fid INTEGER;
UPDATE mirror_reflection_reads r
SET viewer_fid = COALESCE(r.viewer_fid, r.fid),
    target_fid = COALESCE(r.target_fid, t.fid)
FROM mirror_text_reflections t
WHERE r.reflection_id = t.id;
UPDATE mirror_reflection_reads SET viewer_fid = fid WHERE viewer_fid IS NULL;
UPDATE mirror_reflection_reads SET target_fid = fid WHERE target_fid IS NULL;
ALTER TABLE mirror_reflection_reads ALTER COLUMN viewer_fid SET NOT NULL;
ALTER TABLE mirror_reflection_reads ALTER COLUMN target_fid SET NOT NULL;

ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS target_fid INTEGER;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS summoned_by_fid INTEGER;
UPDATE mirror_artifacts SET target_fid = fid WHERE target_fid IS NULL;
ALTER TABLE mirror_artifacts ALTER COLUMN target_fid SET NOT NULL;

ALTER TABLE mirror_gifts ADD COLUMN IF NOT EXISTS viewer_fid INTEGER;
ALTER TABLE mirror_gifts ADD COLUMN IF NOT EXISTS target_fid INTEGER;
ALTER TABLE mirror_gifts ADD COLUMN IF NOT EXISTS artifact_id TEXT;
UPDATE mirror_gifts
SET viewer_fid = COALESCE(viewer_fid, giver_fid),
    target_fid = COALESCE(target_fid, recipient_fid),
    artifact_id = COALESCE(artifact_id, claimed_artifact_id);
ALTER TABLE mirror_gifts ALTER COLUMN viewer_fid SET NOT NULL;
ALTER TABLE mirror_gifts ALTER COLUMN target_fid SET NOT NULL;

DROP INDEX IF EXISTS idx_mirror_text_reflections_versioned_cache;
CREATE UNIQUE INDEX IF NOT EXISTS idx_mirror_text_reflections_target_versioned_cache
    ON mirror_text_reflections(target_fid, corpus_hash, mirror_prompt_version, mirror_schema_version);

CREATE INDEX IF NOT EXISTS idx_mirror_reflection_reads_viewer_target
    ON mirror_reflection_reads(viewer_fid, target_fid, reflection_id, corpus_hash);

CREATE UNIQUE INDEX IF NOT EXISTS idx_mirror_reflection_reads_viewer_target_unique
    ON mirror_reflection_reads(viewer_fid, target_fid, reflection_id, corpus_hash);

CREATE INDEX IF NOT EXISTS idx_mirror_artifacts_target_status_created
    ON mirror_artifacts(target_fid, status, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_mirror_gifts_viewer_target_status
    ON mirror_gifts(viewer_fid, target_fid, status);
