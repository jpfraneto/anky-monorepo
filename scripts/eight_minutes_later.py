#!/usr/bin/env python3
"""
8 Minutes Later — Video Pipeline v1

Minimal pipeline:
1. Generate script (multi-branch: Qwen local + Claude)
2. Generate ONE static image (Flux/ComfyUI — character on couch, door behind)
3. Generate voice (ElevenLabs TTS)
4. Assemble video (FFmpeg — static image + audio, vertical 9:16)

Usage:
    python3 eight_minutes_later.py --character "Rudolf Steiner"
    python3 eight_minutes_later.py --character "The Devil" --branch qwen
    python3 eight_minutes_later.py --character "Mary Poppins" --all-branches
"""

import argparse
import json
import os
import random
import subprocess
import sys
import time
import uuid
from pathlib import Path

import requests
from dotenv import load_dotenv

# ─── Config ───────────────────────────────────────────────────────────────────

BASE_DIR = Path(__file__).parent.parent
load_dotenv(BASE_DIR / ".env")

COMFYUI_URL = "http://127.0.0.1:8188"
QWEN_URL = "http://127.0.0.1:8080/v1"
QWEN_API_KEY = "llama-cpp"
ANTHROPIC_API_KEY = os.getenv("ANTHROPIC_API_KEY", "")
ELEVENLABS_API_KEY = os.getenv("ELEVENLABS_API_KEY", "")

OUTPUT_DIR = BASE_DIR / "videos" / "eight_minutes_later"
OUTPUT_DIR.mkdir(parents=True, exist_ok=True)

# ─── Script Generation ────────────────────────────────────────────────────────

SCRIPT_SYSTEM_PROMPT = """You are writing a script for a short video show called "8 Minutes Later".

FORMAT:
A character sits on a couch. Behind them is a door — the door is the portal INTO life.
The character talks about what they think they'll write in their Anky session.
Then 8 minutes pass. They walk through the door and come back transformed.
They share what actually emerged — the shadow they didn't know they were carrying.

THE SCRIPT HAS TWO ACTS:

ACT 1 — "BEFORE" (approx 20-25 seconds of speech):
The character speaks directly to camera, sitting on the couch. They share what they
EXPECT to write about. This is their surface self — performative, defensive, or
genuinely unaware. It should sound like how this character would normally present
themselves to the world.

ACT 2 — "8 MINUTES LATER" (approx 45-50 seconds of speech):
The character has walked through the door and back. They share what actually came
out of the writing. This is raw, honest, unexpected. The shadow illuminated. Not
fixed — just SEEN. The tone shifts from performance to revelation.

RULES:
- Write in raw first-person voice, like someone actually speaking
- Include hesitations, self-corrections, "lol" moments, real speech patterns
- The shadow moment should feel earned, not clinical
- NO therapist speak, NO guru energy, NO moralizing
- The character should surprise themselves with what they wrote
- Total script should be ~150-180 words for an 88-second video
- Mark acts clearly with [BEFORE] and [8 MINUTES LATER]

Example of the energy (Rudolf Steiner):

[BEFORE]
I guess I'll write about the spiritual planes again. I mean, that's what people expect from me, right? The esoteric stuff. Though honestly I'm noticing I keep wanting to sound important and that already feels suspicious. Who's deciding what's important anyway?

[8 MINUTES LATER]
Okay so... I didn't write about spiritual planes at all. I wrote about this kid at the festival — this little blue fellow who was just reaching up at the lantern. And I realized I feel sad about all the years I've spent trying to improve myself like I'm a broken chair. A flower doesn't improve itself. It unfolds. And I typed "arriving" wrong earlier and didn't fix it and maybe that's the point. Maybe reality has no backspace. And that feels... strangely relieving.

See how that works? Before = performance. After = the thing they didn't know they needed to say.

Now write this for the character I give you."""

SCRIPT_USER_PROMPT = """Write the "8 Minutes Later" script for: {character}

Think about who this character is — their public persona, their shadow, what they'd
expect to write about vs what would actually emerge if they sat for 8 minutes with no backspace and just let it flow.

Make it feel real. Make it hurt a little. Make it beautiful."""


