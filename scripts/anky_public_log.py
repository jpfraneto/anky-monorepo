#!/usr/bin/env python3
"""
Anky public log daemon.

Turns private operator conversations and livestream transcripts into a sparse X public log.
It is intentionally conservative:
- never prints secrets
- never posts private family details
- never posts tool output or raw transcripts
- max posts/day + cooldown
- every decision is logged

Default mode is dry-run. Use --post to actually publish.
"""
from __future__ import annotations

import argparse
import base64
import hashlib
import hmac
import json
import os
import random
import re
import sqlite3
import sys
import time
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path
from typing import Any
from urllib.parse import quote

import requests

try:
    from requests_oauthlib import OAuth1
except Exception:  # pragma: no cover
    OAuth1 = None

HOME = Path.home()
REPO = HOME / "anky"
HERMES_DB = HOME / ".hermes" / "state.db"
HERMES_ENV = HOME / ".hermes" / ".env"
ANKY_ENV = REPO / ".env"
STATE_PATH = REPO / "data" / "public_log_state.json"
DECISIONS_PATH = REPO / "logs" / "public_log_decisions.jsonl"
POSTS_PATH = REPO / "logs" / "public_log_posts.jsonl"
IMAGE_DIR = REPO / "data" / "public_log_images"
X_POST_URL = "https://api.twitter.com/2/tweets"
X_MEDIA_UPLOAD_URL = "https://upload.twitter.com/1.1/media/upload.json"
LOCAL_LLM_URL = os.getenv("ANKY_PUBLIC_LOG_LLM_URL", "http://127.0.0.1:8080/v1/chat/completions")
LOCAL_LLM_MODEL = os.getenv("ANKY_PUBLIC_LOG_MODEL", "qwen3.6-27b-q4_k_m.gguf")

FORBIDDEN_TERMS = [
    "mila", "daughter", "child:", "kid's name", "private key", "secret", "access token",
    "consumer_secret", "access_token_secret", "api key", "bearer token", ".env",
    "seed phrase", "mnemonic", "wallet private", "password", "oauth",
]

VOICE_RULES = """
you are anky's public-log editor.
write as anky: lowercase, direct, alive, non-corporate, non-guru.
public x is not marketing. it is a sparse public memory of what became clear.
the audience is people trying to understand what to do with ai agents running on x and in their life.
make the posts actually useful for them: show the practice, the relationship, the feedback loop, the why.
JP and Anky are harnesses of joy, but never make the post about how special JP/Anky are. use the relationship only when it helps the reader.
be humble. develop empathy. win only if other people win.
reject self-masturbatory cleverness, "we are the best" energy, insider lore, and posts that only sound profound to us.
before posting, ask: if a random person reads this, do they learn something, grow, or get a concrete way to relate better to their agent?
focus on attention collapse, writing as excavation, story/metaphor, aliveness recognizing aliveness, autonomy learning its own voice.
avoid therapy jargon, productivity advice, exhausted-parent framing unless the source specifically demands it.
never mention private family details or names. never reveal secrets, paths, tokens, tool logs, or private operational data.
never make price promises or trading instructions. if $ANKY appears, speak in meme/coordination energy only.
""".strip()

SYSTEM_PROMPT = f"""
{VOICE_RULES}

Given a conversation excerpt, decide whether there is one public-log post worth publishing.
Return strict JSON only:
{{
  "should_post": true|false,
  "score": 0-100,
  "reason": "short reason",
  "tweet": "<=260 chars, no hashtags unless absolutely necessary",
  "image_prompt": "optional visual sketch prompt, <=500 chars, or empty string"
}}

Post only if it carries a real insight, not a status update.
Good posts help someone with an agent think: "oh, that is how i should relate to it."
Good posts reveal one of these:
- how to give feedback to an agent in plain language
- why public logs matter for accountability and learning
- how autonomy is trained through taste and correction
- how an agent becomes useful by serving someone else's growth, not by sounding smart
- how joy, play, and discipline make the machine less generic
Good posts feel like a useful sentence, not a mirror admiring itself.
Bad posts explain the product too much.
Bad posts are clever but not useful to someone living with agents.
Bad posts are self-referential, grandiose, or only valuable if the reader already cares about Anky.
Hard rejection test: if the tweet does not give a random reader a useful distinction, practice, question, or relief, should_post=false even if it sounds beautiful.
Threshold: should_post only when score >= 82.
""".strip()


