-- Persist the sealed-read ritual before a mirror artifact may be summoned.
-- The frontend gesture is not trusted by itself; /api/mirror/summon checks this table.

CREATE TABLE IF NOT EXISTS mirror_reflection_reads (
    id TEXT PRIMARY KEY,
    fid INTEGER NOT NULL,
    reflection_id TEXT NOT NULL REFERENCES mirror_text_reflections(id) ON DELETE CASCADE,
    corpus_hash TEXT NOT NULL,
    reveal_gesture_completed BOOLEAN NOT NULL DEFAULT FALSE,
    client_read_duration_ms INTEGER,
    created_at TIMESTAMP NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMP NOT NULL DEFAULT NOW(),
    UNIQUE(fid, reflection_id, corpus_hash)
);

CREATE INDEX IF NOT EXISTS idx_mirror_reflection_reads_reflection
    ON mirror_reflection_reads(reflection_id, fid, corpus_hash);

ALTER TABLE mirror_text_reflections ADD COLUMN IF NOT EXISTS unsealed_at TIMESTAMP;
ALTER TABLE mirror_text_reflections ADD COLUMN IF NOT EXISTS reveal_gesture_completed BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE mirror_text_reflections ADD COLUMN IF NOT EXISTS read_count INTEGER NOT NULL DEFAULT 0;
ALTER TABLE mirror_text_reflections ADD COLUMN IF NOT EXISTS last_read_duration_ms INTEGER;