def generate_script_qwen(character: str) -> str:
    """Generate script using local Qwen model (llama.cpp on port 8080)."""
    print(f"[Qwen] Generating script for: {character}")

    payload = {
        "model": "qwen3.6-27b-q4_k_m.gguf",
        "messages": [
            {"role": "system", "content": SCRIPT_SYSTEM_PROMPT},
            {"role": "user", "content": SCRIPT_USER_PROMPT.format(character=character)},
        ],
        "temperature": 0.9,
        "max_tokens": 1500,
    }

    resp = requests.post(
        f"{QWEN_URL}/chat/completions",
        headers={"Authorization": f"Bearer {QWEN_API_KEY}", "Content-Type": "application/json"},
        json=payload,
        timeout=120,
    )
    resp.raise_for_status()
    content = resp.json()["choices"][0]["message"]["content"]
    print(f"[Qwen] Generated {len(content)} chars")
    return content


def generate_script_claude(character: str) -> str:
    """Generate script using Claude API."""
    if not ANTHROPIC_API_KEY:
        print("[Claude] No API key found, skipping.")
        return None

    print(f"[Claude] Generating script for: {character}")

    import anthropic
    client = anthropic.Anthropic(api_key=ANTHROPIC_API_KEY)

    message = client.messages.create(
        model="claude-sonnet-4-20250514",
        max_tokens=1500,
        temperature=0.9,
        system=SCRIPT_SYSTEM_PROMPT,
        messages=[{"role": "user", "content": SCRIPT_USER_PROMPT.format(character=character)}],
    )
    content = message.content[0].text
    print(f"[Claude] Generated {len(content)} chars")
    return content


def generate_script_grok(character: str) -> str:
    """Generate script using Grok API (xAI)."""
    grok_key = os.getenv("GROK_API_KEY", "")
    if not grok_key:
        print("[Grok] No API key found, skipping.")
        return None

    print(f"[Grok] Generating script for: {character}")

    payload = {
        "model": "grok-2-latest",
        "messages": [
            {"role": "system", "content": SCRIPT_SYSTEM_PROMPT},
            {"role": "user", "content": SCRIPT_USER_PROMPT.format(character=character)},
        ],
        "temperature": 0.9,
        "max_tokens": 1500,
    }

    resp = requests.post(
        "https://api.x.ai/v1/chat/completions",
        headers={"Authorization": f"Bearer {grok_key}", "Content-Type": "application/json"},
        json=payload,
        timeout=120,
    )
    if resp.status_code != 200:
        print(f"[Grok] API error: {resp.status_code} — {resp.text[:200]}")
        return None
    content = resp.json()["choices"][0]["message"]["content"]
    print(f"[Grok] Generated {len(content)} chars")
    return content


# ─── Image Generation (Flux/ComfyUI) ──────────────────────────────────────────

def build_couch_workflow(prompt: str, client_id: str) -> dict:
    """Build ComfyUI workflow for 1024x1024 image with Anky LoRA."""
    return {
        "client_id": client_id,
        "prompt": {
            "1": {"class_type": "UNETLoader", "inputs": {"unet_name": "flux1-dev.safetensors", "weight_dtype": "fp8_e4m3fn"}},
            "2": {"class_type": "VAELoader", "inputs": {"vae_name": "ae.safetensors"}},
            "3": {"class_type": "DualCLIPLoader", "inputs": {"clip_name1": "clip_l.safetensors", "clip_name2": "t5xxl_fp8_e4m3fn.safetensors", "type": "flux"}},
            "4": {"class_type": "LoraLoader", "inputs": {"model": ["1", 0], "clip": ["3", 0], "lora_name": "anky_flux_lora_v2.safetensors", "strength_model": 0.85, "strength_clip": 0.85}},
            "5": {"class_type": "CLIPTextEncode", "inputs": {"clip": ["4", 1], "text": prompt}},
            "6": {"class_type": "EmptyLatentImage", "inputs": {"width": 1024, "height": 1024, "batch_size": 1}},
            "7": {"class_type": "KSampler", "inputs": {
                "model": ["4", 0], "positive": ["5", 0], "negative": ["5", 0],
                "latent_image": ["6", 0], "seed": random.randint(0, 2**32),
                "steps": 20, "cfg": 3.5, "sampler_name": "euler", "scheduler": "simple", "denoise": 1.0
            }},
            "8": {"class_type": "VAEDecode", "inputs": {"samples": ["7", 0], "vae": ["2", 0]}},
            "9": {"class_type": "SaveImage", "inputs": {"images": ["8", 0], "filename_prefix": "8min_later"}},
        }
    }


