-- LoRA dataset discipline for Anky Mirrors artifacts:
-- per-generation log of validator results, variety axes for distribution-skew
-- tracking across the 888-image collection, and the on-model check verdict.
-- Plus the reflection-side seen-score gate report.

ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS validator_json TEXT;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS scene_family TEXT;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS lighting_recipe TEXT;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS pose_category TEXT;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS prompt_authoring TEXT;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS on_model_check_json TEXT;
ALTER TABLE mirror_artifacts ADD COLUMN IF NOT EXISTS on_model_passed BOOLEAN;

ALTER TABLE mirror_text_reflections ADD COLUMN IF NOT EXISTS seen_score_json TEXT;
