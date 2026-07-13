# Anky Broadcast OS

This is the source of truth for evolving `Tonight Anky Becomes` from a voice page into a serious broadcast system.

Central rule:

Poiesis decides. The Mac renders. OBS broadcasts.

The renderer is dumb, beautiful, and reliable. It does not authenticate users, rank memes, moderate art, call market APIs, or transcribe audio. It receives approved show-state events from Poiesis and renders them perfectly.

## Real architecture

```text
Audience / contributors
        ↓
livestream page
X login + art submission
        ↓
Poiesis backend
auth / moderation / market data / quote extraction / show director
        ↓
approved show events over WebSocket
        ↓
Mac renderer in OBS Browser Source
        ↓
OBS livestream to the world
```

OBS loads a renderer URL served by Poiesis, currently:

```text
https://livestream.anky.app/renderer/today-anky-becomes?token=RENDERER_SECRET
```

That renderer connects back to Poiesis on the same host:

```text
wss://livestream.anky.app/ws/shows/today-anky-becomes/renderer?token=RENDERER_SECRET
```

Everything dynamic arrives as ordered state patches.

## Two-machine deployment model

Poiesis is the backend machine.
The Mac is the broadcast machine.

Poiesis runs the repo and the services:

- `make livestream` for the voice/mask conversation surface
- `make broadcast-os` for the show-state event bus and OBS renderer
- Cloudflare tunnel routing `livestream.anky.app` to local port `3022`
- future public web, admin panel, X auth, art moderation, market workers, transcript workers, and director worker

The Mac does not need to run the backend.
The Mac opens OBS and uses a Browser Source pointed at the renderer URL served by Poiesis:

```text
https://livestream.anky.app/renderer/today-anky-becomes?token=RENDERER_SECRET
```

The Mac may eventually run a tiny quote-agent for local audio capture, but that agent streams audio to Poiesis. It does not decide what appears on screen.

Local development mode may run everything on one computer with `127.0.0.1`.
Production mode is split:

```text
Poiesis: backend / director / workers / event bus / renderer server
Mac: OBS / camera / audio / browser source / broadcast
```

## Renderer law

The renderer may:

- connect to Poiesis
- authenticate with a renderer token
- receive full state
- receive patches
- ignore stale sequence numbers
- preload assets
- animate transitions
- keep clocks running locally
- keep ticker moving locally
- survive temporary disconnects
- render only approved events
- own all placement through a strict 1920×1080 slot contract

The renderer may not:

- know what X is
- know what DEX Screener is
- know what Whisper is
- accept user uploads directly
- display unapproved content
- make market decisions
- moderate content
- read secrets beyond its renderer token

It is the temple wall where Poiesis paints.

Current geometry law lives in:

```text
livestream/broadcast-os/src/layout.mjs
```

The stage is always internally 1920×1080. Every dynamic surface renders inside a named clipped rectangle: clocks, main art, guest feed, show title card, quote panel, CTA bar, and hot memes ticker. Backend payloads provide content only; they do not decide placement.

## Pipelines

### 1. Art ingestion pipeline

```text
User watches stream page
        ↓
Clicks “Submit art”
        ↓
Logs in with X
        ↓
Uploads image
        ↓
Poiesis validates file
        ↓
Poiesis stores original + safe render copy
        ↓
Moderation / admin approval
        ↓
Approved image enters center-screen queue
        ↓
Renderer receives event
        ↓
Image appears on stream with attribution
```

No user upload goes directly on stream.

Every upload must pass:

- file type check
- file size check
- image dimension check
- metadata stripping
- re-encode to safe PNG/WebP
- duplicate detection
- content moderation
- manual approval
- queue position
- airing history

### 2. Real meme market ticker

The bottom ticker is not fake. It is a market worker.

Candidate sources:

- manual watchlist: `$ANKY`, known meme tokens, Base memes, Solana memes, Ethereum memes
- DEX Screener latest token profiles
- DEX Screener boosted/top boosted tokens
- tokens mentioned by stream/community
- tokens submitted by trusted users
- tokens manually pinned by admin

The worker fetches market data, ranks tokens, then emits `surface.ticker.set`.

The renderer keeps the infinite animation running and swaps ticker items at a clean loop boundary.

### 3. Live quote extraction pipeline

```text
OBS / microphone / system audio
        ↓
Mac quote-agent
        ↓
compressed audio chunks over WebSocket
        ↓
Poiesis transcription worker
        ↓
transcript segments
        ↓
quote extractor
        ↓
quote candidate queue
        ↓
approved / auto-approved quote
        ↓
renderer lower-third quote
```

At first, quote display stays approval-gated. JP or producer sends approved quotes to stream manually.

## Poiesis backend services

Future shape:

```text
poiesis-live/
  apps/
    public-web/      livestream page, X login, art submission
    renderer/        OBS browser source page
    admin/           moderation, show control, quote approval, ticker control
    api/             auth, uploads, show state, websocket gateway

  workers/
    art-worker/      validates and processes uploads
    market-worker/   fetches token data and ranks memes
    transcript-worker/ receives audio and creates transcript segments
    quote-worker/    extracts quote candidates
    director-worker/ decides what goes on air

  packages/
    show-state/
    database/
    auth-x/
    media/
    markets/
```

Current first slice lives in:

```text
livestream/broadcast-os/
```

It proves the bloodstream:

audience/admin input → Poiesis show event → renderer WebSocket → OBS browser source → world.

## Show director

A dedicated director decides:

- what appears
- where it appears
- for how long
- with what priority
- with what transition
- what gets suppressed
- what waits
- what gets pinned

Manual admin actions override automation.
Unsafe or unreviewed content never airs.
Renderer ignores stale sequence numbers.
Renderer preloads media before transition.

## First serious slice

Build first:

- renderer token authentication
- OBS renderer page
- WebSocket event bus
- `scene.full_state`
- `surface.center.set`
- `surface.quote.set`
- `surface.ticker.set`
- persistent local JSONL event log
- simple admin/manual event endpoints
- curated market ticker scaffold
- manual quote input

Then add:

- X login
- art upload
- media processing
- admin approval queue
- DEX Screener worker
- Mac quote-agent
- transcription worker
- quote extraction worker
- auto-generated clips from quote timestamps

## Success definition

A Mac running OBS can open the renderer page and receive approved show events from Poiesis without knowing where those events came from.

That is the difference between a toy overlay and a broadcast machine.
