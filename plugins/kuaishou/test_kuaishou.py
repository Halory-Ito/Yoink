"""Offline unit + local loopback HTTP fixture tests for the Kuaishou JSON-RPC plugin."""
from __future__ import annotations

import json
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import main as ks  # noqa: E402

PNG_STUB = b"\x89PNG\r\n\x1a\n" + b"\x00" * 16
MP4_STUB = b"\x00\x00\x00\x18ftypmp42" + b"\x00" * 32


class MockKuaishou(BaseHTTPRequestHandler):
    def log_message(self, format, *args):  # noqa: A002
        pass

    def do_GET(self):
        if self.path == "/short-redirect":
            self.send_response(302)
            self.send_header("Location", f"http://127.0.0.1:{self.server.server_port}/short-video/3xvideo123")
            self.end_headers()
            return
        if self.path == "/short-video/3xvideo123":
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.end_headers()
            self.wfile.write(b"<html><body>ok</body></html>")
            return
        if self.path == "/redirect-untrusted":
            self.send_response(302)
            self.send_header("Location", f"http://127.0.0.1:{self.server.server_port}/echo-cookie")
            self.end_headers()
            return
        if self.path == "/echo-cookie":
            cookie = self.headers.get("Cookie", "")
            self.send_response(200)
            self.send_header("Content-Type", "text/plain")
            self.end_headers()
            self.wfile.write(cookie.encode("utf-8"))
            return
        if self.path == "/media/1080p.mp4":
            self.send_response(200)
            self.send_header("Content-Type", "video/mp4")
            self.end_headers()
            self.wfile.write(MP4_STUB)
            return
        if self.path in ("/img/a.png", "/img/b.png"):
            self.send_response(200)
            self.send_header("Content-Type", "image/png")
            self.end_headers()
            self.wfile.write(PNG_STUB)
            return
        self.send_response(404)
        self.end_headers()

    def do_POST(self):
        length = int(self.headers.get("Content-Length", "0"))
        body = json.loads(self.rfile.read(length).decode("utf-8"))
        base = f"http://127.0.0.1:{self.server.server_port}"

        if self.path == "/graphql":
            op = body.get("operationName")
            variables = body.get("variables") or {}
            if op == "visionVideoDetail":
                pid = variables.get("photoId")
                if pid == "3xvideo123":
                    resp = {
                        "data": {
                            "visionVideoDetail": {
                                "status": 1,
                                "type": "VIDEO",
                                "author": {"id": "3xauthor", "name": "快手创作者"},
                                "photo": {
                                    "id": "3xvideo123",
                                    "duration": 15200,
                                    "caption": "测试无水印视频 #日常",
                                    "likeCount": "1.2万",
                                    "realLikeCount": 12345,
                                    "viewCount": "5万",
                                    "photoUrl": f"{base}/media/1080p.mp4",
                                    "manifest": {
                                        "adaptationSet": [
                                            {
                                                "representation": [
                                                    {
                                                        "id": "hd1080",
                                                        "url": f"{base}/media/1080p.mp4",
                                                        "width": 1080,
                                                        "height": 1920,
                                                        "frameRate": 30,
                                                        "avgBitrate": 2400000,
                                                        "qualityLabel": "1080p",
                                                        "codecs": "avc1",
                                                    }
                                                ]
                                            }
                                        ]
                                    },
                                },
                            }
                        }
                    }
                else:
                    resp = {"data": {"visionVideoDetail": {"type": "ATLAS", "photo": {"id": pid, "photoType": "ATLAS"}}}}
            elif op == "visionProfile":
                resp = {
                    "data": {
                        "visionProfile": {
                            "result": 1,
                            "userProfile": {
                                "profile": {
                                    "user_id": "3xowner999",
                                    "user_name": "快手测试号",
                                    "headurl": f"{base}/img/a.png",
                                }
                            },
                        }
                    }
                }
            elif op == "visionProfileLikePhotoList":
                resp = {
                    "data": {
                        "visionProfileLikePhotoList": {
                            "result": 1,
                            "pcursor": "no_more",
                            "feeds": [
                                {
                                    "author": {"id": "a1", "name": "作者甲"},
                                    "photo": {"id": "3xvideo123", "caption": "喜欢的视频", "duration": 12000, "photoType": "VIDEO"},
                                },
                                {
                                    "author": {"id": "a2", "name": "作者乙"},
                                    "photo": {"id": "3xatlas456", "caption": "喜欢的图文", "photoType": "ATLAS"},
                                },
                            ],
                        }
                    }
                }
            else:
                resp = {"data": {}}
            data = json.dumps(resp).encode("utf-8")
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.end_headers()
            self.wfile.write(data)
            return

        if self.path == "/rest/wd/photo/info":
            pid = body.get("photoId")
            resp = {
                "photo": {
                    "photoId": pid,
                    "caption": "夏日风景图集",
                    "userName": "摄影师",
                    "userId": "3xphotog",
                    "ext_params": {
                        "atlas": {
                            "cdn": [f"127.0.0.1:{self.server.server_port}"],
                            "list": [f"{base}/img/a.png", f"{base}/img/b.png"],
                        }
                    },
                }
            }
            data = json.dumps(resp).encode("utf-8")
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.end_headers()
            self.wfile.write(data)
            return

        self.send_response(404)
        self.end_headers()


