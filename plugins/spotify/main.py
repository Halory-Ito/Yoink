"""Yoink JSON-RPC 2.0 external plugin for Spotify (metadata + YouTube audio match via yt-dlp + FFmpeg cover/tag embed).

Compliant workflow (same approach as spotDL): never touches or bypasses Spotify DRM.
Reads public Spotify track/album/playlist metadata & 640px cover art, matches official audio
on YouTube via local yt-dlp (scored by channel, title, and duration), and embeds Spotify
cover art and ID3v2.3 tags via local FFmpeg.
"""
from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any

DESKTOP_UA = (
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
    "(KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
)
SPOTIFY_BASE = "https://open.spotify.com"
_STREAM_PROGRESS = False


def emit_progress(downloaded: int, total: int | None = None) -> None:
    if not _STREAM_PROGRESS:
        return
    msg = {
        "jsonrpc": "2.0",
        "method": "progress",
        "params": {"bytes": max(0, int(downloaded)), "total": int(total) if total and total > 0 else None},
    }
    sys.stdout.buffer.write((json.dumps(msg, ensure_ascii=True) + "\n").encode("utf-8"))
    sys.stdout.buffer.flush()


def parse_yt_dlp_progress(line: str) -> tuple[int, int | None] | None:
    if not line.startswith("YOINK_PROGRESS "):
        return None
    parts = line[len("YOINK_PROGRESS ") :].strip().split()
    if not parts:
        return None
    try:
        downloaded = int(float(parts[0]))
    except ValueError:
        return None
    total: int | None = None
    for tok in parts[1:3]:
        try:
            val = int(float(tok))
            if val > 0:
                total = val
                break
        except ValueError:
            continue
    return downloaded, total
PENALTY_KEYWORDS = (
    "karaoke",
    "instrumental",
    "nightcore",
    "slowed",
    "reverb",
    "8d audio",
    "remix",
    "reaction",
    "cover",
    "live",
    "翻唱",
    "伴奏",
    "现场",
    "钢琴版",
)


def sanitize_filename(name: str, fallback: str = "spotify") -> str:
    cleaned = re.sub(r'[<>:"/\\|?*\x00-\x1f\r\n]+', "_", (name or "").strip())
    cleaned = re.sub(r"\s+", " ", cleaned).strip(" .")
    cleaned = cleaned[:90].strip(" .")
    stem = cleaned.split(".")[0].upper() if cleaned else ""
    if not cleaned or stem in {"CON", "PRN", "AUX", "NUL"} or re.fullmatch(r"(COM|LPT)\d", stem):
        return fallback
    return cleaned


def unique_path(directory: Path, filename: str) -> Path:
    directory.mkdir(parents=True, exist_ok=True)
    candidate = directory / filename
    if not candidate.exists():
        return candidate
    stem, suffix = candidate.stem, candidate.suffix
    for idx in range(1, 10000):
        alt = directory / f"{stem} ({idx}){suffix}"
        if not alt.exists():
            return alt
    raise RuntimeError("too many filename conflicts")


def find_tool(name: str) -> Path | None:
    env_key = f"YOINK_{name.replace('-', '_').upper()}"
    env_val = os.environ.get(env_key)
    if env_val and Path(env_val).is_file():
        return Path(env_val)
    exe = f"{name}.exe" if os.name == "nt" else name
    candidates = [
        Path(sys.executable).resolve().parent / exe,
    ]
    yoink_home = Path(os.environ.get("YOINK_HOME") or (Path.home() / ".yoink"))
    sub = "Scripts" if os.name == "nt" else "bin"
    candidates.append(yoink_home / "tools" / sub / exe)
    for c in candidates:
        if c.is_file():
            return c
    found = shutil.which(name)
    return Path(found) if found else None


