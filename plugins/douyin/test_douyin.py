"""Offline unit + local loopback HTTP fixture tests for the Douyin JSON-RPC plugin."""
from __future__ import annotations

import json
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import main as dy  # noqa: E402

JPG_STUB = b"\xff\xd8\xff\xe0" + b"\x00" * 16
MP4_STUB = b"\x00\x00\x00\x18ftypmp42" + b"\x00" * 32
VID_ID = "7312345678901234567"
NOTE_ID = "7312345678901234568"


class MockDouyin(BaseHTTPRequestHandler):
    def log_message(self, format, *args):  # noqa: A002
        pass

    def do_GET(self):
        base = f"http://127.0.0.1:{self.server.server_port}"
        if self.path == "/short-dy":
            self.send_response(302)
            self.send_header("Location", f"{base}/share/video/{VID_ID}/")
            self.end_headers()
            return
        if self.path == f"/share/video/{VID_ID}/":
            router = {
                "loaderData": {
                    "video_(id)/page": {
                        "videoInfoRes": {
                            "item_list": [
                                {
                                    "aweme_id": VID_ID,
                                    "desc": "无水印抖音实拍 #日常",
                                    "author": {"nickname": "抖音创作者"},
                                    "statistics": {"digg_count": 5600, "play_count": 90000},
                                    "video": {
                                        "duration": 18500,
                                        "width": 1080,
                                        "height": 1920,
                                        "play_addr": {"url_list": [f"{base}/playwm/v1.mp4"]},
                                        "bit_rate": [
                                            {
                                                "gear_name": "normal_1080_0",
                                                "bit_rate": 3000000,
                                                "FPS": 60,
                                                "play_addr": {
                                                    "width": 1080,
                                                    "height": 1920,
                                                    "url_list": [f"{base}/playwm/v1.mp4"],
                                                },
                                            }
                                        ],
                                    },
                                }
                            ]
                        }
                    }
                }
            }
            html = f"<html><script>window._ROUTER_DATA = {json.dumps(router, ensure_ascii=False)}</script></html>"
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.end_headers()
            self.wfile.write(html.encode("utf-8"))
            return
        if self.path == f"/share/video/{NOTE_ID}/":
            router = {
                "loaderData": {
                    "note_(id)/page": {
                        "videoInfoRes": {
                            "item_list": [
                                {
                                    "aweme_id": NOTE_ID,
                                    "desc": "抖音图文集合",
                                    "author": {"nickname": "图文作者"},
                                    "images": [
                                        {"url_list": [f"{base}/img/1.jpg"]},
                                        {"url_list": [f"{base}/img/2.jpg"]},
                                    ],
                                }
                            ]
                        }
                    }
                }
            }
            html = f"<html><script>window._ROUTER_DATA = {json.dumps(router, ensure_ascii=False)}</script></html>"
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.end_headers()
            self.wfile.write(html.encode("utf-8"))
            return
        if self.path == "/play/v1.mp4":
            self.send_response(200)
            self.send_header("Content-Type", "video/mp4")
            self.end_headers()
            self.wfile.write(MP4_STUB)
            return
        if self.path in ("/img/1.jpg", "/img/2.jpg"):
            self.send_response(200)
            self.send_header("Content-Type", "image/jpeg")
            self.end_headers()
            self.wfile.write(JPG_STUB)
            return
        if self.path.startswith("/aweme/v1/web/user/profile/self/"):
            resp = {
                "user": {
                    "nickname": "抖音测试号",
                    "sec_uid": "MS4wLjABAAAA_demo_sec",
                    "avatar_larger": {"url_list": [f"{base}/img/1.jpg"]},
                }
            }
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.end_headers()
            self.wfile.write(json.dumps(resp, ensure_ascii=False).encode("utf-8"))
            return
        if self.path.startswith("/aweme/v1/web/aweme/favorite/"):
            resp = {
                "has_more": False,
                "max_cursor": 0,
                "aweme_list": [
                    {"aweme_id": VID_ID, "desc": "喜欢的视频", "duration": 18500, "author": {"nickname": "甲"}},
                    {"aweme_id": NOTE_ID, "desc": "喜欢的图文", "images": [{"url_list": [f"{base}/img/1.jpg"]}], "author": {"nickname": "乙"}},
                ],
            }
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.end_headers()
            self.wfile.write(json.dumps(resp, ensure_ascii=False).encode("utf-8"))
            return
        self.send_response(404)
        self.end_headers()


def run_tests() -> None:
    assert dy.is_trusted_cookie_host("https://www.douyin.com/aweme/v1/web/user/profile/self/")
    assert not dy.is_trusted_cookie_host("https://evil-douyin.com/steal")
    assert dy.strip_watermark_url("https://aweme.snssdk.com/playwm/abc") == "https://aweme.snssdk.com/play/abc"

    server = ThreadingHTTPServer(("127.0.0.1", 0), MockDouyin)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{server.server_port}"
    try:
        client = dy.DouyinClient(cookies={"sessionid": "demo"}, share_base=base, web_base=base, allow_loopback_cookies=True)

        # Short-link redirect -> watermark-free video inspect
        vid = dy.handle_request({"method": "inspect", "params": {"url": f"{base}/short-dy"}}, client)
        assert vid["title"] == "无水印抖音实拍 #日常" and vid["formats"][0]["height"] == 1920

        # Image note inspect
        note = dy.handle_request({"method": "inspect", "params": {"url": f"https://www.douyin.com/note/{NOTE_ID}"}}, client)
        assert note["items"] == ["01.jpg", "02.jpg"]

        with tempfile.TemporaryDirectory() as tmp:
            # Download hits `/play/v1.mp4` (proving `/playwm/` -> `/play/` rewrite!)
            dl_vid = dy.handle_request(
                {"method": "download", "params": {"url": f"https://www.douyin.com/video/{VID_ID}", "directory": tmp}},
                client,
            )
            assert len(dl_vid["files"]) == 1 and Path(dl_vid["files"][0]).read_bytes() == MP4_STUB

            dl_note = dy.handle_request(
                {"method": "download", "params": {"url": f"https://www.douyin.com/note/{NOTE_ID}", "directory": tmp}},
                client,
            )
            assert len(dl_note["files"]) == 2 and all(Path(p).read_bytes() == JPG_STUB for p in dl_note["files"])

        verified = dy.handle_request({"method": "verify_account", "params": {}}, client)
        assert verified["label"] == "抖音测试号" and verified["handle"] == "MS4wLjABAAAA_demo_sec"

        listing = dy.handle_request(
            {"method": "list_collection", "params": {"url": "https://www.douyin.com/user/self?showTab=like", "limit": 20}},
            client,
        )
        assert len(listing["items"]) == 2
        assert listing["items"][0]["media_type"] == "video"
        assert listing["items"][1]["media_type"] == "gallery"
    finally:
        server.shutdown()
    print("Douyin plugin tests passed")


if __name__ == "__main__":
    run_tests()
