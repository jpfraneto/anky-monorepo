#!/usr/bin/env python3
"""One-time broader YouTube OAuth for managing scheduled uploads.

Adds youtube scope so Anky can delete/reschedule videos it uploaded.
Never prints secret values.
"""
from pathlib import Path
import os, stat, sys
from google_auth_oauthlib.flow import InstalledAppFlow

CLIENT_FILE = Path.home() / 'anky' / 'secrets' / 'youtube-oauth-client.json'
TOKEN_FILE = Path.home() / 'anky' / 'secrets' / 'youtube-token.json'
SCOPES = [
    'https://www.googleapis.com/auth/youtube.upload',
    'https://www.googleapis.com/auth/youtube',
]

def main():
    if not CLIENT_FILE.exists():
        print(f'missing OAuth client file: {CLIENT_FILE}', file=sys.stderr)
        return 1
    flow = InstalledAppFlow.from_client_secrets_file(str(CLIENT_FILE), SCOPES)
    print('starting YouTube OAuth flow with management scope')
    print('scopes: youtube.upload + youtube')
    print('needed now: remove/reschedule future scheduled videos')
    print('token destination:', TOKEN_FILE)
    creds = flow.run_local_server(
        host='127.0.0.1',
        port=0,
        authorization_prompt_message='Open this URL to authorize YouTube upload management:\n{url}\n',
        success_message='Authorization complete. You can close this tab and return to Anky.',
        open_browser=False,
    )
    TOKEN_FILE.write_text(creds.to_json())
    os.chmod(TOKEN_FILE, stat.S_IRUSR | stat.S_IWUSR)
    print('saved broader YouTube OAuth token')
    print('path:', TOKEN_FILE)
    return 0

if __name__ == '__main__':
    raise SystemExit(main())
