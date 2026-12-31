"""Yoink JSON-RPC 2.0 external plugin for WeChat articles, Zhihu posts, and generic webpage media extraction."""
from __future__ import annotations

import html as html_lib
import json
import re
import sys
import time
import urllib.parse
import urllib.request
from html.parser import HTMLParser
from pathlib import Path
from typing import Any

DESKTOP_UA = (
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
    "(KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
)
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


def sanitize_filename(name: str, fallback: str = "article") -> str:
    cleaned = re.sub(r'[<>:"/\\|?*\x00-\x1f\r\n]+', "_", (name or "").strip())
    cleaned = re.sub(r"\s+", " ", cleaned).strip(" .")
    cleaned = cleaned[:80].strip(" .")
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


def guess_ext(url: str, default: str = "jpg") -> str:
    parsed = urllib.parse.urlparse(url)
    qs = urllib.parse.parse_qs(parsed.query)
    wx_fmt = (qs.get("wx_fmt") or [""])[0].lower()
    if wx_fmt in {"jpeg", "jpg", "png", "gif", "webp"}:
        return "jpg" if wx_fmt == "jpeg" else wx_fmt
    ext = Path(parsed.path).suffix.lstrip(".").lower()
    if ext in {"jpg", "jpeg", "png", "gif", "webp", "mp4", "webm", "mp3", "m4a", "ogg"}:
        return "jpg" if ext == "jpeg" else ext
    return default


class MediaHTMLParser(HTMLParser):
    def __init__(self, base_url: str) -> None:
        super().__init__()
        self.base_url = base_url
        self.in_title = False
        self.title_chunks: list[str] = []
        self.og_title: str | None = None
        self.og_image: str | None = None
        self.author: str | None = None
        self.media: list[tuple[str, str]] = []  # (url, default_ext)
        self._seen: set[str] = set()

    def _add(self, raw_url: str | None, default_ext: str) -> None:
        if not raw_url:
            return
        u = html_lib.unescape(raw_url.strip())
        if not u or u.startswith(("data:", "javascript:", "blob:", "#")):
            return
        full = urllib.parse.urljoin(self.base_url, u)
        if not full.startswith(("http://", "https://")):
            return
        path_lower = urllib.parse.urlparse(full).path.lower()
        if path_lower.endswith((".svg", ".ico")):
            return
        if full not in self._seen:
            self._seen.add(full)
            self.media.append((full, default_ext))

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        attr = {k.lower(): (v or "") for k, v in attrs}
        t = tag.lower()
        if t == "title":
            self.in_title = True
        elif t == "meta":
            key = (attr.get("property") or attr.get("name") or "").lower()
            content = attr.get("content", "").strip()
            if key == "og:title" and content:
                self.og_title = html_lib.unescape(content)
            elif key in ("og:image", "twitter:image") and content and not self.og_image:
                self.og_image = html_lib.unescape(content)
            elif key in ("author", "og:article:author") and content and not self.author:
                self.author = html_lib.unescape(content)
            elif key in ("og:video", "og:video:secure_url") and content:
                self._add(content, "mp4")
            elif key == "og:audio" and content:
                self._add(content, "mp3")
        elif t == "img":
            # Prefer lazy-loaded original URLs (WeChat data-src, Zhihu data-original / data-actualsrc)
            src = (
                attr.get("data-original")
                or attr.get("data-actualsrc")
                or attr.get("data-src")
                or attr.get("src")
            )
            if not src and attr.get("srcset"):
                parts = [p.strip().split(" ")[0] for p in attr["srcset"].split(",") if p.strip()]
                src = parts[-1] if parts else None
            # Skip tiny 1x1 tracking pixels when width/height explicitly 1
            if attr.get("width") in ("1", "0") or attr.get("height") in ("1", "0"):
                return
            self._add(src, "jpg")
        elif t == "video":
            self._add(attr.get("src") or attr.get("data-src"), "mp4")
        elif t == "audio":
            self._add(attr.get("src") or attr.get("data-src"), "mp3")
        elif t == "source":
            mime = attr.get("type", "").lower()
            ext = "mp3" if mime.startswith("audio/") else "mp4"
            self._add(attr.get("src"), ext)

    def handle_endtag(self, tag: str) -> None:
        if tag.lower() == "title":
            self.in_title = False

    def handle_data(self, data: str) -> None:
        if self.in_title:
            self.title_chunks.append(data)