def generate_image_prompt(character: str) -> str:
    """Generate the image prompt for the character on the couch."""
    base_prompt = (
        f"A medium shot of {character} sitting on a worn leather couch in a dimly lit room. "
        f"Behind them is a tall wooden door, slightly ajar, with warm golden light spilling "
        f"through the crack. The room feels intimate, like a confessional booth or a therapist's "
        f"office but warmer. Cinematic lighting, shallow depth of field, film grain texture, "
        f"warm amber and deep shadows. The character looks directly at the camera with an "
        f"expression between vulnerability and quiet revelation. "
        f"Photorealistic, 8k, cinematic composition, moody atmosphere."
    )
    return base_prompt


def generate_image(character: str, session_id: str) -> Path | None:
    """Generate one image via ComfyUI and return path."""
    print(f"[Image] Generating image for: {character}")

    prompt = generate_image_prompt(character)
    client_id = str(uuid.uuid4())
    workflow = build_couch_workflow(prompt, client_id)

    resp = requests.post(f"{COMFYUI_URL}/prompt", json=workflow)
    resp.raise_for_status()
    prompt_id = resp.json()["prompt_id"]
    print(f"[Image] Queued prompt_id={prompt_id}, polling...")

    for i in range(120):
        time.sleep(3)
        h = requests.get(f"{COMFYUI_URL}/history/{prompt_id}")
        if not h.ok:
            continue
        data = h.json()
        entry = data.get(prompt_id)
        if not entry:
            if i % 10 == 0:
                print(f"[Image] Still waiting... ({i*3}s)")
            continue

        # Check for errors
        for msg in entry.get("status", {}).get("messages", []):
            if msg[0] == "execution_error":
                print(f"[Image] ERROR: {msg[1].get('exception_message')}")
                return None

        # Find output image
        outputs = entry.get("outputs", {})
        for node_output in outputs.values():
            images = node_output.get("images", [])
            if images:
                filename = images[0]["filename"]
                img_resp = requests.get(f"{COMFYUI_URL}/view?filename={filename}&type=output")
                if img_resp.ok:
                    out_path = OUTPUT_DIR / f"{session_id}_image.png"
                    with open(out_path, "wb") as f:
                        f.write(img_resp.content)
                    print(f"[Image] Saved to {out_path}")
                    return out_path

    print("[Image] TIMEOUT")
    return None


# ─── Voice Generation (ElevenLabs) ────────────────────────────────────────────

def generate_voice(script: str, session_id: str, voice_id: str = "pNInz6obpgDQGcFmaJgB") -> Path | None:
    """Generate TTS audio via ElevenLabs API.

    Default voice: 'Adam' (pNInz6obpgDQGcFmaJgB) — warm, storytelling, male.
    Override with --voice-id flag.
    """
    print(f"[Voice] Generating audio via ElevenLabs...")

    # Clean script — extract just the spoken text, remove act markers
    clean_text = script.replace("[BEFORE]", "").replace("[8 MINUTES LATER]", "")
    # Clean up extra whitespace but preserve speech patterns
    lines = [line.strip() for line in clean_text.strip().split("\n")]
    clean_text = "\n".join(lines)

    url = f"https://api.elevenlabs.io/v1/text-to-speech/{voice_id}"
    headers = {
        "xi-api-key": ELEVENLABS_API_KEY,
        "Content-Type": "application/json",
    }
    payload = {
        "text": clean_text,
        "model_id": "eleven_multilingual_v2",
        "voice_settings": {
            "stability": 0.5,
            "similarity_boost": 0.75,
        },
    }

    resp = requests.post(url, headers=headers, json=payload, timeout=60)
    if resp.status_code != 200:
        print(f"[Voice] ElevenLabs error: {resp.status_code} — {resp.text[:300]}")
        return None

    out_path = OUTPUT_DIR / f"{session_id}_voice.mp3"
    with open(out_path, "wb") as f:
        f.write(resp.content)
    print(f"[Voice] Saved to {out_path} ({len(resp.content)} bytes)")
    return out_path