def parse_spotify_url(url: str) -> tuple[str, str]:
    parsed = urllib.parse.urlparse(url)
    m = re.search(r"/(track|album|playlist|artist|episode|show)/([A-Za-z0-9]+)", parsed.path)
    if not m:
        raise RuntimeError("expected a Spotify track, album, playlist, or artist URL")
    return m.group(1), m.group(2)


def extract_next_data(html: str) -> dict[str, Any] | None:
    m = re.search(r'<script[^>]+id=["\']__NEXT_DATA__["\'][^>]*>(.*?)</script>', html, re.DOTALL)
    if not m:
        return None
    try:
        return json.loads(m.group(1))
    except json.JSONDecodeError:
        return None


def pick_best_youtube_match(
    candidates: list[dict[str, Any]],
    title: str,
    artist: str | None,
    target_duration: float | None,
) -> dict[str, Any] | None:
    """Rank ytsearch candidates by channel authority, duration proximity, and title fidelity."""
    if not candidates:
        return None
    title_low = (title or "").lower()
    artist_low = (artist or "").lower()
    artist_tokens = [tok for tok in re.split(r"[,&/\s]+", artist_low) if len(tok) >= 2]

    best_entry: dict[str, Any] | None = None
    best_score = -10_000.0

    for idx, entry in enumerate(candidates):
        if not isinstance(entry, dict):
            continue
        vid_id = entry.get("id")
        cand_url = entry.get("url") or entry.get("webpage_url")
        if not vid_id and not cand_url:
            continue
        cand_title = str(entry.get("title") or "").lower()
        channel = str(entry.get("channel") or entry.get("uploader") or "").lower()
        dur = entry.get("duration")

        # Slight preference for higher YouTube search rank
        score = max(0.0, 8.0 - idx * 1.5)

        if channel.endswith(" - topic") or "official audio" in cand_title or "provided to youtube" in cand_title:
            score += 35.0
        elif "official" in channel or "vevo" in channel:
            score += 12.0

        if title_low and title_low in cand_title:
            score += 22.0
        for tok in artist_tokens:
            if tok in cand_title or tok in channel:
                score += 10.0

        if isinstance(dur, (int, float)) and dur > 0 and isinstance(target_duration, (int, float)) and target_duration > 0:
            diff = abs(float(dur) - float(target_duration))
            if diff <= 5:
                score += 40.0
            elif diff <= 15:
                score += 22.0
            elif diff <= 30:
                score += 6.0
            elif diff > 120:
                score -= 60.0
            elif diff > 60:
                score -= 35.0

        for bad in PENALTY_KEYWORDS:
            if bad in cand_title and bad not in title_low:
                score -= 30.0

        if score > best_score:
            best_score = score
            best_entry = entry

    return best_entry


