"""Yoink JSON-RPC 2.0 external plugin for Xiaohongshu (images, LivePhoto, video, account, collections).

Uses only the Python 3 standard library (optional browser cookie reading via yt_dlp if available).
"""
from __future__ import annotations

import json
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any

DESKTOP_UA = (
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
    "(KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
)
TRUSTED_COOKIE_SUFFIXES = ("xiaohongshu.com", "xhslink.com")
USER_ME_URL = "https://edith.xiaohongshu.com/api/sns/web/v2/user/me"
API_BASE = "https://edith.xiaohongshu.com"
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


def is_trusted_cookie_host(url: str) -> bool:
    host = (urllib.parse.urlparse(url).hostname or "").rstrip(".").lower()
    return any(host == suffix or host.endswith("." + suffix) for suffix in TRUSTED_COOKIE_SUFFIXES)


def load_netscape_cookies(path: Path) -> dict[str, str]:
    cookies: dict[str, str] = {}
    if not path.is_file():
        return cookies
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        clean = line.strip()
        if not clean:
            continue
        if clean.startswith("#HttpOnly_"):
            clean = clean[len("#HttpOnly_") :]
        elif clean.startswith("#"):
            continue
        cols = clean.split("\t")
        if len(cols) == 7 and cols[5]:
            cookies[cols[5]] = cols[6]
    return cookies


def load_browser_cookies(browser: str, profile: str | None) -> dict[str, str]:
    try:
        from yt_dlp.cookies import extract_cookies_from_browser  # type: ignore
    except Exception:
        return {}
    try:
        jar = extract_cookies_from_browser(browser, profile or None)
    except Exception:
        return {}
    cookies: dict[str, str] = {}
    for item in jar:
        domain = (item.domain or "").lstrip(".").lower()
        if any(domain == s or domain.endswith("." + s) for s in TRUSTED_COOKIE_SUFFIXES):
            cookies[item.name] = item.value
    return cookies


def load_auth_cookies(auth: dict[str, Any] | None) -> dict[str, str]:
    cookies: dict[str, str] = {}
    if isinstance(auth, dict):
        cookies_file = auth.get("cookies_file")
        if isinstance(cookies_file, str) and cookies_file.strip():
            cookies.update(load_netscape_cookies(Path(cookies_file)))
        elif isinstance(auth.get("browser"), str) and auth["browser"].strip():
            cookies.update(load_browser_cookies(auth["browser"].strip(), auth.get("browser_profile")))
    return cookies


def sanitize_filename(name: str, fallback: str = "xhs") -> str:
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


def normalize_https(url: str | None) -> str | None:
    if not url or not isinstance(url, str):
        return None
    u = url.strip()
    if u.startswith("https://"):
        return u
    if u.startswith("http://"):
        host = (urllib.parse.urlparse(u).hostname or "").lower()
        if host in ("127.0.0.1", "localhost"):
            return u
        return "https://" + u[len("http://") :]
    if u.startswith("//"):
        return "https:" + u
    return None


def extract_note_id(url: str) -> str | None:
    parsed = urllib.parse.urlparse(url)
    for pat in (
        r"/explore/([0-9a-fA-F]{24})",
        r"/discovery/item/([0-9a-fA-F]{24})",
        r"/user/profile/[^/]+/([0-9a-fA-F]{24})",
        r"/note/([0-9a-fA-F]{24})",
    ):
        m = re.search(pat, parsed.path)
        if m:
            return m.group(1)
    return None


def extract_user_id(url: str) -> str | None:
    m = re.search(r"/user/profile/([0-9a-fA-F]{24})", urllib.parse.urlparse(url).path)
    return m.group(1) if m else None