def run_tests() -> None:
    # 1. Cookie host isolation check (mitigates third-party redirect cookie leaks)
    assert ks.is_trusted_cookie_host("https://www.kuaishou.com/graphql")
    assert ks.is_trusted_cookie_host("https://v.m.chenzhongtech.com/rest/wd/photo/info")
    assert not ks.is_trusted_cookie_host("https://evil-kuaishou.com/steal")
    assert not ks.is_trusted_cookie_host("https://example.org/redirect")

    server = ThreadingHTTPServer(("127.0.0.1", 0), MockKuaishou)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{server.server_port}"
    try:
        client = ks.KuaishouClient(
            cookies={"userId": "3xowner999", "did": "web_demo"},
            graphql_url=f"{base}/graphql",
            h5_info_urls=(f"{base}/rest/wd/photo/info",),
            allow_loopback_cookies=True,
        )

        # 1b. SafeRedirectHandler strips Cookie when redirecting to non-trusted host
        raw_cookie, _ = client.request_bytes(f"{base}/redirect-untrusted", send_cookies=True)
        assert raw_cookie == b"", f"Cookie leaked across untrusted redirect: {raw_cookie!r}"

        # 2. Short-link redirect + video inspect
        video_info = ks.handle_request({"method": "inspect", "params": {"url": f"{base}/short-redirect"}}, client)
        assert video_info["title"] == "测试无水印视频 #日常"
        assert video_info["author"] == "快手创作者"
        assert len(video_info["formats"]) == 1 and video_info["formats"][0]["height"] == 1920

        # 3. Atlas (图文) inspect
        atlas_info = ks.handle_request(
            {"method": "inspect", "params": {"url": "https://www.kuaishou.com/short-video/3xatlas456"}},
            client,
        )
        assert atlas_info["type"] == "atlas" and atlas_info["image_count"] == 2
        assert atlas_info["items"] == ["01.png", "02.png"]

        with tempfile.TemporaryDirectory() as tmp:
            # 4. Video download
            dl_video = ks.handle_request(
                {"method": "download", "params": {"url": "https://www.kuaishou.com/short-video/3xvideo123", "directory": tmp, "quality": "best"}},
                client,
            )
            assert len(dl_video["files"]) == 1
            assert Path(dl_video["files"][0]).read_bytes() == MP4_STUB

            # 5. Multi-image atlas download
            dl_atlas = ks.handle_request(
                {"method": "download", "params": {"url": "https://www.kuaishou.com/short-video/3xatlas456", "directory": tmp, "quality": "original"}},
                client,
            )
            assert len(dl_atlas["files"]) == 2
            assert all(Path(p).read_bytes() == PNG_STUB for p in dl_atlas["files"])

        # 6. Account verification
        verified = ks.handle_request({"method": "verify_account", "params": {}}, client)
        assert verified["label"] == "快手测试号" and verified["handle"] == "3xowner999"
        assert verified["avatar_url"] == f"{base}/img/a.png"

        # 7. Liked collection listing
        listing = ks.handle_request(
            {"method": "list_collection", "params": {"url": "https://www.kuaishou.com/liked", "limit": 20}},
            client,
        )
        assert len(listing["items"]) == 2
        assert listing["items"][0]["media_type"] == "video"
        assert listing["items"][1]["media_type"] == "gallery"
    finally:
        server.shutdown()

    print("Kuaishou plugin tests passed")


if __name__ == "__main__":
    run_tests()
