"""Offline unit + local loopback HTTP fixture tests for the Threads JSON-RPC plugin."""
from __future__ import annotations

import json
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import main as th  # noqa: E402

JPG_STUB = b"\xff\xd8\xff\xe0" + b"\x00" * 16
MP4_STUB = b"\x00\x00\x00\x18ftypmp42" + b"\x00" * 32


class MockThreads(BaseHTTPRequestHandler):
    def log_message(self, format, *args):  # noqa: A002
        pass

    def do_GET(self):
        base = f"http://127.0.0.1:{self.server.server_port}"
        if self.path == "/@alice/post/C123gal":
            payload = {
                "post": {
                    "code": "C123gal",
                    "user": {"username": "alice"},
                    "caption": {"text": "Sunset carousel"},
                    "carousel_media": [
                        {"image_versions2": {"candidates": [{"url": f"{base}/img/1.jpg", "width": 1080, "height": 1080}]}},
                        {"video_versions": [{"url": f"{base}/vid/1.mp4", "width": 1080, "height": 1920}]},
                    ],
                }
            }
            html = f'<html><script type="application/json" data-sjs>{json.dumps(payload)}</script></html>'
            self.send_response(200)
            self.end_headers()
            self.wfile.write(html.encode("utf-8"))
            return
        if self.path == "/@alice":
            payload = {
                "items": [
                    {
                        "post": {
                            "code": "C123gal",
                            "user": {"username": "alice"},
                            "caption": {"text": "Post 1"},
                            "image_versions2": {"candidates": [{"url": f"{base}/img/1.jpg"}]},
                        }
                    }
                ]
            }
            html = f'<html><script type="application/json" data-sjs>{json.dumps(payload)}</script></html>'
            self.send_response(200)
            self.end_headers()
            self.wfile.write(html.encode("utf-8"))
            return
        if self.path == "/api/v1/users/12345/info/":
            resp = {"user": {"username": "alice", "full_name": "Alice T", "profile_pic_url": f"{base}/img/1.jpg"}}
            self.send_response(200)
            self.end_headers()
            self.wfile.write(json.dumps(resp).encode("utf-8"))
            return
        if self.path == "/img/1.jpg":
            self.send_response(200)
            self.end_headers()
            self.wfile.write(JPG_STUB)
            return
        if self.path == "/vid/1.mp4":
            self.send_response(200)
            self.end_headers()
            self.wfile.write(MP4_STUB)
            return
        self.send_response(404)
        self.end_headers()


def run_tests() -> None:
    assert th.is_trusted_cookie_host("https://www.threads.com/@alice")
    assert not th.is_trusted_cookie_host("https://evil-threads.com/steal")

    server = ThreadingHTTPServer(("127.0.0.1", 0), MockThreads)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{server.server_port}"
    try:
        client = th.ThreadsClient(cookies={"ds_user_id": "12345", "sessionid": "s"}, ig_api_base=base, allow_loopback_cookies=True)
        info = th.handle_request({"method": "inspect", "params": {"url": f"{base}/@alice/post/C123gal"}}, client)
        assert info["title"] == "Sunset carousel" and info["items"] == ["01.jpg", "02.mp4"]

        with tempfile.TemporaryDirectory() as tmp:
            dl = th.handle_request({"method": "download", "params": {"url": f"{base}/@alice/post/C123gal", "directory": tmp}}, client)
            assert len(dl["files"]) == 2
            assert Path(dl["files"][0]).read_bytes() == JPG_STUB
            assert Path(dl["files"][1]).read_bytes() == MP4_STUB

        verified = th.handle_request({"method": "verify_account", "params": {}}, client)
        assert verified["handle"] == "alice" and verified["label"] == "Alice T"

        listing = th.handle_request({"method": "list_collection", "params": {"url": f"{base}/@alice", "limit": 10}}, client)
        assert len(listing["items"]) == 1 and listing["items"][0]["id"] == "C123gal"
    finally:
        server.shutdown()
    print("Threads plugin tests passed")


if __name__ == "__main__":
    run_tests()
