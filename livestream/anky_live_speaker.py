#!/usr/bin/env python3
"""Audio feeder for Anky Twitch livestream.

Writes continuous raw PCM silence to a FIFO, and replaces silence with ElevenLabs
TTS when lines are typed into stdin. Secrets are read only from env vars.
"""
import os
import sys
import time
import json
import select
import requests
from pathlib import Path

FIFO = Path(os.environ.get("ANKY_AUDIO_FIFO", "livestream/run/audio.pcm"))
COMMAND_FIFO = Path(os.environ.get("ANKY_COMMAND_FIFO", "livestream/run/say.fifo"))
CAPTION = Path(os.environ.get("ANKY_CAPTION_FILE", "livestream/run/caption.txt"))
VOICE_ID = os.environ.get("ELEVENLABS_VOICE_ID", "JBFqnCBsd6RMkjVDRZzb")
MODEL_ID = os.environ.get("ELEVENLABS_MODEL_ID", "eleven_flash_v2_5")
SAMPLE_RATE = 44100
CHANNELS = 1
CHUNK_MS = 50
SILENCE = b"\x00\x00" * int(SAMPLE_RATE * CHANNELS * CHUNK_MS / 1000)

INTRO = os.environ.get(
    "ANKY_INTRO_TEXT",
    "welcome. this is anky. the mirror does not care about the price. write for eight minutes. meet what is here."
)


def log(msg: str):
    print(f"[anky-live-speaker] {msg}", flush=True)


def caption(text: str):
    CAPTION.parent.mkdir(parents=True, exist_ok=True)
    safe = text.replace("\n", " ").strip()
    if len(safe) > 180:
        safe = safe[:177] + "..."
    CAPTION.write_text(safe, encoding="utf-8")


def tts_pcm_stream(text: str):
    api_key = os.environ.get("ELEVENLABS_API_KEY")
    if not api_key:
        log("ELEVENLABS_API_KEY is not set; cannot speak yet")
        return
    url = f"https://api.elevenlabs.io/v1/text-to-speech/{VOICE_ID}/stream"
    params = {"output_format": "pcm_44100"}
    payload = {
        "text": text,
        "model_id": MODEL_ID,
        "voice_settings": {
            "stability": 0.45,
            "similarity_boost": 0.75,
            "style": 0.10,
            "use_speaker_boost": True,
            "speed": 0.92,
        },
    }
    headers = {"xi-api-key": api_key, "Content-Type": "application/json"}
    with requests.post(url, params=params, headers=headers, data=json.dumps(payload), stream=True, timeout=60) as r:
        if r.status_code >= 400:
            log(f"ElevenLabs error HTTP {r.status_code}: {r.text[:300]}")
            return
        for chunk in r.iter_content(chunk_size=4096):
            if chunk:
                yield chunk


def speak(out, text: str):
    text = text.strip()
    if not text:
        return
    caption(text)
    log(f"speaking {len(text)} chars with voice={VOICE_ID} model={MODEL_ID}")
    wrote = False
    for chunk in tts_pcm_stream(text) or []:
        out.write(chunk)
        out.flush()
        wrote = True
    if not wrote:
        # keep caption visible briefly if TTS failed
        for _ in range(20):
            out.write(SILENCE)
            out.flush()
            time.sleep(CHUNK_MS / 1000)
    caption("")


def open_command_fifo():
    try:
        COMMAND_FIFO.parent.mkdir(parents=True, exist_ok=True)
        if not COMMAND_FIFO.exists():
            os.mkfifo(COMMAND_FIFO)
        fd = os.open(COMMAND_FIFO, os.O_RDWR | os.O_NONBLOCK)
        return os.fdopen(fd, "r", buffering=1, encoding="utf-8", errors="replace")
    except Exception as e:
        log(f"command fifo unavailable: {e}")
        return None


def read_ready_line(command_file=None):
    sources = [sys.stdin]
    if command_file is not None:
        sources.append(command_file)
    ready, _, _ = select.select(sources, [], [], 0)
    for src in ready:
        line = src.readline()
        if line:
            return line.rstrip("\n")
    return None


def main():
    FIFO.parent.mkdir(parents=True, exist_ok=True)
    CAPTION.parent.mkdir(parents=True, exist_ok=True)
    caption("anky app launch party")
    command_file = open_command_fifo()
    if command_file is not None:
        log(f"command fifo ready {COMMAND_FIFO}")
    log(f"waiting for ffmpeg to open fifo {FIFO}")
    with open(FIFO, "wb", buffering=0) as out:
        log("fifo connected")
        if INTRO:
            speak(out, INTRO)
        while True:
            line = read_ready_line(command_file)
            if line is not None:
                if line.strip() in {"/quit", "/exit"}:
                    log("quit requested")
                    break
                speak(out, line)
            out.write(SILENCE)
            out.flush()
            time.sleep(CHUNK_MS / 1000)


if __name__ == "__main__":
    try:
        main()
    except BrokenPipeError:
        log("fifo closed")
