#!/usr/bin/env bash
set -euo pipefail

ROOT="/home/kithkui/anky"
ENGINE_DIR="$ROOT/livestream/speech-engine"
LOG_DIR="$ROOT/livestream/logs"
RUN_DIR="$ROOT/livestream/run"
PID_FILE="$RUN_DIR/speech-engine.pid"
LOG_FILE="$LOG_DIR/speech-engine-server.log"
PORT="${SPEECH_ENGINE_PORT:-3011}"
PUBLIC_URL="https://voice.anky.app"
LOCAL_URL="http://127.0.0.1:${PORT}"
LIVESTREAM_PASSWORD="${LIVESTREAM_PASSWORD:-10082023}"

cd "$ROOT"
mkdir -p "$LOG_DIR" "$RUN_DIR" "$ROOT/livestream/transcripts" "$ROOT/livestream/clip-candidates"

action="${1:-start}"

is_running() {
  [[ -f "$PID_FILE" ]] && kill -0 "$(cat "$PID_FILE")" 2>/dev/null
}

stop_engine() {
  if is_running; then
    echo "stopping speech engine pid $(cat "$PID_FILE")"
    kill "$(cat "$PID_FILE")" 2>/dev/null || true
    sleep 1
  fi
  pkill -f "$ENGINE_DIR/server.mjs" 2>/dev/null || true
  rm -f "$PID_FILE"
}

ensure_deps() {
  if [[ ! -d "$ENGINE_DIR/node_modules" ]]; then
    echo "installing speech-engine node dependencies..."
    (cd "$ENGINE_DIR" && npm install)
  fi
}

ensure_tunnel() {
  if command -v systemctl >/dev/null 2>&1 && systemctl --user list-unit-files cloudflared-anky.service >/dev/null 2>&1; then
    if ! systemctl --user is-active --quiet cloudflared-anky.service; then
      echo "starting cloudflared-anky.service..."
      systemctl --user start cloudflared-anky.service
    fi
  elif ! pgrep -f "cloudflared.*tunnel" >/dev/null 2>&1; then
    echo "starting cloudflared tunnel from ~/.cloudflared/config.yml..."
    nohup cloudflared tunnel run > "$LOG_DIR/cloudflared-voice.log" 2>&1 &
  fi
}

wait_for_health() {
  echo -n "waiting for local speech engine"
  for _ in $(seq 1 40); do
    if curl -fsS "$LOCAL_URL/health" >/dev/null 2>&1; then
      echo " ok"
      return 0
    fi
    echo -n "."
    sleep 0.5
  done
  echo " failed"
  echo "--- last server log lines ---"
  tail -80 "$LOG_FILE" 2>/dev/null || true
  return 1
}

case "$action" in
  start)
    ensure_deps
    ensure_tunnel
    stop_engine
    : > "$RUN_DIR/caption.txt"
    echo "starting Anky livestream voice console..."
    (
      cd "$ENGINE_DIR"
      ALLOW_PUBLIC_VOICE=1 LIVESTREAM_PASSWORD="$LIVESTREAM_PASSWORD" SPEECH_ENGINE_PORT="$PORT" nohup ./start_server.sh > "$LOG_FILE" 2>&1 &
      echo $! > "$PID_FILE"
    )
    wait_for_health
    echo ""
    echo "livestream voice console ready"
    echo "local:  $LOCAL_URL"
    echo "public: $PUBLIC_URL"
    echo "logs:   $LOG_FILE"
    echo ""
    echo "open OBS and capture browser/audio. start with:"
    echo "anky, today we're making the tiktok about ___"
    ;;
  stop)
    stop_engine
    echo "livestream speech engine stopped. cloudflared service left running."
    ;;
  restart)
    "$0" stop
    "$0" start
    ;;
  status)
    if is_running; then
      echo "speech engine running pid $(cat "$PID_FILE")"
    else
      echo "speech engine not running from pid file"
    fi
    curl -fsS "$LOCAL_URL/health" || true
    echo ""
    if command -v systemctl >/dev/null 2>&1; then
      systemctl --user is-active cloudflared-anky.service 2>/dev/null || true
    fi
    ;;
  logs)
    tail -f "$LOG_FILE"
    ;;
  *)
    echo "usage: $0 {start|stop|restart|status|logs}" >&2
    exit 2
    ;;
esac