class SpotifyClient:
    def __init__(
        self,
        proxy: str | None = None,
        retries: int = 2,
        spotify_base: str = SPOTIFY_BASE,
    ) -> None:
        self.proxy = proxy.strip() if isinstance(proxy, str) and proxy.strip() else None
        self.retries = max(0, int(retries))
        self.spotify_base = spotify_base.rstrip("/")
        handlers: list[Any] = []
        if self.proxy and self.proxy.startswith(("http://", "https://")):
            handlers.append(urllib.request.ProxyHandler({"http": self.proxy, "https": self.proxy}))
        self.opener = urllib.request.build_opener(*handlers)

    def fetch_bytes(self, url: str) -> bytes:
        last_err: Exception | None = None
        for attempt in range(self.retries + 1):
            try:
                req = urllib.request.Request(url, headers={"User-Agent": DESKTOP_UA})
                with self.opener.open(req, timeout=25) as resp:
                    return resp.read()
            except Exception as err:
                last_err = err
                if attempt < self.retries:
                    time.sleep(0.4 * (attempt + 1))
        raise RuntimeError(f"Spotify request failed: {last_err}")

    def resolve_entity(self, url: str) -> dict[str, Any]:
        kind, item_id = parse_spotify_url(url)
        canonical = f"https://open.spotify.com/{kind}/{item_id}"
        entity: dict[str, Any] = {}

        try:
            html = self.fetch_bytes(f"{self.spotify_base}/embed/{kind}/{item_id}").decode("utf-8", errors="replace")
            nd = extract_next_data(html) or {}
            cand = (((nd.get("props") or {}).get("pageProps") or {}).get("state") or {}).get("data") or {}
            if isinstance(cand.get("entity"), dict):
                entity = cand["entity"]
        except Exception:
            entity = {}

        oembed: dict[str, Any] = {}
        if not entity:
            try:
                raw = self.fetch_bytes(f"{self.spotify_base}/oembed?url={urllib.parse.quote(canonical, safe='')}")
                oembed = json.loads(raw.decode("utf-8", errors="replace"))
            except Exception:
                oembed = {}

        if not entity and not oembed:
            raise RuntimeError("could not fetch Spotify public metadata")

        title = str(entity.get("name") or entity.get("title") or oembed.get("title") or f"Spotify {item_id}").strip()
        artists = [a.get("name") for a in (entity.get("artists") or []) if isinstance(a, dict) and a.get("name")]
        author = ", ".join(artists) if artists else (entity.get("subtitle") or None)

        dur_ms = entity.get("duration")
        duration = round(dur_ms / 1000.0, 2) if isinstance(dur_ms, (int, float)) and dur_ms > 0 else None

        rel_iso = ((entity.get("releaseDate") or {}).get("isoString") or "") if isinstance(entity.get("releaseDate"), dict) else ""
        release_date = rel_iso[:10] if len(rel_iso) >= 10 else None
        upload_date = release_date.replace("-", "") if release_date else None

        cover_sources = (
            ((entity.get("visualIdentity") or {}).get("image"))
            or ((entity.get("coverArt") or {}).get("sources"))
            or []
        )
        cover_url = None
        if isinstance(cover_sources, list) and cover_sources:
            best = max(
                (s for s in cover_sources if isinstance(s, dict) and s.get("url")),
                key=lambda s: (s.get("maxWidth") or s.get("width") or 0),
                default=None,
            )
            if best:
                cover_url = best.get("url")
        if not cover_url and isinstance(oembed.get("thumbnail_url"), str):
            cover_url = oembed["thumbnail_url"]

        tracks: list[dict[str, Any]] = []
        for idx, tr in enumerate(entity.get("trackList") or []):
            if not isinstance(tr, dict):
                continue
            uri = str(tr.get("uri") or "")
            tid = uri.rsplit(":", 1)[-1] if ":" in uri else str(idx + 1)
            t_dur_ms = tr.get("duration")
            t_dur = round(t_dur_ms / 1000.0, 2) if isinstance(t_dur_ms, (int, float)) and t_dur_ms > 0 else None
            t_title = str(tr.get("title") or f"Track {idx + 1}").strip()
            t_author = str(tr.get("subtitle") or author or "").strip() or None
            tracks.append(
                {
                    "id": tid,
                    "track_num": idx + 1,
                    "title": t_title,
                    "author": t_author,
                    "album": title if kind == "album" else None,
                    "duration": t_dur,
                    "release_date": release_date,
                    "url": f"https://open.spotify.com/track/{tid}",
                    "media_type": "video",
                }
            )

        return {
            "kind": kind,
            "id": item_id,
            "title": title,
            "author": author,
            "duration": duration,
            "release_date": release_date,
            "upload_date": upload_date,
            "cover_url": cover_url,
            "tracks": tracks,
            "webpage_url": canonical,
        }

    def match_youtube_url(
        self,
        yt_dlp: Path,
        title: str,
        artist: str | None,
        target_duration: float | None,
    ) -> str:
        query = f"{artist} - {title} audio" if artist else f"{title} audio"
        cmd = [
            str(yt_dlp),
            "--ignore-config",
            "--no-plugin-dirs",
            "--flat-playlist",
            "--no-warnings",
            "--dump-single-json",
            "--encoding",
            "utf-8",
            "--retries",
            str(self.retries),
        ]
        if self.proxy:
            cmd.extend(["--proxy", self.proxy])
        cmd.append(f"ytsearch5:{query}")
        env = dict(os.environ, PYTHONUTF8="1", PYTHONIOENCODING="utf-8")
        proc = subprocess.run(cmd, env=env, capture_output=True, timeout=45)
        if proc.returncode != 0:
            err = proc.stderr.decode("utf-8", errors="replace").strip().splitlines()
            raise RuntimeError(f"YouTube search failed: {err[-1] if err else proc.returncode}")
        data = json.loads(proc.stdout.decode("utf-8", errors="replace"))
        entries = data.get("entries") or []
        best = pick_best_youtube_match(entries, title, artist, target_duration)
        if not best:
            raise RuntimeError(f"no matching YouTube audio found for '{query}'")
        url = best.get("webpage_url") or best.get("url")
        if isinstance(url, str) and url.startswith(("http://", "https://")):
            return url
        vid = best.get("id")
        if isinstance(vid, str) and vid:
            return f"https://www.youtube.com/watch?v={vid}"
        raise RuntimeError(f"invalid YouTube match for '{query}'")

    def download_track_audio(
        self,
        title: str,
        artist: str | None,
        album: str | None,
        release_date: str | None,
        track_num: int | None,
        target_duration: float | None,
        cover_bytes: bytes | None,
        destination: Path,
        rate_limit: int | None = None,
    ) -> Path:
        yt_dlp = find_tool("yt-dlp")
        if not yt_dlp:
            raise RuntimeError("yt-dlp is required for Spotify audio matching (run `yoink deps install`)")
        ffmpeg = find_tool("ffmpeg")
        if not ffmpeg:
            raise RuntimeError("FFmpeg is required for Spotify MP3/cover embedding (run `yoink deps install`)")

        yt_url = self.match_youtube_url(yt_dlp, title, artist, target_duration)
        env = dict(os.environ, PYTHONUTF8="1", PYTHONIOENCODING="utf-8")

        with tempfile.TemporaryDirectory(prefix="yoink_sp_") as stage:
            stage_dir = Path(stage)
            cmd = [
                str(yt_dlp),
                "--ignore-config",
                "--no-plugin-dirs",
                "--no-playlist",
                "--no-warnings",
                "--newline",
                "--progress",
                "--progress-template",
                "download:YOINK_PROGRESS %(progress.downloaded_bytes)s %(progress.total_bytes)s %(progress.total_bytes_estimate)s",
                "--encoding",
                "utf-8",
                "--retries",
                str(self.retries),
                "--ffmpeg-location",
                str(ffmpeg),
                "-x",
                "--audio-format",
                "mp3",
                "--audio-quality",
                "0",
                "-o",
                str(stage_dir / "track.%(ext)s"),
            ]
            if self.proxy:
                cmd.extend(["--proxy", self.proxy])
            if rate_limit and rate_limit > 0:
                cmd.extend(["--limit-rate", str(rate_limit)])
            node = find_tool("node")
            if node:
                cmd.extend(["--js-runtimes", "node"])
            cmd.extend(["--", yt_url])

            proc = subprocess.Popen(
                cmd,
                env=env,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )
            last_emit = 0.0
            assert proc.stdout is not None
            for raw_line in proc.stdout:
                parsed = parse_yt_dlp_progress(raw_line.decode("utf-8", errors="replace").strip())
                if parsed is not None:
                    dl_bytes, total_bytes = parsed
                    now = time.monotonic()
                    if now - last_emit >= 0.12 or (total_bytes and dl_bytes >= total_bytes):
                        emit_progress(dl_bytes, total_bytes)
                        last_emit = now
            stderr_bytes = proc.stderr.read() if proc.stderr else b""
            proc.wait(timeout=300)
            if proc.returncode != 0:
                err = stderr_bytes.decode("utf-8", errors="replace").strip().splitlines()
                raise RuntimeError(f"audio download failed: {err[-1] if err else proc.returncode}")

            audio_files = list(stage_dir.glob("track.*"))
            mp3_src = next((f for f in audio_files if f.suffix.lower() == ".mp3"), audio_files[0] if audio_files else None)
            if not mp3_src or not mp3_src.is_file():
                raise RuntimeError("yt-dlp did not produce an audio file")

            destination.parent.mkdir(parents=True, exist_ok=True)
            part = destination.with_suffix(".part.mp3")
            ff_cmd = [str(ffmpeg), "-y", "-v", "error", "-i", str(mp3_src)]
            has_cover = bool(cover_bytes)
            if cover_bytes:
                cover_file = stage_dir / "cover.jpg"
                cover_file.write_bytes(cover_bytes)
                ff_cmd.extend(["-i", str(cover_file), "-map", "0:a", "-map", "1:v", "-c:a", "copy", "-c:v", "mjpeg"])
                ff_cmd.extend(["-metadata:s:v", "title=Album cover", "-metadata:s:v", "comment=Cover (front)"])
            else:
                ff_cmd.extend(["-map", "0:a", "-c:a", "copy"])

            ff_cmd.extend(["-id3v2_version", "3", "-metadata", f"title={title}"])
            if artist:
                ff_cmd.extend(["-metadata", f"artist={artist}"])
            if album:
                ff_cmd.extend(["-metadata", f"album={album}"])
            if release_date:
                ff_cmd.extend(["-metadata", f"date={release_date[:4]}"])
            if track_num:
                ff_cmd.extend(["-metadata", f"track={track_num}"])
            ff_cmd.append(str(part))

            tag_proc = subprocess.run(ff_cmd, env=env, capture_output=True, timeout=60)
            if tag_proc.returncode == 0 and part.is_file():
                part.replace(destination)
            else:
                part.unlink(missing_ok=True)
                if has_cover:
                    # Fallback without cover if image format wasn't JPEG-compatible
                    shutil.copy2(mp3_src, destination)
                else:
                    shutil.copy2(mp3_src, destination)
            return destination

    def list_collection(self, url: str, limit: int) -> dict[str, Any]:
        limit = max(1, min(200, int(limit)))
        info = self.resolve_entity(url)
        tracks = info["tracks"]
        items = [
            {
                "id": t["id"],
                "title": t["title"],
                "url": t["url"],
                "author": t.get("author"),
                "duration": t.get("duration"),
                "media_type": "video",
            }
            for t in tracks[:limit]
        ]
        return {
            "title": info["title"],
            "total": len(tracks),
            "truncated": len(tracks) > limit,
            "items": items,
        }


