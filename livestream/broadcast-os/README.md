# Anky Broadcast OS — first slice

This is the first runnable slice of the `Tonight Anky Becomes` broadcast operating system.

Rule:

Poiesis decides. The Mac renders. OBS broadcasts.

This package provides:

- a dumb OBS renderer page
- a strict 1920×1080 stage
- named clipped slots for every dynamic element
- scene modes: `live`, `intro`, `feature`, `interview`
- `?debug=layout` slot outlines and state summary
- a WebSocket event bus
- a small show-state contract
- a local JSONL event log
- manual director endpoints for center art, quotes, and ticker

It does not yet provide X login, art upload, moderation, market discovery, or transcription. Those are future workers attached to the same event bus.

## Run

```bash
cd /home/kithkui/anky
make broadcast-os
```

Renderer URL for OBS Browser Source:

```text
https://livestream.anky.app/renderer/today-anky-becomes?token=<renderer-secret>
```

Debug layout preview:

```text
https://livestream.anky.app/renderer/today-anky-becomes?token=<renderer-secret>&debug=layout
```

Scene previews:

```text
&scene=intro
&scene=live
&scene=feature
&scene=interview
```

Print the full OBS URL on Poiesis with:

```bash
make broadcast-os-renderer-url
```

Health:
```text
https://livestream.anky.app/health
```

Current state:

```text
https://livestream.anky.app/api/shows/today-anky-becomes/state
```

## Manual event examples

Send a quote:

```bash
curl -X POST http://127.0.0.1:3021/api/shows/today-anky-becomes/director/quote   -H 'content-type: application/json'   -d '{"speaker":"Einstein","text":"You built thinking machines before asking what thought is for."}'
```

Send center image:

```bash
curl -X POST http://127.0.0.1:3021/api/shows/today-anky-becomes/director/center   -H 'content-type: application/json'   -d '{"src":"https://example.com/image.png","caption":"viewer art","handle":"artist"}'
```

Send ticker:

```bash
curl -X POST http://127.0.0.1:3021/api/shows/today-anky-becomes/director/ticker   -H 'content-type: application/json'   -d '{"items":[{"symbol":"ANKY","chainId":"base","priceChange24h":12.4,"volume24h":123456,"liquidityUsd":42000}]}'
```

Events persist to:

```text
livestream/broadcast-os/data/show-events.jsonl
```
