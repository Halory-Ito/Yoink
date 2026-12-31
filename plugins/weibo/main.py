"""Yoink JSON-RPC 2.0 external plugin for Weibo (original photos, LivePhoto, video, account, collections).

Uses only the Python 3 standard library (optional browser cookie reading via yt_dlp if available).
"""
from __future__ import annotations

import html as html_lib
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
TRUSTED_COOKIE_SUFFIXES = ("weibo.com", "weibo.cn", "sina.com.cn")
WEIBO_BASE = "https://weibo.com"
MOBILE_BASE = "https://m.weibo.cn"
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


def sanitize_filename(name: str, fallback: str = "weibo") -> str:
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


def strip_html(raw: str | None) -> str:
    if not raw:
        return ""
    text = re.sub(r"<br\s*/?>", "\n", raw, flags=re.IGNORECASE)
    text = re.sub(r"<[^>]+>", "", text)
    return html_lib.unescape(text).strip()


def extract_status_id(url: str) -> str | None:
    parsed = urllib.parse.urlparse(url)
    for pat in (
        r"/(?:detail|status)/([A-Za-z0-9]+)",
        r"/\d+/([A-Za-z0-9]{6,20})(?:[/?#]|$)",
    ):
        m = re.search(pat, parsed.path)
        if m:
            return m.group(1)
    return None


def extract_video_oid(url: str) -> str | None:
    parsed = urllib.parse.urlparse(url)
    qs = urllib.parse.parse_qs(parsed.query)
    for key in ("fid", "oid"):
        vals = qs.get(key)
        if vals and vals[0].strip():
            return vals[0].strip()
    m = re.search(r"/tv/show/([0-9:]+)", parsed.path)
    return m.group(1) if m else None


def extract_uid(url: str) -> str | None:
    m = re.search(r"/u/(\d+)", urllib.parse.urlparse(url).path)
    return m.group(1) if m else None


def parse_weibo_video_formats(media_info: dict[str, Any]) -> list[dict[str, Any]]:
    formats: list[dict[str, Any]] = []
    seen: set[str] = set()

    for idx, entry in enumerate(media_info.get("playback_list") or []):
        play = (entry or {}).get("play_info") or {}
        meta = (entry or {}).get("meta") or {}
        u = normalize_https(play.get("url"))
        if not u or u in seen:
            continue
        seen.add(u)
        height = play.get("height") if isinstance(play.get("height"), int) else None
        width = play.get("width") if isinstance(play.get("width"), int) else None
        br = play.get("bitrate")
        tbr = round(br / 1000.0, 1) if isinstance(br, (int, float)) and br > 0 else None
        formats.append(
            {
                "id": str(meta.get("quality_index") or f"wb_{idx + 1}"),
                "ext": "mp4",
                "width": width,
                "height": height,
                "tbr": tbr,
                "bytes": play.get("size") if isinstance(play.get("size"), int) else None,
                "video": "h264",
                "audio": "aac",
                "note": meta.get("label") or (f"{height}p" if height else "mp4"),
                "url": u,
            }
        )

    for key, label, hint_h in (
        ("mp4_1080p_mp4", "1080p", 1080),
        ("mp4_720p_mp4", "720p", 720),
        ("stream_url_hd", "HD", 720),
        ("mp4_hd_url", "HD", 720),
        ("stream_url", "SD", 480),
        ("mp4_sd_url", "SD", 480),
    ):
        u = normalize_https(media_info.get(key))
        if u and u not in seen:
            seen.add(u)
            formats.append(
                {
                    "id": key,
                    "ext": "mp4",
                    "height": hint_h,
                    "video": "h264",
                    "audio": "aac",
                    "note": label,
                    "url": u,
                }
            )

    formats.sort(key=lambda f: (f.get("height") or 0, f.get("tbr") or 0), reverse=True)
    return formats