class WebMediaClient:
    def __init__(self, proxy: str | None = None, retries: int = 2) -> None:
        self.retries = max(0, int(retries))
        handlers: list[Any] = []
        if proxy and proxy.strip().startswith(("http://", "https://")):
            handlers.append(urllib.request.ProxyHandler({"http": proxy.strip(), "https": proxy.strip()}))
        self.opener = urllib.request.build_opener(*handlers)

    def fetch_page(self, url: str) -> tuple[str, str]:
        last_err: Exception | None = None
        for attempt in range(self.retries + 1):
            try:
                req = urllib.request.Request(
                    url,
                    headers={
                        "User-Agent": DESKTOP_UA,
                        "Accept": "text/html,application/xhtml+xml,*/*;q=0.8",
                        "Accept-Language": "zh-CN,zh;q=0.9,en;q=0.8",
                    },
                )
                with self.opener.open(req, timeout=25) as resp:
                    return resp.read().decode("utf-8", errors="replace"), resp.geturl()
            except Exception as err:
                last_err = err
                if attempt < self.retries:
                    time.sleep(0.4 * (attempt + 1))
        raise RuntimeError(f"failed to fetch webpage: {last_err}")

    def resolve_page(self, url: str) -> dict[str, Any]:
        html, final_url = self.fetch_page(url)
        parser = MediaHTMLParser(final_url)
        parser.feed(html)

        host = (urllib.parse.urlparse(final_url).hostname or "").lower()
        author = parser.author
        if "weixin.qq.com" in host:
            extractor = "微信公众号"
            if not author:
                m = re.search(r'var\s+nickname\s*=\s*htmlDecode\("([^"]+)"\)', html)
                if m:
                    author = html_lib.unescape(m.group(1).strip())
        elif "zhihu.com" in host:
            extractor = "知乎图文"
        else:
            extractor = "网页媒体嗅探"

        title = parser.og_title or "".join(parser.title_chunks).strip() or host or "webpage"
        if not parser.media and parser.og_image:
            parser._add(parser.og_image, "jpg")
        if not parser.media:
            raise RuntimeError("no downloadable images, videos, or audio found on this page")

        assets = [
            {"filename": f"{idx + 1:02d}.{guess_ext(u, ext)}", "url": u}
            for idx, (u, ext) in enumerate(parser.media)
        ]
        return {
            "title": title,
            "author": author,
            "extractor": extractor,
            "format": "original",
            "items": [a["filename"] for a in assets],
            "assets": assets,
            "webpage_url": final_url,
        }

    def download_file(self, url: str, dest: Path, referer: str, rate_limit: int | None = None) -> Path:
        last_err: Exception | None = None
        for attempt in range(self.retries + 1):
            part = dest.with_suffix(dest.suffix + ".part")
            try:
                req = urllib.request.Request(url, headers={"User-Agent": DESKTOP_UA, "Referer": referer})
                transferred = 0
                started = time.monotonic()
                last_emit = 0.0
                with self.opener.open(req, timeout=45) as resp, part.open("wb") as out:
                    raw_len = resp.headers.get("Content-Length")
                    total = int(raw_len) if raw_len and raw_len.isdigit() else None
                    emit_progress(0, total)
                    while True:
                        chunk = resp.read(65536)
                        if not chunk:
                            break
                        out.write(chunk)
                        transferred += len(chunk)
                        now = time.monotonic()
                        if now - last_emit >= 0.12:
                            emit_progress(transferred, total)
                            last_emit = now
                        if rate_limit and rate_limit > 0:
                            expected = transferred / float(rate_limit)
                            elapsed = time.monotonic() - started
                            if expected > elapsed:
                                time.sleep(expected - elapsed)
                    emit_progress(transferred, total or transferred)
                part.replace(dest)
                return dest
            except Exception as err:
                last_err = err
                part.unlink(missing_ok=True)
                if attempt < self.retries:
                    time.sleep(0.5 * (attempt + 1))
        raise RuntimeError(f"failed to download media {url}: {last_err}")


def handle_request(req: dict[str, Any], client: WebMediaClient | None = None) -> dict[str, Any]:
    method = req.get("method")
    params = req.get("params") or {}
    if client is None:
        client = WebMediaClient(proxy=params.get("proxy"), retries=params.get("retries", 2))
    if method == "inspect":
        info = client.resolve_page(params["url"])
        return {
            "title": info["title"],
            "author": info["author"],
            "extractor": info["extractor"],
            "format": "original",
            "items": info["items"],
            "webpage_url": info["webpage_url"],
        }
    if method == "download":
        info = client.resolve_page(params["url"])
        out_dir = Path(params["directory"])
        safe = sanitize_filename(info["title"], fallback="web_media")
        folder = unique_path(out_dir, safe)
        folder.mkdir(parents=True, exist_ok=True)
        rate_limit = params.get("rate_limit")
        saved = []
        for asset in info["assets"]:
            dest = unique_path(folder, asset["filename"])
            saved.append(str(client.download_file(asset["url"], dest, info["webpage_url"], rate_limit)))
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
