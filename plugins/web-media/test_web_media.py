"""Offline unit + local loopback HTTP fixture tests for the Web-Media JSON-RPC plugin."""
from __future__ import annotations

import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import main as wm  # noqa: E402

PNG_STUB = b"\x89PNG\r\n\x1a\n" + b"\x00" * 16
MP4_STUB = b"\x00\x00\x00\x18ftypmp42" + b"\x00" * 32


class MockArticle(BaseHTTPRequestHandler):
    def log_message(self, format, *args):  # noqa: A002
        pass

    def do_GET(self):
        base = f"http://127.0.0.1:{self.server.server_port}"
        if self.path == "/article":
            html = (
                '<html><head><meta property="og:title" content="技术架构图解" />'
                '<meta name="author" content="架构师" /></head><body>'
                f'<img data-original="{base}/img/a.png" src="data:image/gif;base64,R0lGODlhAQAB" />'
                f'<img data-src="/img/b?wx_fmt=png" />'
                '<img src="/pixel.png" width="1" height="1" />'
                f'<video><source src="{base}/clip.mp4" type="video/mp4" /></video>'
                "</body></html>"
            )
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.end_headers()
            self.wfile.write(html.encode("utf-8"))
            return
        if self.path in ("/img/a.png", "/img/b?wx_fmt=png"):
            self.send_response(200)
            self.end_headers()
            self.wfile.write(PNG_STUB)
            return
        if self.path == "/clip.mp4":
            self.send_response(200)
            self.end_headers()
            self.wfile.write(MP4_STUB)
            return
        self.send_response(404)
        self.end_headers()


def run_tests() -> None:
    server = ThreadingHTTPServer(("127.0.0.1", 0), MockArticle)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{server.server_port}"
    try:
        client = wm.WebMediaClient()
        info = wm.handle_request({"method": "inspect", "params": {"url": f"{base}/article"}}, client)
        assert info["title"] == "技术架构图解" and info["author"] == "架构师"
        assert info["items"] == ["01.png", "02.png", "03.mp4"]

        with tempfile.TemporaryDirectory() as tmp:
            dl = wm.handle_request({"method": "download", "params": {"url": f"{base}/article", "directory": tmp}}, client)
            assert len(dl["files"]) == 3
            assert Path(dl["files"][0]).read_bytes() == PNG_STUB
            assert Path(dl["files"][2]).read_bytes() == MP4_STUB
    finally:
        server.shutdown()
    print("Web-Media plugin tests passed")


if __name__ == "__main__":
    run_tests()