def parse_weibo_images(status: dict[str, Any]) -> list[dict[str, Any]]:
    assets: list[dict[str, Any]] = []
    pic_infos = status.get("pic_infos")
    if isinstance(pic_infos, dict) and pic_infos:
        order = status.get("pic_ids") if isinstance(status.get("pic_ids"), list) else list(pic_infos.keys())
        for idx, pid in enumerate(order):
            info = pic_infos.get(pid)
            if not isinstance(info, dict):
                continue
            urls: list[str] = []
            for variant in ("largest", "mw2000", "original", "large", "bmiddle"):
                u = normalize_https((info.get(variant) or {}).get("url"))
                if u and u not in urls:
                    urls.append(u)
            if urls:
                ext = Path(urllib.parse.urlparse(urls[0]).path).suffix.lstrip(".").lower() or "jpg"
                if ext not in {"jpg", "jpeg", "png", "gif", "webp"}:
                    ext = "jpg"
                assets.append({"filename": f"{idx + 1:02d}.{ext}", "urls": urls})
            live_url = normalize_https(info.get("video"))
            if live_url:
                assets.append({"filename": f"{idx + 1:02d}_live.mov", "urls": [live_url]})
        return assets

    # Mobile m.weibo.cn fallback (`pics` list)
    for idx, pic in enumerate(status.get("pics") or []):
        if not isinstance(pic, dict):
            continue
        urls = [
            u
            for u in (
                normalize_https((pic.get("large") or {}).get("url")),
                normalize_https(pic.get("url")),
            )
            if u
        ]
        if urls:
            ext = Path(urllib.parse.urlparse(urls[0]).path).suffix.lstrip(".").lower() or "jpg"
            if ext not in {"jpg", "jpeg", "png", "gif", "webp"}:
                ext = "jpg"
            assets.append({"filename": f"{idx + 1:02d}.{ext}", "urls": urls})
        live_url = normalize_https(pic.get("videoSrc"))
        if live_url:
            assets.append({"filename": f"{idx + 1:02d}_live.mov", "urls": [live_url]})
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


