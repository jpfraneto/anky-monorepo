# Anky livestream

Voice livestream runtime for `voice.anky.app`.

Public boundary: `voice.anky.app` is no longer an open microphone into the runtime. Public root should show the summon/archive page (“ping jp for him to go live”) unless JP is deliberately live. Localhost can still open the voice console for operator use.

Clipping is core distribution. Use `livestream/scripts/extract_clip_candidates.py latest` after a stream to create a first editorial cut list under `livestream/clip-candidates/`. The cut ships only if the viewer feels: “this is about me.”

## Current limits

- ElevenLabs speech engine conversation max duration: 3600 seconds (1 hour).
- Local LLM context is bounded by the server: only the last 14 transcript messages are sent per turn.
- The durable transcript is local; the voice transport can be replaced/renewed later without losing company memory.

## Transcript storage

Global append-only log:

- `~/anky/livestream/logs/speech-engine-transcript.log`

Per-session transcripts:

- `~/anky/livestream/transcripts/<timestamp>_<conversation_id>.jsonl`
- `~/anky/livestream/transcripts/<timestamp>_<conversation_id>.md`

The JSONL file is canonical data. The Markdown file is for human review after the stream.

## Go live

From the repo root:

```bash
cd /home/kithkui/anky
make livestream
```

This scaffolds the live voice session:

- creates run/log/transcript directories
- installs speech-engine npm dependencies if missing
- starts/reuses the Cloudflare tunnel for `voice.anky.app -> localhost:3011`
- restarts the local speech engine with `ALLOW_PUBLIC_VOICE=1`
- verifies `http://127.0.0.1:3011/health`
- prints both local and public URLs

Then open:

- local: `http://127.0.0.1:3011`
- public/operator: `https://voice.anky.app`

Use OBS to capture JP camera/mic + the Anky browser/audio. Start the stream with:

`anky, today we're making the tiktok about ___`

Stop after the stream:

```bash
make livestream-stop
```

Other helpers:

```bash
make livestream-status
make livestream-logs
```

After the stream, generate clip candidates:

```bash
python3 livestream/scripts/extract_clip_candidates.py latest
```