def sanitize_js_undefined(raw: str) -> str:
    """Replace bare JavaScript `undefined` values outside JSON strings with `null`."""
    out: list[str] = []
    i = 0
    n = len(raw)
    in_str = False
    escaped = False
    while i < n:
        ch = raw[i]
        if in_str:
            out.append(ch)
            if escaped:
                escaped = False
            elif ch == "\\":
                escaped = True
            elif ch == '"':
                in_str = False
            i += 1
            continue
        if ch == '"':
            in_str = True
            out.append(ch)
            i += 1
            continue
        if raw.startswith("undefined", i):
            prev = raw[i - 1] if i > 0 else " "
            nxt = raw[i + 9] if i + 9 < n else " "
            if not (prev.isalnum() or prev == "_") and not (nxt.isalnum() or nxt == "_"):
                out.append("null")
                i += 9
                continue
        out.append(ch)
        i += 1
    return "".join(out)


def extract_initial_state(html: str) -> dict[str, Any] | None:
    for marker in ("window.__INITIAL_STATE__=", "window.__INITIAL_STATE__ ="):
        pos = html.find(marker)
        if pos == -1:
            continue
        start = html.find("{", pos + len(marker))
        if start == -1:
            continue
        depth = 0
        in_str = False
        escaped = False
        for idx in range(start, min(len(html), start + 4_000_000)):
            ch = html[idx]
            if in_str:
                if escaped:
                    escaped = False
                elif ch == "\\":
                    escaped = True
                elif ch == '"':
                    in_str = False
            else:
                if ch == '"':
                    in_str = True
                elif ch == "{":
                    depth += 1
                elif ch == "}":
                    depth -= 1
                    if depth == 0:
                        snippet = sanitize_js_undefined(html[start : idx + 1])
                        try:
                            return json.loads(snippet)
                        except json.JSONDecodeError:
                            break
    return None


def parse_note_video_formats(note: dict[str, Any]) -> list[dict[str, Any]]:
    video = note.get("video") or {}
    media = video.get("media") or {}
    stream = media.get("stream") or {}
    formats: list[dict[str, Any]] = []
    seen: set[str] = set()

    for codec_key in ("h265", "h264", "av1"):
        for idx, rep in enumerate(stream.get(codec_key) or []):
            if not isinstance(rep, dict):
                continue
            url = normalize_https(rep.get("masterUrl"))
            if not url or url in seen:
                continue
            seen.add(url)
            backups = [b for b in (normalize_https(u) for u in (rep.get("backupUrls") or [])) if b]
            height = rep.get("height") if isinstance(rep.get("height"), int) else None
            width = rep.get("width") if isinstance(rep.get("width"), int) else None
            bitrate = rep.get("videoBitrate") or rep.get("avgBitrate")
            tbr = round(bitrate / 1000.0, 1) if isinstance(bitrate, (int, float)) and bitrate > 0 else None
            formats.append(
                {
                    "id": f"{codec_key}_{idx + 1}",
                    "ext": "mp4",
                    "width": width,
                    "height": height,
                    "fps": rep.get("fps"),
                    "tbr": tbr,
                    "video": codec_key,
                    "audio": "aac",
                    "note": rep.get("qualityType") or (f"{height}p" if height else codec_key),
                    "url": url,
                    "backup_urls": backups,
                }
            )

    origin_key = ((video.get("consumer") or {}).get("originVideoKey") or "").strip()
    if origin_key:
        origin_url = f"https://sns-video-bd.xhscdn.com/{origin_key.lstrip('/')}"
        if origin_url not in seen:
            formats.insert(
                0,
                {
                    "id": "origin",
                    "ext": "mp4",
                    "width": (video.get("capa") or {}).get("width"),
                    "height": (video.get("capa") or {}).get("height"),
                    "video": "h264",
                    "audio": "aac",
                    "note": "origin",
                    "url": origin_url,
                    "backup_urls": [],
                },
            )

    formats.sort(key=lambda f: (f.get("height") or 0, f.get("tbr") or 0), reverse=True)
    return formats


