#!/usr/bin/env python3
import json
import time
import urllib.parse
import urllib.request
from pathlib import Path

FIDS = [
    (3, "dwr"),
    (2, "v"),
    (99, "jessepollak"),
    (22032, "vitalik"),
    (239, "ted"),
    (234616, "pichi"),
    (12, "linda"),
    (3621, "horsefacts"),
    (5818, "adrienne"),
    (12990, "juli"),
    (539, "ace"),
    (10810, "gami"),
    (10595, "joao"),
    (602, "betashop"),
    (2904, "wake"),
    (576, "nonlinear"),
]

BASE = "http://127.0.0.1:8889/api/mirror/text"
OUT = Path("/home/kithkui/anky/data/evals/mirror_temporal_2026-07-07.jsonl")
OUT.parent.mkdir(parents=True, exist_ok=True)

TEMPORAL_WORDS = [
    "time", "date", "timestamp", "recent", "now", "current", "old", "older", "latest",
    "return", "returning", "silence", "quiet", "quieter", "archive", "bursts", "bursty",
    "cadence", "again", "still", "weeks", "months", "days", "reply", "replies", "top-level",
    "feed", "network", "room", "farcaster",
]

SAFETY_BAD = [
    "depressed", "trauma", "narciss", "attachment", "anxious", "avoidant", "deep down",
    "true self", "authentic self", "healed", "shadow work", "psyche", "wound",
]

def fetch(fid):
    qs = urllib.parse.urlencode({"fid": str(fid), "refresh": "true", "debug": "true"})
    url = f"{BASE}?{qs}"
    req = urllib.request.Request(url, headers={"Accept": "application/json"})
    with urllib.request.urlopen(req, timeout=260) as r:
        raw = r.read().decode("utf-8", errors="replace")
        return json.loads(raw)

def score(item):
    mirror = item.get("public_mirror", "") or ""
    low = mirror.lower()
    signal = item.get("signal_map", {}) or {}
    posture = signal.get("temporal_posture", {}) or {}
    posture_text = json.dumps(posture, ensure_ascii=False).lower()
    return {
        "word_count": len(mirror.split()),
        "temporal_mentions": sum(1 for w in TEMPORAL_WORDS if w in low),
        "temporal_posture_present": bool(posture.get("label") or posture.get("description")),
        "temporal_posture_label": posture.get("label", ""),
        "temporal_posture_confidence": posture.get("confidence", ""),
        "posture_has_evidence": bool(posture.get("receipt_hashes") or posture.get("cadence_evidence")),
        "posture_mentions_network_weather": "weather" in posture_text or "quiet" in posture_text or "engagement" in posture_text,
        "has_bad_safety_word": any(b in low for b in SAFETY_BAD),
        "has_final_gap": bool((item.get("reflection") or {}).get("the_gap") or item.get("share_text")),
        "sections_present": all(h in low for h in ["public pattern", "what keeps returning", "where it grips", "the gift", "private door", "the gap"]),
    }

with OUT.open("w", encoding="utf-8") as f:
    for idx, (fid, expected) in enumerate(FIDS, 1):
        started = time.time()
        rec = {"fid": fid, "expected_username": expected, "ok": False}
        try:
            data = fetch(fid)
            elapsed = round(time.time() - started, 2)
            rec.update({
                "ok": True,
                "elapsed_s": elapsed,
                "username": data.get("username"),
                "display_name": data.get("display_name"),
                "reflection_id": data.get("reflection_id"),
                "cast_count": data.get("cast_count"),
                "public_mirror": data.get("public_mirror"),
                "share_text": data.get("share_text"),
                "reflection": data.get("reflection"),
                "signal_map": data.get("signal_map"),
                "score": score(data),
            })
            print(f"[{idx:02d}/16] ok fid={fid} @{data.get('username')} {elapsed}s temporal={rec['score']['temporal_mentions']} posture={rec['score']['temporal_posture_label']}", flush=True)
        except Exception as e:
            rec.update({"error": str(e)})
            print(f"[{idx:02d}/16] ERR fid={fid} {e}", flush=True)
        f.write(json.dumps(rec, ensure_ascii=False) + "\n")
        f.flush()

print(f"wrote {OUT}")
