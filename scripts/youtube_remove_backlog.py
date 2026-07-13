#!/usr/bin/env python3
from pathlib import Path
import json, sys
from google.oauth2.credentials import Credentials
from google.auth.transport.requests import Request
from googleapiclient.discovery import build
from googleapiclient.errors import HttpError

TOKEN_FILE = Path.home() / 'anky' / 'secrets' / 'youtube-token.json'
SCOPES = ['https://www.googleapis.com/auth/youtube.upload']
RESULTS = Path('/home/kithkui/Desktop/Anky Livestreams/day_1_clips/generated/colored_chunked_subtitles/youtube_upload_results.json')
OUT = RESULTS.with_name('youtube_removed_backlog_results.json')

creds = Credentials.from_authorized_user_file(str(TOKEN_FILE), SCOPES)
if creds.expired and creds.refresh_token:
    creds.refresh(Request())
    TOKEN_FILE.write_text(creds.to_json())
youtube = build('youtube', 'v3', credentials=creds)
items = json.loads(RESULTS.read_text())
# keep first two scheduled videos. remove everything after that.
remove = items[2:]
logs = []
for item in remove:
    vid = item['video_id']
    try:
        youtube.videos().delete(id=vid).execute()
        status = 'deleted'
    except HttpError as e:
        status = f'error {e.resp.status}: {e.reason}'
    logs.append({**item, 'remove_status': status})
    print(vid, status)
OUT.write_text(json.dumps(logs, indent=2))
# write kept results for canonical current shipping state
KEPT = RESULTS.with_name('youtube_current_ship_state.json')
KEPT.write_text(json.dumps(items[:2], indent=2))
print('wrote', OUT)
print('wrote', KEPT)
