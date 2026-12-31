"""Yoink JSON-RPC 2.0 external plugin for Douyin (watermark-free video, image notes, account, collections).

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
MOBILE_UA = (
    "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 "
    "(KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1"
)
TRUSTED_COOKIE_SUFFIXES = ("douyin.com", "iesdouyin.com")
SHARE_BASE = "https://www.iesdouyin.com"
WEB_BASE = "https://www.douyin.com"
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


def sanitize_filename(name: str, fallback: str = "douyin") -> str:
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


def strip_watermark_url(url: str) -> str:
    return url.replace("/playwm/", "/play/")


def extract_aweme_id(url: str) -> str | None:
    parsed = urllib.parse.urlparse(url)
    qs = urllib.parse.parse_qs(parsed.query)
    for key in ("modal_id", "aweme_id", "item_ids"):
        vals = qs.get(key)
        if vals and vals[0].strip().isdigit():
            return vals[0].strip()
    for pat in (
        r"/(?:video|note|slides)/(\d{10,25})",
        r"/share/(?:video|note|slides)/(\d{10,25})",
    ):
        m = re.search(pat, parsed.path)
        if m:
            return m.group(1)
    return None


def extract_sec_uid(url: str) -> str | None:
    m = re.search(r"/user/([A-Za-z0-9_-]{8,})", urllib.parse.urlparse(url).path)
    if m and m.group(1) != "self":
        return m.group(1)
    return None


def extract_router_data(html: str) -> dict[str, Any] | None:
    for marker in ("window._ROUTER_DATA =", "window._ROUTER_DATA="):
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
                        try:
                            return json.loads(html[start : idx + 1])
                        except json.JSONDecodeError:
                            break
    return None


def find_item_in_router_data(router: dict[str, Any]) -> dict[str, Any] | None:
    loader = router.get("loaderData")
    if not isinstance(loader, dict):
        return None
    for page in loader.values():
        if not isinstance(page, dict):
            continue
        res = page.get("videoInfoRes") or page.get("noteInfoRes")
        if isinstance(res, dict):
            items = res.get("item_list") or []
            if items and isinstance(items[0], dict):
                return items[0]
    return None


def parse_douyin_video_formats(video: dict[str, Any]) -> list[dict[str, Any]]:
    formats: list[dict[str, Any]] = []
    seen: set[str] = set()

    for idx, br in enumerate(video.get("bit_rate") or []):
        if not isinstance(br, dict):
            continue
        play_addr = br.get("play_addr") or {}
        raw_urls = [strip_watermark_url(u) for u in (play_addr.get("url_list") or []) if isinstance(u, str) and u.startswith(("http://", "https://"))]
        if not raw_urls or raw_urls[0] in seen:
            continue
        seen.add(raw_urls[0])
        height = play_addr.get("height") or video.get("height")
        width = play_addr.get("width") or video.get("width")
        bitrate = br.get("bit_rate")
        tbr = round(bitrate / 1000.0, 1) if isinstance(bitrate, (int, float)) and bitrate > 0 else None
        formats.append(
            {
                "id": str(br.get("gear_name") or f"dy_{idx + 1}"),
                "ext": "mp4",
                "width": width if isinstance(width, int) else None,
                "height": height if isinstance(height, int) else None,
                "fps": br.get("FPS"),
                "tbr": tbr,
                "bytes": play_addr.get("data_size") if isinstance(play_addr.get("data_size"), int) else None,
                "video": "h265" if br.get("is_h265") else "h264",
                "audio": "aac",
                "note": br.get("gear_name") or (f"{height}p" if height else "mp4"),
                "url": raw_urls[0],
                "backup_urls": raw_urls[1:],
            }
        )

    play_addr = video.get("play_addr") or {}
    raw_urls = [strip_watermark_url(u) for u in (play_addr.get("url_list") or []) if isinstance(u, str) and u.startswith(("http://", "https://"))]
    if raw_urls and raw_urls[0] not in seen:
        seen.add(raw_urls[0])
        formats.append(
            {
                "id": "play_nowm",
                "ext": "mp4",
                "width": play_addr.get("width") or video.get("width"),
                "height": play_addr.get("height") or video.get("height"),
                "video": "h264",
                "audio": "aac",
                "note": "无水印",
                "url": raw_urls[0],
                "backup_urls": raw_urls[1:],
            }
        )

    formats.sort(key=lambda f: (f.get("height") or 0, f.get("tbr") or 0), reverse=True)
    return formats


def parse_douyin_images(item: dict[str, Any]) -> list[dict[str, Any]]:
    assets: list[dict[str, Any]] = []
    for idx, img in enumerate(item.get("images") or []):
        if not isinstance(img, dict):
            continue
        urls = [
            u
            for u in (normalize_https(x) for x in (img.get("url_list") or []))
            if u
        ]
        # Prefer non-webp jpeg/png mirror if present
        non_webp = [u for u in urls if not urllib.parse.urlparse(u).path.lower().endswith(".webp")]
        ordered = non_webp + [u for u in urls if u not in non_webp]
        if ordered:
            ext = Path(urllib.parse.urlparse(ordered[0]).path).suffix.lstrip(".").lower() or "jpg"
            if ext not in {"jpg", "jpeg", "png", "webp"}:
                ext = "jpg"
            assets.append({"filename": f"{idx + 1:02d}.{ext}", "urls": ordered})
        # Live photo companion video
        live_vid = img.get("video")
        if isinstance(live_vid, dict):
            live_urls = [
                strip_watermark_url(u)
                for u in ((live_vid.get("play_addr") or {}).get("url_list") or [])
                if isinstance(u, str) and u.startswith(("http://", "https://"))
            ]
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


class DouyinClient:
    def __init__(
        self,
        cookies: dict[str, str] | None = None,
        proxy: str | None = None,
        retries: int = 2,
        share_base: str = SHARE_BASE,
        web_base: str = WEB_BASE,
        allow_loopback_cookies: bool = False,
    ) -> None:
        self.cookies = cookies or {}
        self.cookie_header = "; ".join(f"{k}={v}" for k, v in self.cookies.items() if k and v)
        self.retries = max(0, int(retries))
        self.share_base = share_base.rstrip("/")
        self.web_base = web_base.rstrip("/")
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
        req_headers = {"User-Agent": MOBILE_UA, "Accept": "*/*"}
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
        raise RuntimeError(f"Douyin request failed: {last_err}")

    def resolve_aweme_id(self, url: str) -> str:
        aid = extract_aweme_id(url)
        if aid:
            return aid
        req_headers = {"User-Agent": MOBILE_UA}
        if self.cookie_header and self._may_send_cookies(url):
            req_headers["Cookie"] = self.cookie_header
        try:
            req = urllib.request.Request(url, headers=req_headers, method="GET")
            with self.opener.open(req, timeout=20) as resp:
                final_url = resp.geturl()
        except urllib.error.HTTPError as err:
            final_url = err.geturl() or url
        aid = extract_aweme_id(final_url)
        if not aid:
            raise RuntimeError("could not extract Douyin aweme_id from URL")
        return aid

    def resolve_work(self, url: str) -> dict[str, Any]:
        aweme_id = self.resolve_aweme_id(url)
        canonical = f"https://www.douyin.com/video/{aweme_id}"
        item: dict[str, Any] | None = None

        # 1. Mobile share page SSR (_ROUTER_DATA) works without web JS signatures
        for kind_path in ("video", "note"):
            try:
                raw, _ = self.request_bytes(
                    f"{self.share_base}/share/{kind_path}/{aweme_id}/",
                    headers={"User-Agent": MOBILE_UA, "Accept": "text/html,*/*"},
                    send_cookies=False,
                )
                router = extract_router_data(raw.decode("utf-8", errors="replace"))
                if router:
                    item = find_item_in_router_data(router)
                    if item:
                        break
            except Exception:
                continue

        # 2. Authenticated PC Web detail API fallback
        if item is None and self.cookie_header:
            try:
                raw, _ = self.request_bytes(
                    f"{self.web_base}/aweme/v1/web/aweme/detail/?aweme_id={aweme_id}&device_platform=webapp&aid=6383",
                    headers={"User-Agent": DESKTOP_UA, "Referer": canonical, "Accept": "application/json"},
                    send_cookies=True,
                )
                data = json.loads(raw.decode("utf-8", errors="replace"))
                if isinstance(data.get("aweme_detail"), dict):
                    item = data["aweme_detail"]
            except Exception:
                item = None

        if not isinstance(item, dict):
            raise RuntimeError("Douyin work detail unavailable (bind Douyin cookies in Accounts if rate-limited)")

        title = ((item.get("desc") or "").strip().splitlines()[0][:80] if item.get("desc") else "") or f"Douyin {aweme_id}"
        author = (item.get("author") or {}).get("nickname")
        stats = item.get("statistics") or {}
        images = parse_douyin_images(item)
        music_urls = [
            u
            for u in (normalize_https(x) for x in (((item.get("music") or {}).get("play_url") or {}).get("url_list") or []))
            if u
        ]

        if images:
            return {
                "kind": "gallery",
                "aweme_id": aweme_id,
                "title": title,
                "description": (item.get("desc") or "").strip() or None,
                "author": author,
                "extractor": "抖音图文",
                "format": "original",
                "items": [a["filename"] for a in images],
                "assets": images,
                "music_urls": music_urls,
                "webpage_url": f"https://www.douyin.com/note/{aweme_id}",
            }

        video = item.get("video") or {}
        formats = parse_douyin_video_formats(video)
        if not formats:
            raise RuntimeError("Douyin work returned no playable video streams")
        dur_raw = video.get("duration") or item.get("duration")
        duration = round(dur_raw / 1000.0, 2) if isinstance(dur_raw, (int, float)) and dur_raw > 1000 else dur_raw
        covers = ((video.get("origin_cover") or video.get("cover") or {}).get("url_list") or [])
        cover_url = normalize_https(covers[0]) if covers else None
        return {
            "kind": "video",
            "aweme_id": aweme_id,
            "title": title,
            "description": (item.get("desc") or "").strip() or None,
            "author": author,
            "extractor": "抖音",
            "duration": duration,
            "like_count": stats.get("digg_count"),
            "view_count": stats.get("play_count"),
            "cover_url": cover_url,
            "webpage_url": canonical,
            "formats": formats,
            "selected": formats[0]["id"],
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
                        headers={"User-Agent": MOBILE_UA, "Referer": referer},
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
        raise RuntimeError(f"failed to download Douyin media: {last_err}")

    def verify_account(self) -> dict[str, Any]:
        if not self.cookies:
            raise RuntimeError("Douyin cookies are empty; paste web cookies or select a browser")
        raw, _ = self.request_bytes(
            f"{self.web_base}/aweme/v1/web/user/profile/self/?device_platform=webapp&aid=6383",
            headers={"User-Agent": DESKTOP_UA, "Referer": "https://www.douyin.com/", "Accept": "application/json"},
            send_cookies=True,
        )
        data = json.loads(raw.decode("utf-8", errors="replace"))
        user = data.get("user") if isinstance(data, dict) else None
        if not isinstance(user, dict) or not user.get("nickname"):
            raise RuntimeError("Douyin cookies appear expired or blocked by web risk control")
        avatars = ((user.get("avatar_larger") or user.get("avatar_medium") or user.get("avatar_thumb") or {}).get("url_list") or [])
        return {
            "label": str(user["nickname"]).strip(),
            "handle": str(user.get("sec_uid") or user.get("unique_id") or user.get("uid") or "").strip(),
            "avatar_url": normalize_https(avatars[0]) if avatars else None,
            "avatar_referer": "https://www.douyin.com/",
            "folders": [],
        }

    def list_collection(self, url: str, limit: int) -> dict[str, Any]:
        limit = max(1, min(200, int(limit)))
        parsed = urllib.parse.urlparse(url)
        qs = urllib.parse.parse_qs(parsed.query)
        tab = (qs.get("showTab") or [""])[0].lower()
        sec_uid = extract_sec_uid(url)

        if tab == "like":
            title = "抖音 · 我的喜欢"
            base_ep = f"{self.web_base}/aweme/v1/web/aweme/favorite/"
        elif tab == "favorite_collection":
            title = "抖音 · 我的收藏"
            base_ep = f"{self.web_base}/aweme/v1/web/aweme/listcollection/"
        else:
            if not sec_uid:
                raise RuntimeError("Douyin profile URL requires sec_uid (e.g. https://www.douyin.com/user/<sec_uid>)")
            title = f"抖音 · {sec_uid[:12]}"
            base_ep = f"{self.web_base}/aweme/v1/web/aweme/post/"

        items: list[dict[str, Any]] = []
        seen: set[str] = set()
        cursor = "0"
        for _ in range(10):
            params: dict[str, Any] = {"device_platform": "webapp", "aid": "6383", "count": 20, "max_cursor": cursor}
            if sec_uid:
                params["sec_user_id"] = sec_uid
            raw, _ = self.request_bytes(
                f"{base_ep}?{urllib.parse.urlencode(params)}",
                headers={"User-Agent": DESKTOP_UA, "Referer": "https://www.douyin.com/", "Accept": "application/json"},
                send_cookies=True,
            )
            payload = json.loads(raw.decode("utf-8", errors="replace"))
            awemes = payload.get("aweme_list") or []
            if not awemes:
                break
            for entry in awemes:
                aid = str(entry.get("aweme_id") or "").strip()
                if not aid or aid in seen:
                    continue
                seen.add(aid)
                is_img = bool(entry.get("images"))
                desc = (entry.get("desc") or "").strip()
                item_title = (desc.splitlines()[0][:80] if desc else "") or f"Douyin {aid}"
                dur_raw = entry.get("duration")
                duration = round(dur_raw / 1000.0, 2) if isinstance(dur_raw, (int, float)) and dur_raw > 1000 else dur_raw
                items.append(
                    {
                        "id": aid,
                        "title": item_title,
                        "url": f"https://www.douyin.com/{'note' if is_img else 'video'}/{aid}",
                        "author": (entry.get("author") or {}).get("nickname"),
                        "duration": None if is_img else duration,
                        "media_type": "gallery" if is_img else "video",
                    }
                )
                if len(items) >= limit:
                    break
            if len(items) >= limit or not payload.get("has_more"):
                break
            next_cursor = str(payload.get("max_cursor") or payload.get("cursor") or "")
            if not next_cursor or next_cursor == cursor:
                break
            cursor = next_cursor

        if not items:
            raise RuntimeError(
                "Douyin returned no collection items (ensure valid login cookies are bound; web lists may require fresh session)"
            )
        return {"title": title, "total": len(items), "truncated": len(items) >= limit, "items": items}


def handle_request(req: dict[str, Any], client: DouyinClient | None = None) -> dict[str, Any]:
    method = req.get("method")
    params = req.get("params") or {}
    if client is None:
        client = DouyinClient(
            cookies=load_auth_cookies(params.get("auth")),
            proxy=params.get("proxy"),
            retries=params.get("retries", 2),
        )

    if method == "verify_account":
        return client.verify_account()

    if method == "list_collection":
        return client.list_collection(params["url"], params.get("limit", 50))

    if method == "inspect":
        work = client.resolve_work(params["url"])
        if work["kind"] == "video":
            public_formats = [{k: v for k, v in f.items() if k not in ("url", "backup_urls")} for f in work["formats"]]
            return {
                "title": work["title"],
                "author": work["author"],
                "extractor": work["extractor"],
                "description": work.get("description"),
                "duration": work.get("duration"),
                "view_count": work.get("view_count"),
                "like_count": work.get("like_count"),
                "webpage_url": work["webpage_url"],
                "formats": public_formats,
                "selected": work["selected"],
            }
        return {
            "title": work["title"],
            "author": work["author"],
            "extractor": work["extractor"],
            "description": work.get("description"),
            "format": "original",
            "items": work["items"],
            "webpage_url": work["webpage_url"],
        }

    if method == "download":
        work = client.resolve_work(params["url"])
        out_dir = Path(params["directory"])
        out_dir.mkdir(parents=True, exist_ok=True)
        rate_limit = params.get("rate_limit")
        safe_title = sanitize_filename(work["title"], fallback=f"douyin_{work['aweme_id']}")
        saved_files: list[str] = []

        if work["kind"] == "gallery":
            folder = unique_path(out_dir, f"{safe_title}_{work['aweme_id']}")
            folder.mkdir(parents=True, exist_ok=True)
            for asset in work["assets"]:
                dest = unique_path(folder, asset["filename"])
                saved_files.append(str(client.download_file(asset["urls"], dest, "https://www.douyin.com/", rate_limit)))
            if params.get("audio_only") and work.get("music_urls"):
                dest = unique_path(folder, f"{safe_title}.mp3")
                saved_files.append(str(client.download_file(work["music_urls"], dest, "https://www.douyin.com/", rate_limit)))
            return {"files": saved_files}

        chosen = select_video_format(work["formats"], params.get("quality") or "best")
        dest = unique_path(out_dir, f"{safe_title}_{work['aweme_id']}.mp4")
        saved_files.append(
            str(
                client.download_file(
                    [chosen["url"], *chosen.get("backup_urls", [])],
                    dest,
                    "https://www.douyin.com/",
                    rate_limit,
                )
            )
        )
        if params.get("thumbnail") and work.get("cover_url"):
            cover_dest = unique_path(out_dir, f"{safe_title}_{work['aweme_id']}_cover.jpg")
            try:
                saved_files.append(str(client.download_file([work["cover_url"]], cover_dest, "https://www.douyin.com/", rate_limit)))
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