class WeiboClient:
    def __init__(
        self,
        cookies: dict[str, str] | None = None,
        proxy: str | None = None,
        retries: int = 2,
        weibo_base: str = WEIBO_BASE,
        mobile_base: str = MOBILE_BASE,
        allow_loopback_cookies: bool = False,
    ) -> None:
        self.cookies = cookies or {}
        self.cookie_header = "; ".join(f"{k}={v}" for k, v in self.cookies.items() if k and v)
        self.retries = max(0, int(retries))
        self.weibo_base = weibo_base.rstrip("/")
        self.mobile_base = mobile_base.rstrip("/")
        self.allow_loopback_cookies = allow_loopback_cookies
        self._visitor_bootstrapped = False

        handlers: list[Any] = [SafeRedirectHandler()]
        if proxy and proxy.strip().startswith(("http://", "https://")):
            handlers.append(urllib.request.ProxyHandler({"http": proxy.strip(), "https": proxy.strip()}))
        self.opener = urllib.request.build_opener(*handlers)

    def _ensure_visitor_cookie(self) -> None:
        if self.cookie_header or self._visitor_bootstrapped or self.weibo_base != WEIBO_BASE:
            return
        self._visitor_bootstrapped = True
        try:
            fp = json.dumps(
                {"os": "1", "browser": "Chrome131,0,0,0", "fonts": "undefined", "screenInfo": "1920*1080*24", "plugins": ""}
            )
            gen_body = urllib.parse.urlencode({"cb": "gen_callback", "fp": fp}).encode("utf-8")
            req1 = urllib.request.Request(
                "https://passport.weibo.com/visitor/genvisitor",
                data=gen_body,
                headers={"User-Agent": DESKTOP_UA, "Content-Type": "application/x-www-form-urlencoded"},
            )
            with self.opener.open(req1, timeout=12) as resp1:
                m1 = re.search(r"gen_callback\((.*)\)", resp1.read().decode("utf-8", errors="replace"))
            tid = json.loads(m1.group(1))["data"]["tid"] if m1 else ""
            if not tid:
                return
            inc_url = (
                "https://passport.weibo.com/visitor/visitor?a=incarnate"
                f"&t={urllib.parse.quote(tid)}&w=3&c=100&cb=cross_domain&from=weibo"
            )
            req2 = urllib.request.Request(inc_url, headers={"User-Agent": DESKTOP_UA})
            with self.opener.open(req2, timeout=12) as resp2:
                m2 = re.search(r"cross_domain\((.*)\)", resp2.read().decode("utf-8", errors="replace"))
            data2 = json.loads(m2.group(1)).get("data") if m2 else None
            if isinstance(data2, dict) and data2.get("sub"):
                self.cookies["SUB"] = str(data2["sub"])
                if data2.get("subp"):
                    self.cookies["SUBP"] = str(data2["subp"])
                self.cookie_header = "; ".join(f"{k}={v}" for k, v in self.cookies.items() if k and v)
        except Exception:
            pass

    def _may_send_cookies(self, url: str) -> bool:
        if is_trusted_cookie_host(url):
            return True
        if self.allow_loopback_cookies:
            host = (urllib.parse.urlparse(url).hostname or "").lower()
            return host in ("127.0.0.1", "localhost")
        return False

    def request_json(
        self,
        url: str,
        method: str = "GET",
        body: bytes | None = None,
        extra_headers: dict[str, str] | None = None,
    ) -> dict[str, Any]:
        self._ensure_visitor_cookie()
        headers = {
            "User-Agent": DESKTOP_UA,
            "Accept": "application/json, text/plain, */*",
            "X-Requested-With": "XMLHttpRequest",
            "Referer": "https://weibo.com/",
        }
        if extra_headers:
            headers.update(extra_headers)
        if self.cookie_header and self._may_send_cookies(url):
            headers["Cookie"] = self.cookie_header
        last_err: Exception | None = None
        for attempt in range(self.retries + 1):
            try:
                req = urllib.request.Request(url, data=body, headers=headers, method=method)
                with self.opener.open(req, timeout=20) as resp:
                    raw = resp.read().decode("utf-8", errors="replace").lstrip()
                    if raw.startswith("<"):
                        raise RuntimeError("Weibo returned visitor/login gate (bind Weibo cookies in Accounts)")
                    return json.loads(raw)
            except Exception as err:
                last_err = err
                if attempt < self.retries:
                    time.sleep(0.4 * (attempt + 1))
        raise RuntimeError(f"Weibo API request failed: {last_err}")

    def resolve_post(self, url: str) -> dict[str, Any]:
        oid = extract_video_oid(url)
        if oid:
            page_path = f"/tv/show/{oid}"
            payload = urllib.parse.urlencode({"data": json.dumps({"Component_Play_Playinfo": {"oid": oid}})}).encode()
            data = self.request_json(
                f"{self.weibo_base}/tv/api/component?page={urllib.parse.quote(page_path)}",
                method="POST",
                body=payload,
                extra_headers={"Content-Type": "application/x-www-form-urlencoded", "Referer": f"https://weibo.com{page_path}"},
            )
            info = (data.get("data") or {}).get("Component_Play_Playinfo") or {}
            urls_map = info.get("urls") or {}
            formats: list[dict[str, Any]] = []
            for label, raw_u in urls_map.items():
                u = normalize_https(raw_u)
                if not u:
                    continue
                m = re.search(r"(\d{3,4})[pP]", str(label))
                h = int(m.group(1)) if m else None
                formats.append({"id": str(label), "ext": "mp4", "height": h, "video": "h264", "audio": "aac", "note": str(label), "url": u})
            formats.sort(key=lambda f: f.get("height") or 0, reverse=True)
            if not formats:
                raise RuntimeError("Weibo TV video returned no playable streams (bind Weibo cookies if needed)")
            return {
                "kind": "video",
                "post_id": oid.replace(":", "_"),
                "title": (info.get("title") or "").strip() or f"Weibo Video {oid}",
                "author": info.get("author"),
                "extractor": "微博视频",
                "duration": info.get("duration_time"),
                "cover_url": normalize_https(info.get("cover_image")),
                "webpage_url": url,
                "formats": formats,
                "selected": formats[0]["id"],
            }

        status_id = extract_status_id(url)
        if not status_id:
            raise RuntimeError("could not extract Weibo status ID from URL")

        status: dict[str, Any] | None = None
        try:
            data = self.request_json(f"{self.weibo_base}/ajax/statuses/show?id={urllib.parse.quote(status_id)}")
            if isinstance(data, dict) and data.get("idstr"):
                status = data
        except Exception:
            status = None

        if status is None:
            mobile = self.request_json(f"{self.mobile_base}/statuses/show?id={urllib.parse.quote(status_id)}")
            if isinstance(mobile.get("data"), dict):
                status = mobile["data"]

        if not isinstance(status, dict):
            raise RuntimeError("Weibo post unavailable (bind Weibo cookies in Accounts if login-required)")

        # Fall back to retweeted_status when the outer repost only has commentary
        target = status
        images = parse_weibo_images(target)
        media_info = ((target.get("page_info") or {}).get("media_info") or {}) if isinstance(target.get("page_info"), dict) else {}
        formats = parse_weibo_video_formats(media_info)
        if not images and not formats and isinstance(status.get("retweeted_status"), dict):
            target = status["retweeted_status"]
            images = parse_weibo_images(target)
            media_info = ((target.get("page_info") or {}).get("media_info") or {}) if isinstance(target.get("page_info"), dict) else {}
            formats = parse_weibo_video_formats(media_info)

        post_id = str(target.get("mblogid") or target.get("idstr") or status_id)
        author = (target.get("user") or {}).get("screen_name")
        clean_text = strip_html(target.get("text_raw") or target.get("text"))
        title = (clean_text.splitlines()[0][:80] if clean_text else "") or f"Weibo {post_id}"
        canonical = f"https://weibo.com/{(target.get('user') or {}).get('idstr', '0')}/{post_id}"

        if formats and not images:
            return {
                "kind": "video",
                "post_id": post_id,
                "title": title,
                "description": clean_text or None,
                "author": author,
                "extractor": "微博视频",
                "duration": media_info.get("duration"),
                "like_count": target.get("attitudes_count"),
                "cover_url": normalize_https((target.get("page_info") or {}).get("page_pic")),
                "webpage_url": canonical,
                "formats": formats,
                "selected": formats[0]["id"],
            }

        if images:
            return {
                "kind": "gallery",
                "post_id": post_id,
                "title": title,
                "description": clean_text or None,
                "author": author,
                "extractor": "微博图集",
                "format": "original",
                "items": [a["filename"] for a in images],
                "assets": images,
                "webpage_url": canonical,
            }

        raise RuntimeError("Weibo post contains no downloadable photos or videos")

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
        raise RuntimeError(f"failed to download Weibo media: {last_err}")

    def verify_account(self) -> dict[str, Any]:
        if not self.cookies:
            raise RuntimeError("Weibo cookies are empty; paste web cookies or select a browser")
        uid = ""
        try:
            cfg = self.request_json(f"{self.mobile_base}/api/config")
            data = cfg.get("data") or {}
            if data.get("login") and data.get("uid"):
                uid = str(data["uid"])
        except Exception:
            pass
        if not uid:
            m = re.search(r"uid=(\d+)", urllib.parse.unquote(self.cookies.get("SUP", "")))
            if m:
                uid = m.group(1)
        if not uid:
            raise RuntimeError("Weibo cookies appear expired or missing login session")
        prof = self.request_json(f"{self.weibo_base}/ajax/profile/info?uid={uid}")
        user = (prof.get("data") or {}).get("user") or {}
        if not user.get("screen_name"):
            raise RuntimeError("Weibo profile lookup failed; check SUB cookie")
        return {
            "label": str(user["screen_name"]).strip(),
            "handle": str(user.get("idstr") or uid).strip(),
            "avatar_url": normalize_https(user.get("avatar_hd") or user.get("avatar_large") or user.get("profile_image_url")),
            "avatar_referer": "https://weibo.com/",
            "folders": [],
        }

    def list_collection(self, url: str, limit: int) -> dict[str, Any]:
        limit = max(1, min(200, int(limit)))
        parsed = urllib.parse.urlparse(url)
        qs = urllib.parse.parse_qs(parsed.query)
        tab = (qs.get("tab") or [""])[0].lower()
        items: list[dict[str, Any]] = []
        seen: set[str] = set()

        if "all_fav" in parsed.path or tab == "fav":
            title = "微博 · 我的收藏"
            endpoint = lambda page: f"{self.weibo_base}/ajax/favorites/all_fav?page={page}"
        elif tab == "like":
            uid = extract_uid(url)
            if not uid:
                raise RuntimeError("Weibo likes listing requires UID in URL (e.g. https://weibo.com/u/<uid>?tab=like)")
            title = "微博 · 我的赞"
            endpoint = lambda page: f"{self.weibo_base}/ajax/statuses/likelist?uid={uid}&page={page}"
        else:
            uid = extract_uid(url)
            if not uid:
                raise RuntimeError("Weibo profile listing requires UID (e.g. https://weibo.com/u/<uid>)")
            title = f"微博 · {uid}"
            endpoint = lambda page: f"{self.weibo_base}/ajax/statuses/mymblog?uid={uid}&page={page}"

        for page in range(1, 11):
            payload = self.request_json(endpoint(page))
            data = payload.get("data")
            statuses = data if isinstance(data, list) else ((data or {}).get("list") if isinstance(data, dict) else [])
            if not statuses:
                break
            for entry in statuses:
                st = entry.get("status") if isinstance(entry, dict) and isinstance(entry.get("status"), dict) else entry
                if not isinstance(st, dict):
                    continue
                mid = str(st.get("mblogid") or st.get("idstr") or "").strip()
                if not mid or mid in seen:
                    continue
                seen.add(mid)
                uid_str = str((st.get("user") or {}).get("idstr") or "0")
                clean = strip_html(st.get("text_raw") or st.get("text"))
                item_title = (clean.splitlines()[0][:80] if clean else "") or f"Weibo {mid}"
                has_video = bool(((st.get("page_info") or {}).get("media_info") or {}).get("playback_list"))
                items.append(
                    {
                        "id": mid,
                        "title": item_title,
                        "url": f"https://weibo.com/{uid_str}/{mid}",
                        "author": (st.get("user") or {}).get("screen_name"),
                        "media_type": "video" if has_video else "gallery",
                    }
                )
                if len(items) >= limit:
                    break
            if len(items) >= limit:
                break

        return {"title": title, "total": len(items), "truncated": len(items) >= limit, "items": items}