def parse_note_images(note: dict[str, Any]) -> list[dict[str, Any]]:
    assets: list[dict[str, Any]] = []
    for idx, img in enumerate(note.get("imageList") or []):
        if not isinstance(img, dict):
            continue
        urls: list[str] = []
        trace_id = (img.get("traceId") or "").strip()
        if trace_id:
            urls.append(f"https://ci.xiaohongshu.com/{trace_id}?imageView2/2/w/format/png")
        for info in img.get("infoList") or []:
            if isinstance(info, dict) and info.get("imageScene") in ("WB_DFT", "CRD_WM_WEBP", ""):
                u = normalize_https(info.get("url"))
                if u and u not in urls:
                    urls.append(u)
        for key in ("urlDefault", "urlPre", "url"):
            u = normalize_https(img.get(key))
            if u and u not in urls:
                urls.append(u)
        if urls:
            ext = Path(urllib.parse.urlparse(urls[0]).path).suffix.lstrip(".").lower() or "png"
            if ext not in {"png", "jpg", "jpeg", "webp"}:
                ext = "png"
            assets.append({"filename": f"{idx + 1:02d}.{ext}", "urls": urls})

        # LivePhoto companion video stream
        if img.get("livePhoto"):
            stream = img.get("stream") or {}
            live_urls: list[str] = []
            for key in ("h264", "h265", "av1"):
                for rep in stream.get(key) or []:
                    if isinstance(rep, dict):
                        u = normalize_https(rep.get("masterUrl"))
                        if u and u not in live_urls:
                            live_urls.append(u)
                        for b in rep.get("backupUrls") or []:
                            bu = normalize_https(b)
                            if bu and bu not in live_urls:
                                live_urls.append(bu)
            if live_urls:
                assets.append({"filename": f"{idx + 1:02d}_live.mp4", "urls": live_urls})
    return assets


def select_video_format(formats: list[dict[str, Any]], quality: str) -> dict[str, Any]:
    if not formats:
        raise RuntimeError("no downloadable video streams found")
    if quality in ("best", "original", ""):
        return formats[0]
    m = re.fullmatch(r"(\d+)p", quality.strip().lower())
    if m:
        cap = int(m.group(1))
        eligible = [f for f in formats if (f.get("height") or 0) <= cap and (f.get("height") or 0) > 0]
        if eligible:
            return eligible[0]
    return formats[0]


