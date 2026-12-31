"""Offline unit + local loopback HTTP fixture tests for the Spotify audio-matching JSON-RPC plugin."""
from __future__ import annotations

import json
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import main as sp  # noqa: E402

JPG_STUB = b"\xff\xd8\xff\xe0" + b"\x00" * 16
MP3_STUB = b"ID3\x03\x00" + b"\x00" * 16


class MockSpotify(BaseHTTPRequestHandler):
    def log_message(self, format, *args):  # noqa: A002
        pass

    def do_GET(self):
        base = f"http://127.0.0.1:{self.server.server_port}"
        if self.path == "/embed/track/5sYtvIl1mx9QuIgwC6FDU1":
            nd = {
                "props": {
                    "pageProps": {
                        "state": {
                            "data": {
                                "entity": {
                                    "type": "track",
                                    "name": "淘汰",
                                    "artists": [{"name": "Eason Chan"}],
                                    "duration": 285000,
                                    "releaseDate": {"isoString": "2007-01-01T00:00:00Z"},
                                    "visualIdentity": {"image": [{"url": f"{base}/cover.jpg", "maxWidth": 640}]},
                                }
                            }
                        }
                    }
                }
            }
            html = f'<html><script id="__NEXT_DATA__" type="application/json">{json.dumps(nd, ensure_ascii=False)}</script></html>'
            self.send_response(200)
            self.end_headers()
            self.wfile.write(html.encode("utf-8"))
            return
        if self.path == "/embed/playlist/37i9dQZF1DX0":
            nd = {
                "props": {
                    "pageProps": {
                        "state": {
                            "data": {
                                "entity": {
                                    "name": "Chill Focus",
                                    "subtitle": "Spotify Editorial",
                                    "coverArt": {"sources": [{"url": f"{base}/cover.jpg", "width": 640}]},
                                    "trackList": [
                                        {"uri": "spotify:track:t1", "title": "Track One", "subtitle": "Artist A", "duration": 185000},
                                        {"uri": "spotify:track:t2", "title": "Track Two", "subtitle": "Artist B", "duration": 210000},
                                    ],
                                }
                            }
                        }
                    }
                }
            }
            html = f'<html><script id="__NEXT_DATA__" type="application/json">{json.dumps(nd)}</script></html>'
            self.send_response(200)
            self.end_headers()
            self.wfile.write(html.encode("utf-8"))
            return
        if self.path == "/cover.jpg":
            self.send_response(200)
            self.end_headers()
            self.wfile.write(JPG_STUB)
            return
        self.send_response(404)
        self.end_headers()


class StubDownloadSpotifyClient(sp.SpotifyClient):
    """Subclass avoiding external yt-dlp calls in offline unit tests."""

    def download_track_audio(
        self,
        title,
        artist,
        album,
        release_date,
        track_num,
        target_duration,
        cover_bytes,
        destination,
        rate_limit=None,
    ):
        assert cover_bytes == JPG_STUB
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_bytes(MP3_STUB)
        return destination


def run_tests() -> None:
    # 1. Candidate ranking selects official Topic channel + matching duration over live/remix
    picked = sp.pick_best_youtube_match(
        [
            {"id": "bad1", "title": "淘汰 (Live 现场翻唱)", "channel": "RandomCover", "duration": 310},
            {"id": "good1", "title": "淘汰", "channel": "Eason Chan - Topic", "duration": 286},
            {"id": "bad2", "title": "淘汰 (Slowed + Reverb)", "channel": "LoFi", "duration": 340},
        ],
        title="淘汰",
        artist="Eason Chan",
        target_duration=285.0,
    )
    assert picked is not None and picked["id"] == "good1"

    server = ThreadingHTTPServer(("127.0.0.1", 0), MockSpotify)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{server.server_port}"
    try:
        client = StubDownloadSpotifyClient(spotify_base=base)
        track_url = "https://open.spotify.com/track/5sYtvIl1mx9QuIgwC6FDU1"
        playlist_url = "https://open.spotify.com/playlist/37i9dQZF1DX0"

        # 2. Single track inspect exposes audio format + duration + upload_date
        t_info = sp.handle_request({"method": "inspect", "params": {"url": track_url}}, client)
        assert t_info["title"] == "淘汰" and t_info["author"] == "Eason Chan"
        assert t_info["duration"] == 285.0 and t_info["upload_date"] == "20070101"
        assert len(t_info["formats"]) == 1 and t_info["formats"][0]["ext"] == "mp3"

        # 3. Playlist inspect lists formatted track MP3 filenames
        p_info = sp.handle_request({"method": "inspect", "params": {"url": playlist_url}}, client)
        assert p_info["title"] == "Chill Focus"
        assert p_info["items"] == ["01. Artist A - Track One.mp3", "02. Artist B - Track Two.mp3"]

        # 4. Track & playlist downloads
        with tempfile.TemporaryDirectory() as tmp:
            dl_track = sp.handle_request({"method": "download", "params": {"url": track_url, "directory": tmp}}, client)
            assert len(dl_track["files"]) == 1
            assert Path(dl_track["files"][0]).name == "Eason Chan - 淘汰.mp3"
            assert Path(dl_track["files"][0]).read_bytes() == MP3_STUB

            dl_pl = sp.handle_request({"method": "download", "params": {"url": playlist_url, "directory": tmp}}, client)
            assert len(dl_pl["files"]) == 2
            assert {Path(p).name for p in dl_pl["files"]} == {"01. Artist A - Track One.mp3", "02. Artist B - Track Two.mp3"}

        # 5. Collection listing
        listing = sp.handle_request({"method": "list_collection", "params": {"url": playlist_url, "limit": 10}}, client)
        assert len(listing["items"]) == 2 and listing["items"][0]["title"] == "Track One"
    finally:
        server.shutdown()
    print("Spotify plugin tests passed")


if __name__ == "__main__":
    run_tests()
