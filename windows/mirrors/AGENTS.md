# AGENTS.md — Anky Mirrors Window

You are working inside the Anky Mirrors window.

Mission:
keep the Farcaster mirror miniapp and mirror artifact pipeline understandable, bounded, and shippable without loading the entire Anky monorepo into context.

This is the correct place to start Codex/Hermes work for:

- mirror.anky.app Farcaster miniapp UX
- public Farcaster identity reflections
- reflection-first mirror pipeline
- mirror artifact/image generation
- mirror gallery/detail flows
- gifting/read/summon behavior
- mirror metadata/supply/mint API surfaces
- mirror prompt/image/schema versioning

Do not begin by opening `~/anky` root context.
Begin here.

## Allowed primary files

Frontend / miniapp surface:

- `../../templates/mirror_miniapp.html`
- `../../static/mirror-farcaster.json`
- `../../static/images/anky/anky-mirror.webp`

Subdomain host:

- `../../src/middleware/subdomain.rs`

Route registration:

- `../../src/routes/mod.rs`
  - only the `mirror` module declaration
  - only `/api/mirror/*`, `/image.png`, `/splash.png` route registration

Mirror backend island:

- `../../src/routes/mirror.rs`

Mirror signal/interpreting services:

- `../../src/services/mirror_signal.rs`
- `../../src/services/openai_image.rs`
- `../../src/services/openrouter.rs` only when image/provider plumbing requires it
- `../../src/services/neynar.rs` only when Farcaster fetch/search behavior requires it

Database/query support:

- `../../src/db/queries.rs` only mirror-related query functions
- `../../migrations/028_mirror_text_reflections.sql`
- `../../migrations/029_version_mirror_text_reflections.sql`
- `../../migrations/030_mirror_artifacts.sql`
- `../../migrations/031_mirror_supply_888.sql`
- `../../migrations/032_mirror_artifact_cache_key_versions.sql`
- `../../migrations/033_mirror_pfp_cues.sql`
- `../../migrations/034_mirror_gifts.sql`
- `../../migrations/035_mirror_reflection_first_pipeline.sql`
- `../../migrations/036_mirror_reflection_reads.sql`
- `../../migrations/037_mirror_artifact_state_hardening.sql`
- `../../migrations/038_mirror_identity_model.sql`

Doctrine/source of truth:

- `../../AGENTS.md` only the `mirror miniapp behavior` section
- this file
- `README.md`

## Files to avoid unless explicitly necessary

Do not inspect or edit these unless the task directly requires it and you explain why first:

- `../../apps/anky-mobile/**`
- `../../solana/**`
- `../../livestream/**`
- `../../secrets/**`
- `.env` files or keypairs
- unrelated route files
- unrelated templates
- full root documentation passes

## Current architecture

The mirror pipeline is now extracted from the giant API file into:

- `src/routes/mirror.rs`

`src/routes/api.rs` keeps a compatibility re-export for shared item helpers used by Swift/mobile routes:

- `AnkyItems`
- `items_system_prompt`
- `items_user_prompt_from_writing`
- `derive_items`

Route registration happens in `src/routes/mod.rs` through the `mirror` module.

`mirror.anky.app` is served by `src/middleware/subdomain.rs`, which embeds `templates/mirror_miniapp.html` with `include_str!`. Template edits require `cargo build`/restart to affect production binary behavior.

## Mirror invariants

- mirror.anky.app is the Farcaster mirror surface.
- The result screen is object-first: artifact/image first, reflection below, public slideshow below.
- Reflection must be read before artifact reveal/summon becomes meaningful.
- Artifact generation must not pass the raw Farcaster PFP into GPT Image 2.
- PFP can be cached and converted into compact symbolic `pfp_cues` only.
- CTA should keep pointing people toward the Anky writing app and/or mirror gift/summon flow.
- Public copy should be direct, sparse, non-corporate, non-guru.
- Anky uses `it` pronouns.

## Verification

After backend route or Rust changes:

```bash
cd ~/anky
cargo check
```

After template-only work:

```bash
cd ~/anky
cargo check
```

If behavior changes and the runtime needs to serve it:

```bash
cd ~/anky
cargo build --release
# then restart the existing runtime process/service; do not invent deployment targets
```

## Starter prompt for future Codex sessions

Use this when opening Codex from `~/anky/windows/mirrors`:

```text
You are inside the Anky Mirrors window. Read AGENTS.md and README.md in this directory first. Do not scan the full monorepo. Work only on the allowed files listed here unless you explain why another file is needed. Never read .env, secrets, keypairs, or wallet files. Verify Rust changes with `cd ~/anky && cargo check`.
```
