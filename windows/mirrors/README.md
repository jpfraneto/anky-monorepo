# Anky Mirrors Window

Open this folder when working on the Farcaster mirrors miniapp.

```bash
cd ~/anky/windows/mirrors
codex
```

This window exists so you do not have to open the full `~/anky` monorepo context every time.

## What lives here conceptually

The mirror miniapp is not physically copied here. The source remains in the runtime body where Rust expects it.

This folder is the aperture: a bounded map, rules, and starter context for agents.

## Main source files

```text
../../templates/mirror_miniapp.html        # Farcaster miniapp frontend
../../src/routes/mirror.rs                 # Mirror backend API island
../../src/routes/mod.rs                    # Route registration for /api/mirror/*
../../src/middleware/subdomain.rs          # mirror.anky.app host/template include
../../src/services/mirror_signal.rs        # Public signal extraction + reflection shaping
../../src/services/openai_image.rs         # Mirror image/reference generation plumbing
../../static/mirror-farcaster.json         # Farcaster manifest
../../migrations/028-038_mirror_*.sql      # Mirror database history
```

## The route island

Mirror backend routes have been extracted from the old giant `src/routes/api.rs` into:

```text
../../src/routes/mirror.rs
```

`src/routes/api.rs` still re-exports a few item helpers because other runtime code historically imports them from `api`.

## Route map

Primary mirror routes:

```text
GET/POST /api/mirror/text
GET      /api/mirror/search-users
POST     /api/mirror/gift
POST     /api/mirror/read
GET      /api/mirror/debug
GET      /api/test/mirror-pipeline
POST     /api/test/mirror-upload-image
POST     /api/mirror/summon
GET      /api/mirror
GET      /api/mirror/gallery
POST     /api/mirror/chat
POST     /api/mirror/solana-mint
POST     /api/mirror/raw-mint
GET      /api/mirror/supply
GET      /api/mirror/collection-metadata
GET      /api/mirror/metadata/{id}
GET      /image.png
GET      /splash.png
```

## Important compile fact

`mirror.anky.app` serves `templates/mirror_miniapp.html` through Rust `include_str!` in `src/middleware/subdomain.rs`.

So HTML edits are not hot-loaded in the release binary. Build/restart is needed for production runtime changes.

## Safe verification

```bash
cd ~/anky
cargo check
```

Do not deploy, send transactions, read secrets, or invent a new service target from this window.

## Why this folder is named windows

Anky has many apertures: mirrors, livestreams, sojourns, social agents, future rituals.

A window is not a fork of the body.
It is a bounded way to look into it.