def handle_request(req: dict[str, Any], client: WeiboClient | None = None) -> dict[str, Any]:
    method = req.get("method")
    params = req.get("params") or {}
    if client is None:
        client = WeiboClient(
            cookies=load_auth_cookies(params.get("auth")),
            proxy=params.get("proxy"),
            retries=params.get("retries", 2),
        )

    if method == "verify_account":
        return client.verify_account()

    if method == "list_collection":
        return client.list_collection(params["url"], params.get("limit", 50))

    if method == "inspect":
        work = client.resolve_post(params["url"])
        if work["kind"] == "video":
            public_formats = [{k: v for k, v in f.items() if k != "url"} for f in work["formats"]]
            return {
                "title": work["title"],
                "author": work["author"],
                "extractor": work["extractor"],
                "description": work.get("description"),
                "duration": work.get("duration"),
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
        work = client.resolve_post(params["url"])
        out_dir = Path(params["directory"])
        out_dir.mkdir(parents=True, exist_ok=True)
        rate_limit = params.get("rate_limit")
        safe_title = sanitize_filename(work["title"], fallback=f"weibo_{work['post_id']}")
        saved_files: list[str] = []

        if work["kind"] == "gallery":
            folder = unique_path(out_dir, f"{safe_title}_{work['post_id']}")
            folder.mkdir(parents=True, exist_ok=True)
            for asset in work["assets"]:
                dest = unique_path(folder, asset["filename"])
                saved = client.download_file(asset["urls"], dest, "https://weibo.com/", rate_limit)
                saved_files.append(str(saved))
            return {"files": saved_files}

        chosen = select_video_format(work["formats"], params.get("quality") or "best")
        dest = unique_path(out_dir, f"{safe_title}_{work['post_id']}.mp4")
        saved_files.append(str(client.download_file([chosen["url"]], dest, "https://weibo.com/", rate_limit)))
        if params.get("thumbnail") and work.get("cover_url"):
            cover_dest = unique_path(out_dir, f"{safe_title}_{work['post_id']}_cover.jpg")
            try:
                saved_files.append(str(client.download_file([work["cover_url"]], cover_dest, "https://weibo.com/", rate_limit)))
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