def track_filename(artist: str | None, title: str, track_num: int | None = None) -> str:
    base = f"{artist} - {title}" if artist else title
    prefix = f"{track_num:02d}. " if track_num is not None else ""
    return sanitize_filename(f"{prefix}{base}", fallback="track") + ".mp3"


def handle_request(req: dict[str, Any], client: SpotifyClient | None = None) -> dict[str, Any]:
    method = req.get("method")
    params = req.get("params") or {}
    if client is None:
        client = SpotifyClient(proxy=params.get("proxy"), retries=params.get("retries", 2))

    if method == "list_collection":
        return client.list_collection(params["url"], params.get("limit", 50))

    if method == "inspect":
        info = client.resolve_entity(params["url"])
        if info["kind"] == "track" or not info["tracks"]:
            return {
                "title": info["title"],
                "author": info["author"],
                "extractor": "Spotify (YouTube Audio Match)",
                "duration": info["duration"],
                "upload_date": info["upload_date"],
                "description": "读取 Spotify 元数据与高清封面，通过本机 yt-dlp 匹配公开音频并使用 FFmpeg 内嵌封面与 ID3 标签。",
                "webpage_url": info["webpage_url"],
                "formats": [
                    {
                        "id": "mp3-best",
                        "ext": "mp3",
                        "tbr": 320,
                        "video": "none",
                        "audio": "mp3",
                        "note": "MP3 · 匹配公开音频 + 内嵌封面与标签",
                    }
                ],
                "selected": "mp3-best",
            }
        items = [track_filename(t.get("author"), t["title"], t["track_num"]) for t in info["tracks"]]
        return {
            "title": info["title"],
            "author": info["author"],
            "extractor": "Spotify (YouTube Audio Match)",
            "format": "mp3",
            "items": items,
            "webpage_url": info["webpage_url"],
        }

    if method == "download":
        info = client.resolve_entity(params["url"])
        out_dir = Path(params["directory"])
        out_dir.mkdir(parents=True, exist_ok=True)
        rate_limit = params.get("rate_limit")

        cover_bytes: bytes | None = None
        if info["cover_url"]:
            try:
                cover_bytes = client.fetch_bytes(info["cover_url"])
            except Exception:
                cover_bytes = None

        saved: list[str] = []
        if info["kind"] == "track" or not info["tracks"]:
            dest = unique_path(out_dir, track_filename(info["author"], info["title"]))
            saved_audio = client.download_track_audio(
                title=info["title"],
                artist=info["author"],
                album=None,
                release_date=info["release_date"],
                track_num=None,
                target_duration=info["duration"],
                cover_bytes=cover_bytes,
                destination=dest,
                rate_limit=rate_limit,
            )
            saved.append(str(saved_audio))
            if params.get("thumbnail") and cover_bytes:
                cover_path = unique_path(out_dir, dest.stem + "_cover.jpg")
                cover_path.write_bytes(cover_bytes)
                saved.append(str(cover_path))
            return {"files": saved}

        folder_name = sanitize_filename(f"{info['title']}_{info['id']}", fallback=f"spotify_{info['id']}")
        folder = unique_path(out_dir, folder_name)
        folder.mkdir(parents=True, exist_ok=True)
        errors: list[str] = []
        for tr in info["tracks"]:
            dest = unique_path(folder, track_filename(tr.get("author"), tr["title"], tr["track_num"]))
            try:
                saved_audio = client.download_track_audio(
                    title=tr["title"],
                    artist=tr.get("author"),
                    album=tr.get("album"),
                    release_date=tr.get("release_date"),
                    track_num=tr["track_num"],
                    target_duration=tr.get("duration"),
                    cover_bytes=cover_bytes,
                    destination=dest,
                    rate_limit=rate_limit,
                )
                saved.append(str(saved_audio))
            except Exception as exc:
                errors.append(f"{tr['title']}: {exc}")
        if not saved:
            raise RuntimeError(f"failed to download Spotify tracks: {'; '.join(errors[:3])}")
        if params.get("thumbnail") and cover_bytes:
            cover_path = folder / "cover.jpg"
            cover_path.write_bytes(cover_bytes)
            saved.append(str(cover_path))
        return {"files": saved}

    raise RuntimeError(f"unsupported JSON-RPC method: {method}")


def main() -> int:
    global _STREAM_PROGRESS
    _STREAM_PROGRESS = True
    raw = sys.stdin.buffer.read().decode("utf-8", errors="replace")
    req_id: Any = 1
    try:
        req = json.loads(raw)
        req_id = req.get("id", 1)
        reply = {"jsonrpc": "2.0", "id": req_id, "result": handle_request(req)}
    except Exception as exc:
        reply = {"jsonrpc": "2.0", "id": req_id, "error": {"code": -32000, "message": str(exc)}}
    sys.stdout.buffer.write((json.dumps(reply, ensure_ascii=True) + "\n").encode("utf-8"))
    sys.stdout.buffer.flush()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
