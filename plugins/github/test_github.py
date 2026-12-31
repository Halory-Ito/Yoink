"""Offline unit + local loopback HTTP fixture tests for the GitHub JSON-RPC plugin."""
from __future__ import annotations

import hashlib
import json
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import main as gh  # noqa: E402

BIN_STUB = b"yoink-release-binary-payload"
BIN_SHA = hashlib.sha256(BIN_STUB).hexdigest()


class MockGitHub(BaseHTTPRequestHandler):
    def log_message(self, format, *args):  # noqa: A002
        pass

    def do_GET(self):
        base = f"http://127.0.0.1:{self.server.server_port}"
        if self.path == "/repos/acme/app/releases/latest":
            self._json(
                {
                    "tag_name": "v1.2.0",
                    "name": "App v1.2.0",
                    "html_url": "https://github.com/acme/app/releases/tag/v1.2.0",
                    "assets": [
                        {
                            "name": "app-win.zip",
                            "browser_download_url": f"{base}/dl/app-win.zip",
                            "digest": f"sha256:{BIN_SHA}",
                        }
                    ],
                }
            )
            return
        if self.path == "/gists/abc999":
            self._json(
                {
                    "description": "Helper scripts",
                    "owner": {"login": "octocat"},
                    "files": {"run.sh": {"raw_url": f"{base}/dl/app-win.zip"}},
                }
            )
            return
        if self.path == "/user":
            assert self.headers.get("Authorization") == "Bearer ghp_demo"
            self._json({"login": "octocat", "name": "The Octocat", "avatar_url": f"{base}/dl/app-win.zip"})
            return
        if self.path.startswith("/users/octocat/starred"):
            self._json([{"id": 1, "full_name": "acme/app", "html_url": "https://github.com/acme/app", "owner": {"login": "acme"}}])
            return
        if self.path == "/dl/app-win.zip":
            self.send_response(200)
            self.end_headers()
            self.wfile.write(BIN_STUB)
            return
        self.send_response(404)
        self.end_headers()

    def _json(self, obj):
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(json.dumps(obj).encode("utf-8"))


def run_tests() -> None:
    server = ThreadingHTTPServer(("127.0.0.1", 0), MockGitHub)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{server.server_port}"
    try:
        client = gh.GitHubClient(token="ghp_demo", api_base=base, raw_base=base)

        info = gh.handle_request({"method": "inspect", "params": {"url": "https://github.com/acme/app/releases"}}, client)
        assert info["title"] == "App v1.2.0" and info["items"] == ["app-win.zip"]

        with tempfile.TemporaryDirectory() as tmp:
            dl = gh.handle_request({"method": "download", "params": {"url": "https://github.com/acme/app/releases", "directory": tmp}}, client)
            assert len(dl["files"]) == 1 and Path(dl["files"][0]).read_bytes() == BIN_STUB

            gist_dl = gh.handle_request({"method": "download", "params": {"url": "https://gist.github.com/octocat/abc999", "directory": tmp}}, client)
            assert len(gist_dl["files"]) == 1 and Path(gist_dl["files"][0]).name == "run.sh"

        verified = gh.handle_request({"method": "verify_account", "params": {}}, client)
        assert verified["handle"] == "octocat" and verified["label"] == "The Octocat"

        stars = gh.handle_request({"method": "list_collection", "params": {"url": "https://github.com/octocat?tab=stars", "limit": 10}}, client)
        assert len(stars["items"]) == 1 and stars["items"][0]["title"] == "acme/app"
    finally:
        server.shutdown()
    print("GitHub plugin tests passed")


if __name__ == "__main__":
    run_tests()
