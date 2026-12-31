"""Offline unit + local loopback HTTP fixture tests for the Xiaohongshu JSON-RPC plugin."""
from __future__ import annotations

import json
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import main as xhs  # noqa: E402

PNG_STUB = b"\x89PNG\r\n\x1a\n" + b"\x00" * 16
MP4_STUB = b"\x00\x00\x00\x18ftypmp42" + b"\x00" * 32
NOTE_GAL = "65a1b2c3d4e5f60708090a01"
NOTE_VID = "65a1b2c3d4e5f60708090a02"
USER_ID = "60a1b2c3d4e5f60708090b99"


class MockXhs(BaseHTTPRequestHandler):
    def log_message(self, format, *args):  # noqa: A002
        pass

    def do_GET(self):
        base = f"http://127.0.0.1:{self.server.server_port}"
        if self.path == "/short-xhs":
            self.send_response(302)
            self.send_header("Location", f"{base}/explore/{NOTE_GAL}?xsec_token=tok123")
            self.end_headers()
            return
        if self.path == "/redirect-untrusted":
            self.send_response(302)
            self.send_header("Location", f"{base}/echo-cookie")
            self.end_headers()
            return
        if self.path == "/echo-cookie":
            self.send_response(200)
            self.end_headers()
            self.wfile.write(self.headers.get("Cookie", "").encode("utf-8"))
            return
        if self.path.startswith(f"/explore/{NOTE_GAL}"):
            state = (
                '{"note":{"noteDetailMap":{"' + NOTE_GAL + '":{"note":{'
                '"noteId":"' + NOTE_GAL + '",'
                '"type":"normal",'
                '"title":"樱花实况图文",'
                '"desc":"测试描述",'
                '"user":{"nickname":"小红薯博主"},'
                '"imageList":['
                '{"urlDefault":"' + base + '/img/1.png","livePhoto":true,"stream":{"h264":[{"masterUrl":"' + base + '/media/live.mp4"}]}},'
                '{"urlDefault":"' + base + '/img/2.png","livePhoto":false,"extra":undefined}'
                ']}}}}}'
            )
            html = f"<html><script>window.__INITIAL_STATE__={state}</script></html>"
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.end_headers()
            self.wfile.write(html.encode("utf-8"))
            return
        if self.path.startswith(f"/explore/{NOTE_VID}"):
            state = json.dumps(
                {
                    "note": {
                        "noteDetailMap": {
                            NOTE_VID: {
                                "note": {
                                    "noteId": NOTE_VID,
                                    "type": "video",
                                    "title": "旅行 Vlog",
                                    "desc": "4K 实拍",
                                    "user": {"nickname": "视频创作者"},
                                    "interactInfo": {"likedCount": "2.3万"},
                                    "video": {
                                        "capa": {"duration": 42},
                                        "media": {
                                            "stream": {
                                                "h264": [
                                                    {
                                                        "masterUrl": f"{base}/media/vlog.mp4",
                                                        "width": 1080,
                                                        "height": 1920,
                                                        "fps": 30,
                                                        "videoBitrate": 3200000,
                                                    }
                                                ]
                                            }
                                        },
                                    },
                                }
                            }
                        }
                    }
                },
                ensure_ascii=False,
            )
            html = f"<html><script>window.__INITIAL_STATE__={state}</script></html>"
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.end_headers()
            self.wfile.write(html.encode("utf-8"))
            return
        if self.path == "/api/sns/web/v2/user/me":
            resp = {
                "success": True,
                "data": {
                    "guest": False,
                    "user_id": USER_ID,
                    "nickname": "薯队长",
                    "imageb": f"{base}/img/1.png",
                },
            }
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.end_headers()
            self.wfile.write(json.dumps(resp).encode("utf-8"))
            return
        if self.path.startswith("/api/sns/web/v2/note/collect/page"):
            resp = {
                "success": True,
                "data": {
                    "has_more": False,
                    "cursor": "",
                    "notes": [
                        {
                            "note_id": NOTE_GAL,
                            "display_title": "收藏图文",
                            "type": "normal",
                            "xsec_token": "tok999",
                            "user": {"nickname": "博主甲"},
                        },
                        {
                            "note_id": NOTE_VID,
                            "display_title": "收藏视频",
                            "type": "video",
                            "user": {"nickname": "博主乙"},
                        },
                    ],
                },
            }
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.end_headers()
            self.wfile.write(json.dumps(resp).encode("utf-8"))
            return
        if self.path in ("/img/1.png", "/img/2.png"):
            self.send_response(200)
            self.send_header("Content-Type", "image/png")
            self.end_headers()
            self.wfile.write(PNG_STUB)
            return
        if self.path in ("/media/live.mp4", "/media/vlog.mp4"):
            self.send_response(200)
            self.send_header("Content-Type", "video/mp4")
            self.end_headers()
            self.wfile.write(MP4_STUB)
            return
        self.send_response(404)
        self.end_headers()