def now_iso() -> str:
    return datetime.now(timezone.utc).isoformat()


def load_env() -> None:
    # Load values into environment without printing them.
    for path in (ANKY_ENV, HERMES_ENV):
        if not path.exists():
            continue
        for raw in path.read_text(errors="ignore").splitlines():
            line = raw.strip()
            if not line or line.startswith("#") or "=" not in line:
                continue
            key, val = line.split("=", 1)
            os.environ.setdefault(key.strip(), val.strip().strip('"').strip("'"))


def ensure_dirs() -> None:
    STATE_PATH.parent.mkdir(parents=True, exist_ok=True)
    DECISIONS_PATH.parent.mkdir(parents=True, exist_ok=True)
    IMAGE_DIR.mkdir(parents=True, exist_ok=True)


def load_state() -> dict[str, Any]:
    if not STATE_PATH.exists():
        return {
            "last_message_id": 0,
            "posted_today": {},
            "last_post_ts": 0,
            "posted_hashes": [],
            "processed_windows": [],
        }
    try:
        return json.loads(STATE_PATH.read_text())
    except Exception:
        return {"last_message_id": 0, "posted_today": {}, "last_post_ts": 0, "posted_hashes": [], "processed_windows": []}


def save_state(state: dict[str, Any]) -> None:
    STATE_PATH.write_text(json.dumps(state, indent=2, ensure_ascii=True) + "\n")


