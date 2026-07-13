#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p livestream/run livestream/out
rm -f livestream/run/audio.pcm livestream/out/test.flv
mkfifo livestream/run/audio.pcm
: > livestream/run/caption.txt

ANKY_AUDIO_FIFO=livestream/run/audio.pcm \
ANKY_CAPTION_FILE=livestream/run/caption.txt \
ANKY_INTRO_TEXT='local render test. anky is awake.' \
python3 livestream/anky_live_speaker.py > livestream/run/test-speaker.log 2>&1 &
SPEAKER_PID=$!
trap 'kill $SPEAKER_PID 2>/dev/null || true; rm -f livestream/run/audio.pcm' EXIT

CAPTION="livestream/run/caption.txt"
AUDIO_FIFO="livestream/run/audio.pcm"
FILTER="[0:v]format=rgba,drawbox=x=560:y=160:w=800:h=800:color=0x120F22@0.55:t=fill,drawtext=fontfile=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf:text='ANKY':fontcolor=0xF4E7D0:fontsize=118:x=(w-text_w)/2:y=410,drawtext=fontfile=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf:text='8 minutes. no backspace.':fontcolor=0x8C7CFF:fontsize=34:x=(w-text_w)/2:y=545[base0];[1:a]asplit=2[aout][aw];[aw]showwaves=s=1500x170:mode=line:colors=0xD8A657:draw=full,format=rgba[wave];[base0][wave]overlay=(W-w)/2:H-265[base1];[base1]drawtext=fontfile=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf:textfile=${CAPTION}:reload=1:fontcolor=0xF4E7D0:fontsize=42:x=(w-text_w)/2:y=h-130:box=1:boxcolor=0x00000099:boxborderw=24,drawtext=fontfile=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf:text='Anky app launch party':fontcolor=0x8C7CFF:fontsize=46:x=72:y=62,drawtext=fontfile=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf:text='the mirror does not care about the price':fontcolor=0xD8A657:fontsize=30:x=72:y=122[vout]"

ffmpeg -hide_banner -loglevel warning -y \
  -f lavfi -i color=c=0x050406:s=1920x1080:r=30 \
  -f s16le -ar 44100 -ac 1 -i "$AUDIO_FIFO" \
  -filter_complex "$FILTER" \
  -map "[vout]" -map "[aout]" \
  -t 5 \
  -c:v h264_nvenc -preset p4 -rc cbr -b:v 4500k -pix_fmt yuv420p -g 60 \
  -c:a aac -b:a 128k -ar 44100 -ac 2 \
  -f flv livestream/out/test.flv

test -s livestream/out/test.flv
bytes=$(wc -c < livestream/out/test.flv)
echo "local render ok: ${bytes} bytes"
