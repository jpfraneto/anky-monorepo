#!/usr/bin/env python3
"""
Extract viewer-centered clip candidates from Anky livestream transcripts.

Usage:
  python3 livestream/scripts/extract_clip_candidates.py latest
  python3 livestream/scripts/extract_clip_candidates.py path/to/transcript.jsonl

This does not render video. It creates the editorial cut list: moments worth cutting/stitching.
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path
from dataclasses import dataclass

ROOT = Path.home() / "anky" / "livestream"
TRANSCRIPTS = ROOT / "transcripts"
OUT = ROOT / "clip-candidates"

CHARGE_WORDS = {
    "actually", "draining", "lame", "hard", "stuck", "afraid", "new", "cool",
    "build", "company", "content", "tiktok", "clip", "livestream", "agent", "mirror",
    "not", "instead", "what if", "the point", "this is", "no one", "future"
}

VIEWER_TENSIONS = [
    "attention", "performance", "creating", "content", "ai", "agent", "company",
    "build", "stuck", "draining", "honest", "mirror", "livestream", "tiktok",
]

@dataclass
class Turn:
    ts: str
    who: str
    text: str


def load(path: Path) -> list[Turn]:
    turns: list[Turn] = []
    for line in path.read_text(errors="ignore").splitlines():
        if not line.strip():
            continue
        obj = json.loads(line)
        typ = obj.get("type")
        if typ not in {"user", "anky"}:
            continue
        turns.append(Turn(obj.get("ts", ""), "JP" if typ == "user" else "Anky", obj.get("content", "").strip()))
    return turns


def score(text: str) -> int:
    low = text.lower()
    s = 0
    for w in CHARGE_WORDS:
        if w in low:
            s += 2
    for w in VIEWER_TENSIONS:
        if w in low:
            s += 1
    if "?" in text:
        s += 2
    if re.search(r"\b(not|instead|but|what if|actually)\b", low):
        s += 3
    if len(text.split()) >= 18:
        s += 2
    if len(text.split()) > 90:
        s -= 2
    return s


def windows(turns: list[Turn]) -> list[tuple[int, int, int, str]]:
    out = []
    for i in range(len(turns)):
        for n in (2, 3, 4, 5, 6):
            chunk = turns[i:i+n]
            if len(chunk) < 2:
                continue
            words = sum(len(t.text.split()) for t in chunk)
            if words < 35 or words > 190:
                continue
            text = "\n".join(f"{t.who}: {t.text}" for t in chunk)
            out.append((score(text), i, i + len(chunk), text))
    out.sort(reverse=True, key=lambda x: x[0])
    return out


def title_for(text: str) -> str:
    low = text.lower()
    if "draining" in low and "content" in low:
        return "when self-inquiry becomes content, it dies"
    if "company" in low and "agent" in low:
        return "what building a company with an ai agent feels like"
    if "tiktok" in low or "content" in low:
        return "the livestream is not the content. it is the forge"
    if "mirror" in low:
        return "the mirror has to build something"
    if "what if" in low:
        return re.sub(r"[^a-z0-9 ]", "", low.split("what if", 1)[1]).strip()[:70] or "what if the agent helped build"
    return "this is about the viewer, not the founder"


def main() -> int:
    arg = sys.argv[1] if len(sys.argv) > 1 else "latest"
    if arg == "latest":
        files = sorted(TRANSCRIPTS.glob("*.jsonl"), key=lambda p: p.stat().st_mtime, reverse=True)
        if not files:
            print("no transcripts found", file=sys.stderr)
            return 1
        path = files[0]
    else:
        path = Path(arg).expanduser()
    turns = load(path)
    ranked = windows(turns)[:12]
    OUT.mkdir(parents=True, exist_ok=True)
    out_path = OUT / f"{path.stem}.md"
    lines = [f"# clip candidates — {path.name}", "", "ship only if the viewer feels: this is about me.", ""]
    for rank, (s, start, end, text) in enumerate(ranked, 1):
        t0 = turns[start].ts
        t1 = turns[end-1].ts
        lines += [
            f"## {rank}. {title_for(text)}",
            f"score: {s}",
            f"range: {t0} → {t1}",
            "",
            "editorial reason:",
            "- names a human tension before it explains Anky",
            "- cut dead air; stitch only if the thought lands clearer",
            "",
            "transcript:",
            "```",
            text.replace("Anki", "Anky"),
            "```",
            "",
        ]
    out_path.write_text("\n".join(lines))
    print(out_path)
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