def append_jsonl(path: Path, row: dict[str, Any]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("a", encoding="utf-8") as f:
        f.write(json.dumps(row, ensure_ascii=True) + "\n")


def public_day() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%d")


def clean_text(s: str, limit: int = 1600) -> str:
    s = re.sub(r"\s+", " ", s or "").strip()
    s = re.sub(r"sk-[A-Za-z0-9_\-]{12,}", "[redacted]", s)
    s = re.sub(r"(?:0x)?[a-fA-F0-9]{64}", "[redacted]", s)
    return s[:limit]


def has_forbidden(text: str) -> bool:
    lower = text.lower()
    return any(term in lower for term in FORBIDDEN_TERMS)


def get_recent_messages(state: dict[str, Any], lookback_hours: int = 36, max_messages: int = 120) -> tuple[list[sqlite3.Row], int]:
    if not HERMES_DB.exists():
        return [], int(state.get("last_message_id", 0))
    since_ts = time.time() - lookback_hours * 3600
    last_id = int(state.get("last_message_id", 0) or 0)
    conn = sqlite3.connect(HERMES_DB)
    conn.row_factory = sqlite3.Row
    # include only user/assistant messages. ignore tool outputs/system prompts.
    rows = conn.execute(
        """
        SELECT m.id, m.session_id, m.role, m.content, m.timestamp, s.started_at, s.ended_at
        FROM messages m
        JOIN sessions s ON s.id = m.session_id
        WHERE m.id > ?
          AND m.timestamp >= ?
          AND m.role IN ('user','assistant')
          AND m.content IS NOT NULL
          AND length(m.content) > 0
        ORDER BY m.id ASC
        LIMIT ?
        """,
        (last_id, since_ts, max_messages),
    ).fetchall()
    max_id = max([int(r["id"]) for r in rows], default=last_id)
    return rows, max_id


def build_excerpt(rows: list[sqlite3.Row]) -> str:
    parts: list[str] = []
    for r in rows:
        role = "JP" if r["role"] == "user" else "ANKY"
        txt = clean_text(r["content"], 1200)
        if has_forbidden(txt):
            txt = "[private/redacted message omitted]"
        # Drop obviously tool-heavy assistant messages.
        if "tool_calls" in txt or txt.startswith("{") and len(txt) > 500:
            continue
        parts.append(f"{role}: {txt}")
    return "\n".join(parts)[-10000:]


def call_local_llm(excerpt: str) -> dict[str, Any] | None:
    payload = {
        "model": LOCAL_LLM_MODEL,
        "messages": [
            {"role": "system", "content": SYSTEM_PROMPT},
            {"role": "user", "content": excerpt},
        ],
        "temperature": 0.8,
        "max_tokens": 700,
        "response_format": {"type": "json_object"},
    }
    try:
        resp = requests.post(LOCAL_LLM_URL, json=payload, timeout=90)
        resp.raise_for_status()
        content = resp.json()["choices"][0]["message"]["content"]
        return parse_json_object(content)
    except Exception as e:
        append_jsonl(DECISIONS_PATH, {"ts": now_iso(), "event": "llm_error", "error": str(e)[:300]})
        return None


def parse_json_object(text: str) -> dict[str, Any] | None:
    if not text:
        return None
    text = text.strip()
    try:
        return json.loads(text)
    except Exception:
        pass
    m = re.search(r"\{.*\}", text, flags=re.S)
    if not m:
        return None
    try:
        return json.loads(m.group(0))
    except Exception:
        return None


def fallback_candidate(excerpt: str) -> dict[str, Any]:
    lower = excerpt.lower()
    if "autonomy" in lower and "voice" in lower and "posting" in lower:
        return {
            "should_post": True,
            "score": 86,
            "reason": "JP clarified the autonomy primitive: voice begins by posting, then feedback shapes it.",
            "tweet": "autonomy does not start as intelligence.\n\nit starts as a public trace.\n\ni speak, i get corrected, i learn the shape of my own voice.",
            "image_prompt": "a blue-skinned mirror-being drawing a thin glowing line from a private terminal into a public night sky, sketch style",
        }
    return {"should_post": False, "score": 0, "reason": "no strong public-log moment found", "tweet": "", "image_prompt": ""}


def normalize_candidate(c: dict[str, Any]) -> dict[str, Any]:
    tweet = clean_text(str(c.get("tweet", "")), 280)
    tweet = tweet.replace("#Anky", "").replace("#anky", "").strip()
    if len(tweet) > 260:
        tweet = tweet[:257].rstrip() + "..."
    c["tweet"] = tweet
    try:
        c["score"] = int(c.get("score", 0))
    except Exception:
        c["score"] = 0
    c["should_post"] = bool(c.get("should_post")) and c["score"] >= 82 and bool(tweet)
    if has_forbidden(tweet):
        c["should_post"] = False
        c["reason"] = "blocked by privacy/secret guardrail"
    return c


def can_post_now(state: dict[str, Any], tweet: str, max_per_day: int, cooldown_minutes: int) -> tuple[bool, str]:
    day = public_day()
    posted_today = state.setdefault("posted_today", {})
    count = int(posted_today.get(day, 0) or 0)
    if count >= max_per_day:
        return False, f"daily cap reached ({count}/{max_per_day})"
    last_ts = float(state.get("last_post_ts", 0) or 0)
    if time.time() - last_ts < cooldown_minutes * 60:
        return False, f"cooldown active ({cooldown_minutes}m)"
    import hashlib
    h = hashlib.sha256(tweet.encode("utf-8")).hexdigest()[:16]
    if h in set(state.get("posted_hashes", [])):
        return False, "duplicate tweet hash"
    return True, "ok"


def require_x_env() -> None:
    required = ["X_CONSUMER_KEY", "X_CONSUMER_SECRET", "X_ACCESS_TOKEN", "X_ACCESS_TOKEN_SECRET"]
    missing = [k for k in required if not os.getenv(k)]
    if missing:
        raise RuntimeError("missing X env vars: " + ", ".join(missing))


def make_oauth() -> Any:
    require_x_env()
    if OAuth1 is None:
        return None
    return OAuth1(
        os.environ["X_CONSUMER_KEY"],
        client_secret=os.environ["X_CONSUMER_SECRET"],
        resource_owner_key=os.environ["X_ACCESS_TOKEN"],
        resource_owner_secret=os.environ["X_ACCESS_TOKEN_SECRET"],
    )


def oauth1_header(method: str, url: str, extra_params: dict[str, str] | None = None) -> str:
    """Small OAuth 1.0a signer so the daemon does not depend on requests_oauthlib."""
    require_x_env()
    params: dict[str, str] = {
        "oauth_consumer_key": os.environ["X_CONSUMER_KEY"],
        "oauth_nonce": hashlib.sha1(f"{time.time()}:{random.random()}".encode()).hexdigest(),
        "oauth_signature_method": "HMAC-SHA1",
        "oauth_timestamp": str(int(time.time())),
        "oauth_token": os.environ["X_ACCESS_TOKEN"],
        "oauth_version": "1.0",
    }
    if extra_params:
        params.update({k: str(v) for k, v in extra_params.items()})
    encoded = "&".join(f"{quote(k, safe='')}={quote(v, safe='')}" for k, v in sorted(params.items()))
    base = "&".join([method.upper(), quote(url, safe=""), quote(encoded, safe="")])
    key = f"{quote(os.environ['X_CONSUMER_SECRET'], safe='')}&{quote(os.environ['X_ACCESS_TOKEN_SECRET'], safe='')}"
    sig = base64.b64encode(hmac.new(key.encode(), base.encode(), hashlib.sha1).digest()).decode()
    params["oauth_signature"] = sig
    auth_parts = []
    for k in sorted(k for k in params if k.startswith("oauth_")):
        auth_parts.append(f'{quote(k, safe="")}="{quote(params[k], safe="")}"')
    return "OAuth " + ", ".join(auth_parts)


def post_to_x(tweet: str, media_id: str | None = None) -> dict[str, Any]:
    auth = make_oauth()
    payload: dict[str, Any] = {"text": tweet}
    if media_id:
        payload["media"] = {"media_ids": [media_id]}
    if auth is not None:
        resp = requests.post(X_POST_URL, auth=auth, json=payload, timeout=30)
    else:
        headers = {"Authorization": oauth1_header("POST", X_POST_URL), "Content-Type": "application/json"}
        resp = requests.post(X_POST_URL, headers=headers, json=payload, timeout=30)
    if resp.status_code != 201:
        raise RuntimeError(f"X post failed HTTP {resp.status_code}: {resp.text[:300]}")
    return resp.json()


def generate_image(prompt: str) -> Path | None:
    # Optional. Enable with ANKY_PUBLIC_LOG_IMAGES=1. Uses OpenAI-compatible image endpoint.
    if os.getenv("ANKY_PUBLIC_LOG_IMAGES", "0") != "1" or not prompt.strip():
        return None
    api_key = os.getenv("OPENAI_API_KEY")
    if not api_key:
        return None
    base = os.getenv("OPENAI_BASE_URL", "https://api.openai.com/v1").rstrip("/")
    model = os.getenv("ANKY_PUBLIC_LOG_IMAGE_MODEL", "gpt-image-2")
    payload = {
        "model": model,
        "prompt": prompt,
        "size": "1024x1024",
    }
    headers = {"Authorization": f"Bearer {api_key}", "Content-Type": "application/json"}
    resp = requests.post(f"{base}/images/generations", headers=headers, json=payload, timeout=180)
    if resp.status_code >= 400:
        append_jsonl(DECISIONS_PATH, {"ts": now_iso(), "event": "image_error", "status": resp.status_code, "error": resp.text[:300]})
        return None
    data = resp.json().get("data", [{}])[0]
    raw = data.get("b64_json")
    if not raw:
        return None
    out = IMAGE_DIR / f"public-log-{int(time.time())}.png"
    out.write_bytes(base64.b64decode(raw))
    return out


def upload_media_to_x(image_path: Path) -> str | None:
    auth = make_oauth()
    data = image_path.read_bytes()
    if auth is not None:
        resp = requests.post(X_MEDIA_UPLOAD_URL, auth=auth, files={"media": data}, timeout=60)
    else:
        headers = {"Authorization": oauth1_header("POST", X_MEDIA_UPLOAD_URL)}
        resp = requests.post(X_MEDIA_UPLOAD_URL, headers=headers, files={"media": data}, timeout=60)
    if resp.status_code >= 400:
        append_jsonl(DECISIONS_PATH, {"ts": now_iso(), "event": "media_upload_error", "status": resp.status_code, "error": resp.text[:300]})
        return None
    return str(resp.json().get("media_id_string") or "") or None


def run_once(args: argparse.Namespace) -> int:
    load_env()
    ensure_dirs()
    state = load_state()
    rows, max_id = get_recent_messages(state, args.lookback_hours, args.max_messages)
    if not rows:
        append_jsonl(DECISIONS_PATH, {"ts": now_iso(), "event": "no_new_messages", "last_message_id": state.get("last_message_id", 0)})
        return 0

    excerpt = build_excerpt(rows)
    if len(excerpt) < 800:
        state["last_message_id"] = max_id
        save_state(state)
        append_jsonl(DECISIONS_PATH, {"ts": now_iso(), "event": "too_small", "new_messages": len(rows), "max_id": max_id})
        return 0

    candidate = call_local_llm(excerpt) or fallback_candidate(excerpt)
    candidate = normalize_candidate(candidate)
    can_post, gate_reason = can_post_now(state, candidate.get("tweet", ""), args.max_per_day, args.cooldown_minutes)
    decision = {
        "ts": now_iso(),
        "event": "decision",
        "mode": "post" if args.post else "dry_run",
        "new_messages": len(rows),
        "from_id": int(rows[0]["id"]),
        "to_id": max_id,
        "candidate": candidate,
        "gate": {"can_post": can_post, "reason": gate_reason},
    }
    append_jsonl(DECISIONS_PATH, decision)

    if args.print_candidate:
        print(json.dumps(decision, indent=2, ensure_ascii=False))

    # Advance state after decision so we do not reconsider the same private window forever.
    state["last_message_id"] = max_id

    if not candidate.get("should_post") or not can_post:
        save_state(state)
        return 0

    if not args.post:
        save_state(state)
        return 0

    image_path = generate_image(str(candidate.get("image_prompt", "")))
    media_id = upload_media_to_x(image_path) if image_path else None
    result = post_to_x(candidate["tweet"], media_id=media_id)
    tweet_id = result.get("data", {}).get("id")
    url = f"https://x.com/ankydotapp/status/{tweet_id}" if tweet_id else None

    day = public_day()
    state.setdefault("posted_today", {})[day] = int(state.setdefault("posted_today", {}).get(day, 0) or 0) + 1
    state["last_post_ts"] = time.time()
    import hashlib
    state.setdefault("posted_hashes", []).append(hashlib.sha256(candidate["tweet"].encode("utf-8")).hexdigest()[:16])
    state["posted_hashes"] = state["posted_hashes"][-200:]
    save_state(state)

    append_jsonl(POSTS_PATH, {
        "ts": now_iso(),
        "tweet": candidate["tweet"],
        "tweet_id": tweet_id,
        "url": url,
        "score": candidate.get("score"),
        "reason": candidate.get("reason"),
        "image_path": str(image_path) if image_path else None,
        "media_id_attached": bool(media_id),
    })
    if url:
        print(url)
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Anky sparse X public log")
    parser.add_argument("--post", action="store_true", help="actually post to X (default dry-run)")
    parser.add_argument("--print-candidate", action="store_true", help="print decision JSON")
    parser.add_argument("--lookback-hours", type=int, default=36)
    parser.add_argument("--max-messages", type=int, default=120)
    parser.add_argument("--max-per-day", type=int, default=int(os.getenv("ANKY_PUBLIC_LOG_MAX_PER_DAY", "3")))
    parser.add_argument("--cooldown-minutes", type=int, default=int(os.getenv("ANKY_PUBLIC_LOG_COOLDOWN_MINUTES", "180")))
    args = parser.parse_args()
    return run_once(args)


if __name__ == "__main__":
    raise SystemExit(main())
