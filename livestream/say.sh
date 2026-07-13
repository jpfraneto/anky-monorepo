#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ ! -p livestream/run/say.fifo ]]; then
  echo "livestream/run/say.fifo is not open. start launch_twitch.sh first." >&2
  exit 1
fi
if [[ $# -gt 0 ]]; then
  printf '%s\n' "$*" > livestream/run/say.fifo
else
  while IFS= read -r line; do
    printf '%s\n' "$line" > livestream/run/say.fifo
  done
fi