# ─── Video Assembly (FFmpeg) ──────────────────────────────────────────────────

def assemble_video(image_path: Path, audio_path: Path, session_id: str, character: str) -> Path | None:
    """Assemble vertical 9:16 video: static image + audio track.

    Uses FFmpeg to create a 1080x1920 video with:
    - Image scaled to fill frame (cover)
    - Subtle Ken Burns zoom effect
    - Audio track
    - "8 Minutes Later" title overlay at start
    - Character name overlay
    """
    print(f"[Video] Assembling video...")

    video_path = OUTPUT_DIR / f"{session_id}_final.mp4"

    # FIXED duration: always 88 seconds
    # Last 8 seconds = "The Anky Pause" (silence, cursor blinking)
    TOTAL_DURATION = 88.0
    ANKY_PAUSE_DURATION = 8.0
    AUDIO_DURATION = TOTAL_DURATION - ANKY_PAUSE_DURATION  # 80s of dialogue

    fps = 25
    total_frames = int(TOTAL_DURATION * fps)

     # Extend audio to exactly TOTAL_DURATION by appending silence (Anky Pause)
   # Extend audio: voice fades out over last 3s, then silence for Anky Pause
    # Total audio = voice_duration + (88 - voice_duration) silence
    # Use afade on voice + append silence via concat
    extended_audio = OUTPUT_DIR / f"{session_id}_voice_extended.wav"
    extend_result = subprocess.run(
        ["ffmpeg", "-y",
         "-i", str(audio_path),
         "-f", "lavfi", "-i", f"anullsrc=channel_layout=mono:sample_rate=44100:d={TOTAL_DURATION}",
         "-filter_complex",
         f"[0:a]afade=t=out:st=66:d=3[faded_voice];"
         f"[faded_voice][1:a]concat=n=2:v=0:a=1[aout]",
         "-map", "[aout]",
         "-t", str(TOTAL_DURATION),
         "-c:a", "pcm_s16le",
         str(extended_audio)],
        capture_output=True, text=True, timeout=30,
    )
    if extend_result.returncode != 0:
        print(f"[Video] Audio extend error:\n{extend_result.stderr[-300:]}")
        return None

    # Build FFmpeg command
    # Filter: scale image, subtle Ken Burns zoom, fade to black in last 8s (Anky Pause)
    # The fade creates that "cursor blinking" ending mood
    fade_in_start = 0.0
    fade_in_duration = 1.5  # 1.5s fade in
    fade_out_start = TOTAL_DURATION - ANKY_PAUSE_DURATION  # start fade at 80s
    fade_out_duration = ANKY_PAUSE_DURATION  # 8s fade to black

    # Two separate fade filters chained — fade in first, then fade out
    filter_complex = (
        f"[0:v]scale=1920:1920:force_original_aspect_ratio=increase,"
        f"crop=1920:1920,"
        f"setpts=PTS-STARTPTS,"
        f"zoompan=z='min(zoom+0.0002,1.1)':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':"
        f"d={total_frames}:s=1920x1920:fps={fps} [bg];"
        f"[bg]scale=1080:1920:force_original_aspect_ratio=decrease,"
        f"pad=1080:1920:(ow-iw)/2:(oh-ih)/2:black [padded];"
        f"[padded]fade=t=in:st={fade_in_start}:d={fade_in_duration} [faded_in];"
        f"[faded_in]fade=t=out:st={fade_out_start}:d={fade_out_duration} [vid]"
    )

    cmd = [
        "ffmpeg", "-y",
        "-loop", "1", "-i", str(image_path),
        "-i", str(extended_audio),
        "-filter_complex", filter_complex,
        "-map", "[vid]",
        "-map", "1:a",
        "-c:v", "h264_nvenc", "-preset", "p4", "-cq", "18", "-b:v", "0",
        "-c:a", "aac", "-b:a", "192k",
        "-t", str(TOTAL_DURATION),
        "-pix_fmt", "yuv420p",
        str(video_path),
    ]

    print(f"[Video] Running FFmpeg (fixed {TOTAL_DURATION:.0f}s — {AUDIO_DURATION:.0f}s audio + {ANKY_PAUSE_DURATION:.0f}s Anky Pause)...")
    result = subprocess.run(cmd, capture_output=True, text=True, timeout=120)
    if result.returncode != 0:
        print(f"[Video] FFmpeg error:\n{result.stderr[-500:]}")
        return None

    print(f"[Video] Saved to {video_path}")
    return video_path


