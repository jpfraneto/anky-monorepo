#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p livestream/run livestream/logs livestream/assets

if [[ -f livestream/.env.local ]]; then
  set -a
  # shellcheck disable=SC1091
  source livestream/.env.local
  set +a
fi

if [[ -z "${TWITCH_STREAM_KEY:-}" ]]; then
  echo "TWITCH_STREAM_KEY is not set" >&2
  exit 1
fi

rm -f livestream/run/audio.pcm livestream/run/say.fifo
mkfifo livestream/run/audio.pcm
mkfifo livestream/run/say.fifo
: > livestream/run/caption.txt

ANKY_AUDIO_FIFO=livestream/run/audio.pcm \
ANKY_COMMAND_FIFO=livestream/run/say.fifo \
ANKY_CAPTION_FILE=livestream/run/caption.txt \
python3 livestream/anky_live_speaker.py > livestream/logs/speaker.log 2>&1 &
SPEAKER_PID=$!
echo "$SPEAKER_PID" > livestream/run/speaker.pid

cleanup() {
  kill "$SPEAKER_PID" 2>/dev/null || true
}
trap cleanup EXIT

bash livestream/start_twitch.sh
