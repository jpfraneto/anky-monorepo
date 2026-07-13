#!/usr/bin/env python3
"""One-time YouTube OAuth bootstrap for Anky clip uploads.

Reads OAuth client config from ~/anky/secrets/youtube-oauth-client.json
and writes refreshable credentials to ~/anky/secrets/youtube-token.json.
Never prints secret values.
"""
from pathlib import Path
import os
import stat
import sys

from google_auth_oauthlib.flow import InstalledAppFlow

CLIENT_FILE = Path.home() / "anky" / "secrets" / "youtube-oauth-client.json"
TOKEN_FILE = Path.home() / "anky" / "secrets" / "youtube-token.json"
SCOPES = ["https://www.googleapis.com/auth/youtube.upload"]


def main() -> int:
    if not CLIENT_FILE.exists():
        print(f"missing OAuth client file: {CLIENT_FILE}", file=sys.stderr)
        return 1

    TOKEN_FILE.parent.mkdir(parents=True, exist_ok=True)

    flow = InstalledAppFlow.from_client_secrets_file(str(CLIENT_FILE), SCOPES)
    print("starting YouTube OAuth flow")
    print("scope: youtube.upload")
    print("when the browser opens, choose the YouTube channel/account you want Anky to upload to")
    print("token destination:", TOKEN_FILE)
    print("")

    creds = flow.run_local_server(
        host="127.0.0.1",
        port=0,
        authorization_prompt_message="Open this URL to authorize YouTube uploads:\n{url}\n",
        success_message="Authorization complete. You can close this tab and return to Anky.",
        open_browser=False,
    )

    TOKEN_FILE.write_text(creds.to_json())
    os.chmod(TOKEN_FILE, stat.S_IRUSR | stat.S_IWUSR)
    print("saved YouTube OAuth token")
    print("path:", TOKEN_FILE)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