# ─── Main Pipeline ────────────────────────────────────────────────────────────

def run_pipeline(character: str, branch: str = "qwen", all_branches: bool = False, voice_id: str = "pNInz6obpgDQGcFmaJgB"):
    """Run the full 8 Minutes Later pipeline."""
    session_id = uuid.uuid4().hex[:16]
    print(f"\n{'='*60}")
    print(f"8 MINUTES LATER — Session {session_id}")
    print(f"Character: {character}")
    print(f"{'='*60}\n")

    # Step 1: Generate script(s)
    scripts = {}

    if all_branches or branch in ("qwen", "all"):
        qwen_script = generate_script_qwen(character)
        if qwen_script:
            scripts["qwen"] = qwen_script

    if all_branches or branch == "claude":
        claude_script = generate_script_claude(character)
        if claude_script:
            scripts["claude"] = claude_script

    if all_branches or branch == "grok":
        grok_script = generate_script_grok(character)
        if grok_script:
            scripts["grok"] = grok_script

    if not scripts:
        print("[ERROR] No scripts generated. Check API keys and model availability.")
        return None

    # Save all scripts
    for name, script in scripts.items():
        script_path = OUTPUT_DIR / f"{session_id}_script_{name}.txt"
        with open(script_path, "w") as f:
            f.write(f"# 8 Minutes Later — {character}\n")
            f.write(f"# Branch: {name}\n")
            f.write(f"# Session: {session_id}\n\n")
            f.write(script)
        print(f"[Script] {name} saved to {script_path}")

    # Pick the primary script (first one generated, or let user choose later)
    primary_branch = list(scripts.keys())[0]
    primary_script = scripts[primary_branch]
    print(f"\n[Pipeline] Using {primary_branch} branch as primary script")

    # Step 2: Generate image
    image_path = generate_image(character, session_id)
    if not image_path:
        print("[ERROR] Image generation failed.")
        return None

    # Step 3: Generate voice
    audio_path = generate_voice(primary_script, session_id, voice_id)
    if not audio_path:
        print("[ERROR] Voice generation failed.")
        return None

    # Step 4: Assemble video
    video_path = assemble_video(image_path, audio_path, session_id, character)
    if not video_path:
        print("[ERROR] Video assembly failed.")
        return None

    # Summary
    print(f"\n{'='*60}")
    print(f"PIPELINE COMPLETE")
    print(f"{'='*60}")
    print(f"Character:  {character}")
    print(f"Branch:     {primary_branch}")
    print(f"Video:      {video_path}")
    print(f"Duration:   ~88s")
    print(f"Resolution: 1080x1920 (vertical 9:16)")
    if len(scripts) > 1:
        print(f"\nAlternative scripts saved:")
        for name, script in scripts.items():
            if name != primary_branch:
                print(f"  - {name}: {OUTPUT_DIR / f'{session_id}_script_{name}.txt'}")
    print(f"{'='*60}\n")

    return video_path


# ─── CLI ──────────────────────────────────────────────────────────────────────

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="8 Minutes Later — Video Pipeline")
    parser.add_argument("--character", type=str, required=True, help="Character name (e.g., 'Rudolf Steiner', 'The Devil', 'Mary Poppins')")
    parser.add_argument("--branch", type=str, default="qwen", choices=["qwen", "claude", "grok"], help="Which model to use for script (default: qwen)")
    parser.add_argument("--all-branches", action="store_true", help="Generate scripts from ALL models, use first as primary")
    parser.add_argument("--voice-id", type=str, default="pNInz6obpgDQGcFmaJgB", help="ElevenLabs voice ID (default: Adam)")

    args = parser.parse_args()
    run_pipeline(args.character, args.branch, args.all_branches, args.voice_id)
