#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
APP_DIR="$ROOT/livestream/broadcast-os"
RUN_DIR="$ROOT/livestream/run"
LOG_DIR="$ROOT/livestream/logs"
PID_FILE="$RUN_DIR/broadcast-os.pid"
LOG_FILE="$LOG_DIR/broadcast-os.log"
SECRET_FILE="$APP_DIR/data/renderer-secret.txt"
PORT="${POIESIS_LIVE_PORT:-3022}"
mkdir -p "$RUN_DIR" "$LOG_DIR" "$APP_DIR/data"

ensure_secret() {
  if [ ! -f "$SECRET_FILE" ]; then
    openssl rand -hex 24 > "$SECRET_FILE"
    chmod 600 "$SECRET_FILE"
  fi
}

case "${1:-start}" in
  start)
    ensure_secret
    if [ -f "$PID_FILE" ] && kill -0 "$(cat "$PID_FILE")" 2>/dev/null; then
      echo "broadcast OS already running pid $(cat "$PID_FILE")"
      exit 0
    fi
    cd "$APP_DIR"
    if [ ! -d node_modules ]; then bun install; fi
    RENDERER_SECRET="$(tr -d '\n' < "$SECRET_FILE")" POIESIS_LIVE_PORT="$PORT" bun run dev > "$LOG_FILE" 2>&1 &
    echo $! > "$PID_FILE"
    sleep 1
    if kill -0 "$(cat "$PID_FILE")" 2>/dev/null; then
      echo "broadcast OS started pid $(cat "$PID_FILE") on port $PORT"
      echo "local renderer: http://127.0.0.1:$PORT/renderer/today-anky-becomes?token=SECRET_FROM_$SECRET_FILE"
      echo "public renderer: https://livestream.anky.app/renderer/today-anky-becomes?token=SECRET_FROM_$SECRET_FILE"
    else
      echo "broadcast OS failed to start. log: $LOG_FILE" >&2
      exit 1
    fi
    ;;
  stop)
    if [ -f "$PID_FILE" ] && kill -0 "$(cat "$PID_FILE")" 2>/dev/null; then
      kill "$(cat "$PID_FILE")"
      rm -f "$PID_FILE"
      echo "broadcast OS stopped"
    else
      rm -f "$PID_FILE"
      echo "broadcast OS not running"
    fi
    ;;
  status)
    if [ -f "$PID_FILE" ] && kill -0 "$(cat "$PID_FILE")" 2>/dev/null; then
      echo "broadcast OS running pid $(cat "$PID_FILE") on port $PORT"
    else
      echo "broadcast OS not running"
      exit 1
    fi
    ;;
  logs)
    tail -f "$LOG_FILE"
    ;;
  renderer-url)
    ensure_secret
    echo "https://livestream.anky.app/renderer/today-anky-becomes?token=$(tr -d '
' < "$SECRET_FILE")"
    ;;
  *)
    echo "usage: $0 {start|stop|status|logs|renderer-url}" >&2
    exit 2
    ;;
esac
