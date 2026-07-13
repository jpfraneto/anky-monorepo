#!/usr/bin/env python3
"""Schedule Anky clips on YouTube using existing OAuth token.

Never prints token/client secrets.
Input: JSON array with file/title/description/publish_at_local/tags.
Output: JSON array with uploaded video IDs/URLs/status.
"""
from __future__ import annotations

import argparse
import json
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

from google.oauth2.credentials import Credentials
from google.auth.transport.requests import Request
from googleapiclient.discovery import build
from googleapiclient.errors import HttpError
from googleapiclient.http import MediaFileUpload

TOKEN_FILE = Path.home() / "anky" / "secrets" / "youtube-token.json"
CLIENT_FILE = Path.home() / "anky" / "secrets" / "youtube-oauth-client.json"
SCOPES = ["https://www.googleapis.com/auth/youtube.upload"]


def load_credentials() -> Credentials:
    if not TOKEN_FILE.exists():
        raise FileNotFoundError(f"missing token file: {TOKEN_FILE}")
    creds = Credentials.from_authorized_user_file(str(TOKEN_FILE), SCOPES)
    if creds.expired and creds.refresh_token:
        creds.refresh(Request())
        TOKEN_FILE.write_text(creds.to_json())
    if not creds.valid:
        raise RuntimeError("YouTube credentials are not valid. Re-run OAuth.")
    return creds


def parse_publish_at(value: str) -> str:
    dt = datetime.fromisoformat(value)
    if dt.tzinfo is None:
        raise ValueError(f"publish_at_local needs timezone offset: {value}")
    return dt.astimezone(timezone.utc).isoformat().replace("+00:00", "Z")


def upload_one(youtube, item: dict, dry_run: bool = False) -> dict:
    path = Path(item["file"])
    if not path.exists():
        raise FileNotFoundError(str(path))

    publish_at = parse_publish_at(item["publish_at_local"])
    title = item["title"][:100]
    description = item.get("description", "")[:5000]
    tags = item.get("tags", [])[:30]

    body = {
        "snippet": {
            "title": title,
            "description": description,
            "tags": tags,
            "categoryId": "22",  # People & Blogs
            "defaultLanguage": "en",
            "defaultAudioLanguage": "en",
        },
        "status": {
            "privacyStatus": "private",
            "publishAt": publish_at,
            "selfDeclaredMadeForKids": False,
        },
    }

    result = {
        "file": str(path),
        "title": title,
        "publishAt": publish_at,
        "publish_at_local": item["publish_at_local"],
        "status": "dry_run" if dry_run else "pending",
    }
    if dry_run:
        return result

    media = MediaFileUpload(str(path), chunksize=8 * 1024 * 1024, resumable=True, mimetype="video/mp4")
    request = youtube.videos().insert(part="snippet,status", body=body, media_body=media)

    response = None
    retries = 0
    while response is None:
        try:
            status, response = request.next_chunk()
            if status:
                print(f"  upload progress: {int(status.progress() * 100)}%", flush=True)
        except HttpError as e:
            if e.resp.status in (500, 502, 503, 504) and retries < 5:
                retries += 1
                wait = 2 ** retries
                print(f"  transient YouTube error {e.resp.status}; retrying in {wait}s", flush=True)
                time.sleep(wait)
                continue
            raise

    video_id = response["id"]
    result.update({
        "status": "scheduled",
        "video_id": video_id,
        "url": f"https://www.youtube.com/watch?v={video_id}",
        "shorts_url": f"https://www.youtube.com/shorts/{video_id}",
    })
    return result


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("schedule_json", help="path to youtube_schedule.json")
    parser.add_argument("--out", default=None, help="output JSON path")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()

    schedule_path = Path(args.schedule_json)
    items = json.loads(schedule_path.read_text())
    out_path = Path(args.out) if args.out else schedule_path.with_name("youtube_upload_results.json")

    creds = load_credentials()
    youtube = build("youtube", "v3", credentials=creds)

    results = []
    for idx, item in enumerate(items, 1):
        print(f"[{idx}/{len(items)}] {item['title']}", flush=True)
        res = upload_one(youtube, item, dry_run=args.dry_run)
        results.append(res)
        out_path.write_text(json.dumps(results, indent=2))
        if not args.dry_run:
            print(f"  scheduled: {res['shorts_url']} at {res['publishAt']}", flush=True)

    print(f"wrote results: {out_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