class SafeRedirectHandler(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        next_req = super().redirect_request(req, fp, code, msg, headers, newurl)
        if next_req is not None and not is_trusted_cookie_host(newurl):
            next_req.remove_header("Cookie")
            next_req.unredirected_hdrs.pop("Cookie", None)
        return next_req


class XiaohongshuClient:
    def __init__(
        self,
        cookies: dict[str, str] | None = None,
        proxy: str | None = None,
        retries: int = 2,
        user_me_url: str = USER_ME_URL,
        api_base: str = API_BASE,
        allow_loopback_cookies: bool = False,
    ) -> None:
        self.cookies = cookies or {}
        self.cookie_header = "; ".join(f"{k}={v}" for k, v in self.cookies.items() if k and v)
        self.retries = max(0, int(retries))
        self.user_me_url = user_me_url
        self.api_base = api_base.rstrip("/")
        self.allow_loopback_cookies = allow_loopback_cookies

        handlers: list[Any] = [SafeRedirectHandler()]
        if proxy and proxy.strip().startswith(("http://", "https://")):
            handlers.append(urllib.request.ProxyHandler({"http": proxy.strip(), "https": proxy.strip()}))
        self.opener = urllib.request.build_opener(*handlers)

    def _may_send_cookies(self, url: str) -> bool:
        if is_trusted_cookie_host(url):
            return True
        if self.allow_loopback_cookies:
            host = (urllib.parse.urlparse(url).hostname or "").lower()
            return host in ("127.0.0.1", "localhost")
        return False

    def request_bytes(
        self,
        url: str,
        headers: dict[str, str] | None = None,
        timeout: int = 25,
        send_cookies: bool = True,
    ) -> tuple[bytes, str]:
        req_headers = {
            "User-Agent": DESKTOP_UA,
            "Accept": "text/html,application/xhtml+xml,application/json,*/*;q=0.8",
            "Accept-Language": "zh-CN,zh;q=0.9",
        }
        if headers:
            req_headers.update(headers)
        if send_cookies and self.cookie_header and self._may_send_cookies(url):
            req_headers.setdefault("Cookie", self.cookie_header)
        last_err: Exception | None = None
        for attempt in range(self.retries + 1):
            try:
                req = urllib.request.Request(url, headers=req_headers, method="GET")
                with self.opener.open(req, timeout=timeout) as resp:
                    return resp.read(), resp.geturl()
            except Exception as err:
                last_err = err
                if attempt < self.retries:
                    time.sleep(0.4 * (attempt + 1))
        raise RuntimeError(f"request failed for {urllib.parse.urlparse(url).hostname}: {last_err}")

    def resolve_note(self, url: str) -> dict[str, Any]:
        raw, final_url = self.request_bytes(
            url,
            headers={"Referer": "https://www.xiaohongshu.com/"},
            send_cookies=True,
        )
        html = raw.decode("utf-8", errors="replace")
        state = extract_initial_state(html)
        if not isinstance(state, dict):
            raise RuntimeError(
                "could not read Xiaohongshu note state (bind Xiaohongshu cookies in Accounts if login-walled)"
            )
        note_map = (state.get("note") or {}).get("noteDetailMap") or {}
        note_id = extract_note_id(final_url) or extract_note_id(url)
        note: dict[str, Any] | None = None
        if note_id and isinstance(note_map.get(note_id), dict):
            note = (note_map[note_id] or {}).get("note")
        if not isinstance(note, dict):
            for entry in note_map.values():
                if isinstance(entry, dict) and isinstance(entry.get("note"), dict):
                    note = entry["note"]
                    note_id = note_id or note.get("noteId")
                    break
        if not isinstance(note, dict):
            raise RuntimeError("Xiaohongshu note detail unavailable (note may require xsec_token or login cookies)")

        note_id = str(note.get("noteId") or note_id or "note")
        title = (note.get("title") or "").strip() or (note.get("desc") or "").strip().splitlines()[0][:80] or f"XHS {note_id}"
        user = note.get("user") or {}
        interact = note.get("interactInfo") or {}
        formats = parse_note_video_formats(note)
        images = parse_note_images(note)
        is_video = note.get("type") == "video" and bool(formats)

        if is_video:
            cover = images[0]["urls"][0] if images else None
            duration = ((note.get("video") or {}).get("capa") or {}).get("duration")
            return {
                "kind": "video",
                "note_id": note_id,
                "title": title,
                "description": (note.get("desc") or "").strip() or None,
                "author": user.get("nickname"),
                "extractor": "小红书",
                "duration": duration,
                "like_count": interact.get("likedCount"),
                "webpage_url": final_url,
                "cover_url": cover,
                "formats": formats,
                "selected": formats[0]["id"],
            }

        if not images:
            raise RuntimeError("Xiaohongshu note returned no downloadable images or video streams")

        return {
            "kind": "gallery",
            "note_id": note_id,
            "title": title,
            "description": (note.get("desc") or "").strip() or None,
            "author": user.get("nickname"),
            "extractor": "小红书图文",
            "format": "original",
            "items": [a["filename"] for a in images],
            "assets": images,
            "webpage_url": final_url,
        }

    def download_file(
        self,
        urls: list[str],
        destination: Path,
        referer: str,
        rate_limit: int | None = None,
    ) -> Path:
        last_err: Exception | None = None
        for candidate in urls:
            for attempt in range(self.retries + 1):
                part = destination.with_suffix(destination.suffix + ".part")
                try:
                    req = urllib.request.Request(
                        candidate,
                        headers={"User-Agent": DESKTOP_UA, "Referer": referer},
                    )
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
                    part.replace(destination)
                    return destination
                except Exception as err:
                    last_err = err
                    part.unlink(missing_ok=True)
                    if attempt < self.retries:
                        time.sleep(0.5 * (attempt + 1))
        raise RuntimeError(f"failed to download Xiaohongshu media: {last_err}")

    def verify_account(self) -> dict[str, Any]:
        if not self.cookies:
            raise RuntimeError("Xiaohongshu cookies are empty; paste web cookies or select a browser")
        raw, _ = self.request_bytes(
            self.user_me_url,
            headers={"Referer": "https://www.xiaohongshu.com/", "Accept": "application/json"},
            send_cookies=True,
        )
        data = json.loads(raw.decode("utf-8", errors="replace"))
        user = data.get("data") if isinstance(data, dict) else None
        if not isinstance(user, dict) or user.get("guest") is True or not user.get("user_id"):
            raise RuntimeError("Xiaohongshu cookies appear expired or guest session")
        return {
            "label": str(user.get("nickname") or user.get("red_id") or user["user_id"]).strip(),
            "handle": str(user["user_id"]).strip(),
            "avatar_url": normalize_https(user.get("imageb") or user.get("images")),
            "avatar_referer": "https://www.xiaohongshu.com/",
            "folders": [],
        }

    def list_collection(self, url: str, limit: int) -> dict[str, Any]:
        limit = max(1, min(200, int(limit)))
        parsed = urllib.parse.urlparse(url)
        qs = urllib.parse.parse_qs(parsed.query)
        tab = (qs.get("tab") or ["posted"])[0].lower()
        uid = extract_user_id(url)

        items: list[dict[str, Any]] = []
        seen: set[str] = set()
        title = {"collect": "小红书 · 我的收藏", "like": "小红书 · 我的点赞"}.get(tab, "小红书 · 主页笔记")

        # Try web API when UID is available
        api_map = {
            "collect": f"{self.api_base}/api/sns/web/v2/note/collect/page",
            "like": f"{self.api_base}/api/sns/web/v1/note/like/page",
            "posted": f"{self.api_base}/api/sns/web/v1/user_posted",
        }
        if uid and tab in api_map:
            cursor = ""
            for _ in range(10):
                q = urllib.parse.urlencode({"num": 30, "cursor": cursor, "user_id": uid})
                try:
                    raw, _ = self.request_bytes(
                        f"{api_map[tab]}?{q}",
                        headers={"Referer": "https://www.xiaohongshu.com/", "Accept": "application/json"},
                        send_cookies=True,
                    )
                    payload = json.loads(raw.decode("utf-8", errors="replace"))
                    data = payload.get("data") if isinstance(payload, dict) else None
                except Exception:
                    data = None
                if not isinstance(data, dict):
                    break
                notes = data.get("notes") or []
                if not notes:
                    break
                for note in notes:
                    nid = str(note.get("note_id") or note.get("id") or "").strip()
                    if not nid or nid in seen:
                        continue
                    seen.add(nid)
                    xsec = (note.get("xsec_token") or "").strip()
                    item_url = f"https://www.xiaohongshu.com/explore/{nid}"
                    if xsec:
                        item_url += f"?xsec_token={urllib.parse.quote(xsec)}&xsec_source=pc_user"
                    note_title = (note.get("display_title") or note.get("title") or "").strip() or f"XHS {nid}"
                    author = (note.get("user") or {}).get("nickname")
                    is_video = note.get("type") == "video"
                    items.append(
                        {
                            "id": nid,
                            "title": note_title,
                            "url": item_url,
                            "author": author,
                            "media_type": "video" if is_video else "gallery",
                        }
                    )
                    if len(items) >= limit:
                        break
                if len(items) >= limit or not data.get("has_more"):
                    break
                next_cursor = str(data.get("cursor") or "")
                if not next_cursor or next_cursor == cursor:
                    break
                cursor = next_cursor

        # Fallback to profile page SSR state when API returned nothing
        if not items:
            raw, _ = self.request_bytes(url, headers={"Referer": "https://www.xiaohongshu.com/"}, send_cookies=True)
            state = extract_initial_state(raw.decode("utf-8", errors="replace")) or {}
            user_state = state.get("user") or {}
            buckets = user_state.get("notes") or []
            tab_idx = {"posted": 0, "collect": 1, "like": 2}.get(tab, 0)
            chosen = buckets[tab_idx] if isinstance(buckets, list) and len(buckets) > tab_idx else []
            for entry in chosen if isinstance(chosen, list) else []:
                card = entry.get("noteCard") if isinstance(entry, dict) else None
                if not isinstance(card, dict):
                    continue
                nid = str(entry.get("id") or card.get("noteId") or "").strip()
                if not nid or nid in seen:
                    continue
                seen.add(nid)
                xsec = (entry.get("xsecToken") or "").strip()
                item_url = f"https://www.xiaohongshu.com/explore/{nid}"
                if xsec:
                    item_url += f"?xsec_token={urllib.parse.quote(xsec)}&xsec_source=pc_user"
                items.append(
                    {
                        "id": nid,
                        "title": (card.get("displayTitle") or "").strip() or f"XHS {nid}",
                        "url": item_url,
                        "author": (card.get("user") or {}).get("nickname"),
                        "media_type": "video" if card.get("type") == "video" else "gallery",
                    }
                )
                if len(items) >= limit:
                    break

        return {"title": title, "total": len(items), "truncated": len(items) >= limit, "items": items}


def handle_request(req: dict[str, Any], client: XiaohongshuClient | None = None) -> dict[str, Any]:
    method = req.get("method")
    params = req.get("params") or {}
    if client is None:
        client = XiaohongshuClient(
            cookies=load_auth_cookies(params.get("auth")),
            proxy=params.get("proxy"),
            retries=params.get("retries", 2),
        )

    if method == "verify_account":
        return client.verify_account()

    if method == "list_collection":
        return client.list_collection(params["url"], params.get("limit", 50))

    if method == "inspect":
        work = client.resolve_note(params["url"])
        if work["kind"] == "video":
            public_formats = [{k: v for k, v in f.items() if k not in ("url", "backup_urls")} for f in work["formats"]]
            return {
                "title": work["title"],
                "author": work["author"],
                "extractor": work["extractor"],
                "description": work["description"],
                "duration": work["duration"],
                "like_count": work["like_count"],
                "webpage_url": work["webpage_url"],
                "formats": public_formats,
                "selected": work["selected"],
            }
        return {
            "title": work["title"],
            "author": work["author"],
            "extractor": work["extractor"],
            "description": work["description"],
            "format": "original",
            "items": work["items"],
            "webpage_url": work["webpage_url"],
        }

    if method == "download":
        work = client.resolve_note(params["url"])
        out_dir = Path(params["directory"])
        out_dir.mkdir(parents=True, exist_ok=True)
        rate_limit = params.get("rate_limit")
        safe_title = sanitize_filename(work["title"], fallback=f"xhs_{work['note_id']}")
        saved_files: list[str] = []

        if work["kind"] == "gallery":
            folder = unique_path(out_dir, f"{safe_title}_{work['note_id']}")
            folder.mkdir(parents=True, exist_ok=True)
            for asset in work["assets"]:
                dest = unique_path(folder, asset["filename"])
                saved = client.download_file(asset["urls"], dest, work["webpage_url"], rate_limit)
                saved_files.append(str(saved))
            return {"files": saved_files}

        chosen = select_video_format(work["formats"], params.get("quality") or "best")
        dest = unique_path(out_dir, f"{safe_title}_{work['note_id']}.mp4")
        saved = client.download_file(
            [chosen["url"], *chosen.get("backup_urls", [])],
            dest,
            work["webpage_url"],
            rate_limit,
        )
        saved_files.append(str(saved))
        if params.get("thumbnail") and work.get("cover_url"):
            cover_dest = unique_path(out_dir, f"{safe_title}_{work['note_id']}_cover.png")
            try:
                saved_files.append(
                    str(client.download_file([work["cover_url"]], cover_dest, work["webpage_url"], rate_limit))
                )
            except Exception:
                pass
        return {"files": saved_files}

    raise RuntimeError(f"unsupported JSON-RPC method: {method}")


def main() -> int:
    global _STREAM_PROGRESS
    _STREAM_PROGRESS = True
    raw = sys.stdin.buffer.read().decode("utf-8", errors="replace")
    req_id: Any = 1
    try:
        req = json.loads(raw)
        req_id = req.get("id", 1)
        result = handle_request(req)
        reply = {"jsonrpc": "2.0", "id": req_id, "result": result}
    except Exception as exc:
        reply = {"jsonrpc": "2.0", "id": req_id, "error": {"code": -32000, "message": str(exc)}}
    sys.stdout.buffer.write((json.dumps(reply, ensure_ascii=True) + "\n").encode("utf-8"))
    sys.stdout.buffer.flush()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
