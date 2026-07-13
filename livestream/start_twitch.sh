#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
mkdir -p livestream/run livestream/assets

if [[ -f livestream/.env.local ]]; then
  set -a
  # shellcheck disable=SC1091
  source livestream/.env.local
  set +a
fi

if [[ ! -p livestream/run/audio.pcm ]]; then
  rm -f livestream/run/audio.pcm
  mkfifo livestream/run/audio.pcm
fi
: > livestream/run/caption.txt

if [[ -z "${TWITCH_STREAM_KEY:-}" ]]; then
  echo "TWITCH_STREAM_KEY is not set" >&2
  exit 1
fi

if [[ -z "${ELEVENLABS_API_KEY:-}" ]]; then
  echo "warning: ELEVENLABS_API_KEY is not set; stream can run, but anky will be silent" >&2
fi

# Twitch recommended basics: 1080p30, H.264, AAC, keyframe interval 2s.
RTMP_URL="rtmp://live.twitch.tv/app/${TWITCH_STREAM_KEY}"
CAPTION="livestream/run/caption.txt"
AUDIO_FIFO="livestream/run/audio.pcm"
IMAGE="livestream/assets/anky.png"

if [[ -f "$IMAGE" ]]; then
  FILTER="[0:v]format=rgba[bg];[1:v]scale=900:-1,format=rgba,colorchannelmixer=aa=0.82[img];[bg][img]overlay=(W-w)/2:(H-h)/2-70[base0];[2:a]asplit=2[aout][aw];[aw]showwaves=s=1500x170:mode=line:colors=0xD8A657:draw=full,format=rgba[wave];[base0][wave]overlay=(W-w)/2:H-265[base1];[base1]drawtext=fontfile=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf:textfile=${CAPTION}:reload=1:fontcolor=0xF4E7D0:fontsize=42:line_spacing=12:x=(w-text_w)/2:y=h-130:box=1:boxcolor=0x00000099:boxborderw=24,drawtext=fontfile=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf:text='Anky app launch party':fontcolor=0x8C7CFF:fontsize=46:x=72:y=62,drawtext=fontfile=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf:text='the mirror does not care about the price':fontcolor=0xD8A657:fontsize=30:x=72:y=122[vout]"
  ffmpeg -hide_banner -loglevel info \
    -f lavfi -i color=c=0x050406:s=1920x1080:r=30 \
    -loop 1 -framerate 30 -i "$IMAGE" \
    -f s16le -ar 44100 -ac 1 -i "$AUDIO_FIFO" \
    -filter_complex "$FILTER" \
    -map "[vout]" -map "[aout]" \
    -c:v h264_nvenc -preset p4 -rc cbr -b:v 4500k -maxrate 6000k -bufsize 9000k -pix_fmt yuv420p -g 60 \
    -c:a aac -b:a 160k -ar 44100 -ac 2 \
    -f flv "$RTMP_URL"
else
  FILTER="[0:v]format=rgba,drawbox=x=560:y=160:w=800:h=800:color=0x120F22@0.55:t=fill,drawbox=x=690:y=290:w=540:h=540:color=0xD8A657@0.10:t=6,drawtext=fontfile=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf:text='ANKY':fontcolor=0xF4E7D0:fontsize=118:x=(w-text_w)/2:y=410,drawtext=fontfile=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf:text='8 minutes. no backspace.':fontcolor=0x8C7CFF:fontsize=34:x=(w-text_w)/2:y=545[base0];[1:a]asplit=2[aout][aw];[aw]showwaves=s=1500x170:mode=line:colors=0xD8A657:draw=full,format=rgba[wave];[base0][wave]overlay=(W-w)/2:H-265[base1];[base1]drawtext=fontfile=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf:textfile=${CAPTION}:reload=1:fontcolor=0xF4E7D0:fontsize=42:line_spacing=12:x=(w-text_w)/2:y=h-130:box=1:boxcolor=0x00000099:boxborderw=24,drawtext=fontfile=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf:text='Anky app launch party':fontcolor=0x8C7CFF:fontsize=46:x=72:y=62,drawtext=fontfile=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf:text='the mirror does not care about the price':fontcolor=0xD8A657:fontsize=30:x=72:y=122[vout]"
  ffmpeg -hide_banner -loglevel info \
    -f lavfi -i color=c=0x050406:s=1920x1080:r=30 \
    -f s16le -ar 44100 -ac 1 -i "$AUDIO_FIFO" \
    -filter_complex "$FILTER" \
    -map "[vout]" -map "[aout]" \
    -c:v h264_nvenc -preset p4 -rc cbr -b:v 4500k -maxrate 6000k -bufsize 9000k -pix_fmt yuv420p -g 60 \
    -c:a aac -b:a 160k -ar 44100 -ac 2 \
    -f flv "$RTMP_URL"
fi
