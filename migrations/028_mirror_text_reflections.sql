-- Fast public mirror text cache keyed by current Farcaster corpus hash.
-- Raw casts are not stored here; only the generated public-signal reflection.

CREATE TABLE IF NOT EXISTS mirror_text_reflections (
    id TEXT PRIMARY KEY,
    fid INTEGER NOT NULL,
    username TEXT NOT NULL DEFAULT '',
    display_name TEXT NOT NULL DEFAULT '',
    avatar_url TEXT,
    follower_count INTEGER NOT NULL DEFAULT 0,
    bio TEXT NOT NULL DEFAULT '',
    cast_count INTEGER NOT NULL DEFAULT 0,
    corpus_hash TEXT NOT NULL,
    reflection_json TEXT NOT NULL,
    genesis_resonance_json TEXT NOT NULL,
    share_text TEXT NOT NULL,
    image_path TEXT,
    created_at TIMESTAMP NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMP NOT NULL DEFAULT NOW(),
    UNIQUE(fid, corpus_hash)
);

CREATE INDEX IF NOT EXISTS idx_mirror_text_reflections_fid_created
    ON mirror_text_reflections(fid, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_mirror_text_reflections_corpus_hash
    ON mirror_text_reflections(corpus_hash);