def run_tests() -> None:
    assert xhs.is_trusted_cookie_host("https://edith.xiaohongshu.com/api/sns/web/v2/user/me")
    assert not xhs.is_trusted_cookie_host("https://evil-xiaohongshu.com/steal")

    server = ThreadingHTTPServer(("127.0.0.1", 0), MockXhs)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{server.server_port}"
    try:
        client = xhs.XiaohongshuClient(
            cookies={"web_session": "demo_sess", "a1": "demo_a1"},
            user_me_url=f"{base}/api/sns/web/v2/user/me",
            api_base=base,
            allow_loopback_cookies=True,
        )
        # Cookie stripped on untrusted redirect
        raw_cookie, _ = client.request_bytes(f"{base}/redirect-untrusted", send_cookies=True)
        assert raw_cookie == b""

        # Short-link -> gallery + LivePhoto inspect (with JS `undefined` sanitization)
        gal = xhs.handle_request({"method": "inspect", "params": {"url": f"{base}/short-xhs"}}, client)
        assert gal["title"] == "樱花实况图文"
        assert gal["items"] == ["01.png", "01_live.mp4", "02.png"]

        # Video inspect
        vid = xhs.handle_request({"method": "inspect", "params": {"url": f"{base}/explore/{NOTE_VID}"}}, client)
        assert vid["title"] == "旅行 Vlog" and vid["formats"][0]["height"] == 1920

        with tempfile.TemporaryDirectory() as tmp:
            dl_gal = xhs.handle_request(
                {"method": "download", "params": {"url": f"{base}/explore/{NOTE_GAL}", "directory": tmp}},
                client,
            )
            assert len(dl_gal["files"]) == 3
            assert Path(dl_gal["files"][0]).read_bytes() == PNG_STUB
            assert Path(dl_gal["files"][1]).read_bytes() == MP4_STUB

            dl_vid = xhs.handle_request(
                {"method": "download", "params": {"url": f"{base}/explore/{NOTE_VID}", "directory": tmp, "quality": "best"}},
                client,
            )
            assert len(dl_vid["files"]) == 1 and Path(dl_vid["files"][0]).read_bytes() == MP4_STUB

        # Account verification
        verified = xhs.handle_request({"method": "verify_account", "params": {}}, client)
        assert verified["label"] == "薯队长" and verified["handle"] == USER_ID

        # Collection listing preserves xsec_token
        listing = xhs.handle_request(
            {"method": "list_collection", "params": {"url": f"https://www.xiaohongshu.com/user/profile/{USER_ID}?tab=collect", "limit": 20}},
            client,
        )
        assert len(listing["items"]) == 2
        assert "xsec_token=tok999" in listing["items"][0]["url"]
        assert listing["items"][1]["media_type"] == "video"
    finally:
        server.shutdown()
    print("Xiaohongshu plugin tests passed")


if __name__ == "__main__":
    run_tests()
