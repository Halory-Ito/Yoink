"""Offline unit + local loopback HTTP fixture tests for the Weibo JSON-RPC plugin."""
from __future__ import annotations

import json
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import main as wb  # noqa: E402

JPG_STUB = b"\xff\xd8\xff\xe0" + b"\x00" * 16
MP4_STUB = b"\x00\x00\x00\x18ftypmp42" + b"\x00" * 32


class MockWeibo(BaseHTTPRequestHandler):
    def log_message(self, format, *args):  # noqa: A002
        pass

    def do_GET(self):
        base = f"http://127.0.0.1:{self.server.server_port}"
        if self.path == "/ajax/statuses/show?id=P123gallery":
            resp = {
                "idstr": "5001",
                "mblogid": "P123gallery",
                "text_raw": "九宫格原图测试 #摄影",
                "user": {"idstr": "7788", "screen_name": "摄影博主"},
                "pic_ids": ["pic1", "pic2"],
                "pic_infos": {
                    "pic1": {"largest": {"url": f"{base}/img/1.jpg"}, "video": f"{base}/media/live.mov"},
                    "pic2": {"largest": {"url": f"{base}/img/2.jpg"}},
                },
            }
            self._json(resp)
            return
        if self.path == "/ajax/statuses/show?id=P456video":
            resp = {
                "idstr": "5002",
                "mblogid": "P456video",
                "text_raw": "高清微博视频",
                "attitudes_count": 999,
                "user": {"idstr": "7788", "screen_name": "视频博主"},
                "page_info": {
                    "page_pic": f"{base}/img/1.jpg",
                    "media_info": {
                        "duration": 28,
                        "playback_list": [
                            {
                                "meta": {"label": "1080p", "quality_index": 1080},
                                "play_info": {"url": f"{base}/media/1080p.mp4", "width": 1920, "height": 1080, "bitrate": 2800000},
                            }
                        ],
                    },
                },
            }
            self._json(resp)
            return
        if self.path == "/api/config":
            self._json({"ok": 1, "data": {"login": True, "uid": "998877"}})
            return
        if self.path == "/ajax/profile/info?uid=998877":
            self._json({"ok": 1, "data": {"user": {"idstr": "998877", "screen_name": "微博测试号", "avatar_hd": f"{base}/img/1.jpg"}}})
            return
        if self.path == "/ajax/favorites/all_fav?page=1":
            self._json(
                {
                    "ok": 1,
                    "data": [
                        {"idstr": "5001", "mblogid": "P123gallery", "text_raw": "收藏图文", "user": {"idstr": "7788", "screen_name": "甲"}},
                        {
                            "idstr": "5002",
                            "mblogid": "P456video",
                            "text_raw": "收藏视频",
                            "user": {"idstr": "7788", "screen_name": "乙"},
                            "page_info": {"media_info": {"playback_list": [{"play_info": {"url": f"{base}/media/1080p.mp4"}}]}},
                        },
                    ],
                }
            )
            return
        if self.path.startswith("/ajax/favorites/all_fav?page="):
            self._json({"ok": 1, "data": []})
            return
        if self.path in ("/img/1.jpg", "/img/2.jpg"):
            self.send_response(200)
            self.send_header("Content-Type", "image/jpeg")
            self.end_headers()
            self.wfile.write(JPG_STUB)
            return
        if self.path in ("/media/live.mov", "/media/1080p.mp4"):
            self.send_response(200)
            self.send_header("Content-Type", "video/mp4")
            self.end_headers()
            self.wfile.write(MP4_STUB)
            return
        self.send_response(404)
        self.end_headers()

    def _json(self, obj):
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(json.dumps(obj, ensure_ascii=False).encode("utf-8"))


def run_tests() -> None:
    assert wb.is_trusted_cookie_host("https://weibo.com/ajax/statuses/show")
    assert not wb.is_trusted_cookie_host("https://evil-weibo.com/steal")

    server = ThreadingHTTPServer(("127.0.0.1", 0), MockWeibo)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{server.server_port}"
    try:
        client = wb.WeiboClient(cookies={"SUB": "demo_sub"}, weibo_base=base, mobile_base=base, allow_loopback_cookies=True)

        gal = wb.handle_request({"method": "inspect", "params": {"url": "https://weibo.com/7788/P123gallery"}}, client)
        assert gal["title"] == "九宫格原图测试 #摄影"
        assert gal["items"] == ["01.jpg", "01_live.mov", "02.jpg"]

        vid = wb.handle_request({"method": "inspect", "params": {"url": "https://weibo.com/7788/P456video"}}, client)
        assert vid["title"] == "高清微博视频" and vid["formats"][0]["height"] == 1080

        with tempfile.TemporaryDirectory() as tmp:
            dl_gal = wb.handle_request(
                {"method": "download", "params": {"url": "https://weibo.com/7788/P123gallery", "directory": tmp}},
                client,
            )
            assert len(dl_gal["files"]) == 3
            assert Path(dl_gal["files"][0]).read_bytes() == JPG_STUB
            assert Path(dl_gal["files"][1]).read_bytes() == MP4_STUB

            dl_vid = wb.handle_request(
                {"method": "download", "params": {"url": "https://weibo.com/7788/P456video", "directory": tmp, "quality": "best"}},
                client,
            )
            assert len(dl_vid["files"]) == 1 and Path(dl_vid["files"][0]).read_bytes() == MP4_STUB

        verified = wb.handle_request({"method": "verify_account", "params": {}}, client)
        assert verified["label"] == "微博测试号" and verified["handle"] == "998877"

        listing = wb.handle_request(
            {"method": "list_collection", "params": {"url": "https://weibo.com/ajax/favorites/all_fav", "limit": 20}},
            client,
        )
        assert len(listing["items"]) == 2
        assert listing["items"][0]["media_type"] == "gallery"
        assert listing["items"][1]["media_type"] == "video"
    finally:
        server.shutdown()
    print("Weibo plugin tests passed")


if __name__ == "__main__":
    run_tests()
