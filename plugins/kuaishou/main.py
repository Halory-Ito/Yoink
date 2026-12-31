"""Yoink JSON-RPC 2.0 external plugin for Kuaishou (video, atlas/images, account, collections).

Uses only the Python 3 standard library (optional browser cookie reading via yt_dlp if available).
Protocol: reads one JSON-RPC 2.0 request line from stdin, writes one JSON-RPC 2.0 response to stdout.
"""
from __future__ import annotations

import json
import os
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
TRUSTED_COOKIE_SUFFIXES = ("kuaishou.com", "gifshow.com", "chenzhongtech.com")
GRAPHQL_URL = "https://www.kuaishou.com/graphql"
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
H5_INFO_URLS = (
    "https://v.m.chenzhongtech.com/rest/wd/photo/info",
    "https://m.gifshow.com/rest/wd/photo/info",
)

QUERY_VIDEO_DETAIL = """query visionVideoDetail($photoId: String, $type: String, $page: String, $webPageArea: String) {
  visionVideoDetail(photoId: $photoId, type: $type, page: $page, webPageArea: $webPageArea) {
    status
    type
    author { id name headerUrl }
    photo {
      id duration caption likeCount realLikeCount viewCount coverUrl photoUrl timestamp
      manifest {
        adaptationSet {
          representation {
            id url backupUrl width height frameRate avgBitrate maxBitrate qualityLabel codecs
          }
        }
      }
    }
  }
}"""

QUERY_PROFILE_INFO = """query visionProfile($userId: String) {
  visionProfile(userId: $userId) {
    result
    userProfile {
      profile { user_id user_name headurl user_text kwaiId }
    }
  }
}"""

QUERY_PROFILE_PHOTOS = """query visionProfilePhotoList($pcursor: String, $userId: String, $page: String, $webPageArea: String) {
  visionProfilePhotoList(pcursor: $pcursor, userId: $userId, page: $page, webPageArea: $webPageArea) {
    result
    pcursor
    feeds {
      type
      author { id name headerUrl }
      photo { id duration caption coverUrl photoUrl photoType }
    }
  }
}"""

QUERY_LIKE_PHOTOS = """query visionProfileLikePhotoList($pcursor: String, $page: String, $webPageArea: String) {
  visionProfileLikePhotoList(pcursor: $pcursor, page: $page, webPageArea: $webPageArea) {
    result
    pcursor
    feeds {
      type
      author { id name headerUrl }
      photo { id duration caption coverUrl photoUrl photoType }
    }
  }
}"""

QUERY_COLLECT_PHOTOS = """query visionProfileCollectPhotoList($pcursor: String, $page: String, $webPageArea: String) {
  visionProfileCollectPhotoList(pcursor: $pcursor, page: $page, webPageArea: $webPageArea) {
    result
    pcursor
    feeds {
      type
      author { id name headerUrl }
      photo { id duration caption coverUrl photoUrl photoType }
    }
  }
}"""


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


def format_cookie_header(cookies: dict[str, str]) -> str:
    merged = {"kpf": "PC_WEB", "kpn": "KUAISHOU_VISION", "clientid": "3"}
    merged.update(cookies)
    return "; ".join(f"{k}={v}" for k, v in merged.items() if k and v)


def sanitize_filename(name: str, fallback: str = "kuaishou") -> str:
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
    stem = candidate.stem
    suffix = candidate.suffix
    for idx in range(1, 10000):
        alt = directory / f"{stem} ({idx}){suffix}"
        if not alt.exists():
            return alt
    raise RuntimeError("too many filename conflicts")


def extract_photo_id_from_url(url: str) -> str | None:
    parsed = urllib.parse.urlparse(url)
    qs = urllib.parse.parse_qs(parsed.query)
    for key in ("photoId", "photo_id", "fid"):
        vals = qs.get(key)
        if vals and vals[0].strip():
            return vals[0].strip()
    patterns = (
        r"/short-video/([A-Za-z0-9_-]+)",
        r"/fw/photo/([A-Za-z0-9_-]+)",
        r"/video/([A-Za-z0-9_-]+)",
        r"/photo/[^/]+/([A-Za-z0-9_-]+)",
        r"/f/([A-Za-z0-9_-]+)",
    )
    for pat in patterns:
        m = re.search(pat, parsed.path)
        if m:
            return m.group(1)
    return None


def extract_profile_user_id(url: str) -> str | None:
    parsed = urllib.parse.urlparse(url)
    m = re.search(r"/profile/([A-Za-z0-9_-]+)", parsed.path)
    return m.group(1) if m else None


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


def parse_atlas_from_photo(photo: dict[str, Any]) -> tuple[list[dict[str, Any]], str | None]:
    atlas = (photo.get("ext_params") or {}).get("atlas") or photo.get("atlas")
    if not isinstance(atlas, dict):
        return [], None
    raw_list = atlas.get("list") or []
    if not isinstance(raw_list, list) or not raw_list:
        return [], None
    cdn_entries = atlas.get("cdn") or atlas.get("cdnList") or []
    cdns: list[str] = []
    if isinstance(cdn_entries, str) and cdn_entries.strip():
        cdns.append(cdn_entries.strip())
    elif isinstance(cdn_entries, list):
        for entry in cdn_entries:
            if isinstance(entry, str) and entry.strip():
                cdns.append(entry.strip())
            elif isinstance(entry, dict) and isinstance(entry.get("cdn"), str):
                cdns.append(entry["cdn"].strip())

    images: list[dict[str, Any]] = []
    for idx, entry in enumerate(raw_list):
        if isinstance(entry, dict):
            path = entry.get("url") or entry.get("path") or ""
        elif isinstance(entry, str):
            path = entry
        else:
            continue
        path = path.strip()
        if not path:
            continue
        urls: list[str] = []
        if path.startswith(("http://", "https://")):
            urls.append(path)
        else:
            rel = path if path.startswith("/") else "/" + path
            for host in cdns:
                host_clean = host.removeprefix("https://").removeprefix("http://").rstrip("/")
                if host_clean:
                    urls.append(f"https://{host_clean}{rel}")
        if not urls:
            continue
        ext = Path(urllib.parse.urlparse(urls[0]).path).suffix.lstrip(".").lower() or "webp"
        if ext not in {"jpg", "jpeg", "png", "webp", "gif"}:
            ext = "webp"
        images.append({"index": idx + 1, "urls": urls, "filename": f"{idx + 1:02d}.{ext}"})

    music = atlas.get("music")
    music_url = None
    if isinstance(music, str) and music.strip():
        if music.startswith(("http://", "https://")):
            music_url = music.strip()
        elif cdns:
            host_clean = cdns[0].removeprefix("https://").removeprefix("http://").rstrip("/")
            rel = music if music.startswith("/") else "/" + music
            music_url = f"https://{host_clean}{rel}"
    return images, music_url


def parse_video_formats(photo: dict[str, Any]) -> list[dict[str, Any]]:
    formats: list[dict[str, Any]] = []
    seen_urls: set[str] = set()

    manifest = photo.get("manifest")
    if isinstance(manifest, dict):
        for aset in manifest.get("adaptationSet") or []:
            for idx, rep in enumerate((aset or {}).get("representation") or []):
                if not isinstance(rep, dict):
                    continue
                url = rep.get("url")
                if not isinstance(url, str) or not url.startswith(("http://", "https://")):
                    continue
                if url in seen_urls:
                    continue
                seen_urls.add(url)
                backups = [
                    b
                    for b in (rep.get("backupUrl") or [])
                    if isinstance(b, str) and b.startswith(("http://", "https://"))
                ]
                bitrate = rep.get("avgBitrate") or rep.get("maxBitrate")
                tbr = round(bitrate / 1000.0, 1) if isinstance(bitrate, (int, float)) and bitrate > 0 else None
                height = rep.get("height") if isinstance(rep.get("height"), int) else None
                width = rep.get("width") if isinstance(rep.get("width"), int) else None
                fmt_id = str(rep.get("id") or f"v{idx + 1}")
                formats.append(
                    {
                        "id": fmt_id,
                        "ext": "mp4",
                        "width": width,
                        "height": height,
                        "fps": rep.get("frameRate"),
                        "tbr": tbr,
                        "video": rep.get("codecs") or "h264",
                        "audio": "aac",
                        "note": rep.get("qualityLabel") or (f"{height}p" if height else "mp4"),
                        "url": url,
                        "backup_urls": backups,
                    }
                )

    for key in ("photoUrl",):
        u = photo.get(key)
        if isinstance(u, str) and u.startswith(("http://", "https://")) and u not in seen_urls:
            seen_urls.add(u)
            formats.append(
                {
                    "id": "direct",
                    "ext": "mp4",
                    "width": photo.get("width"),
                    "height": photo.get("height"),
                    "video": "h264",
                    "audio": "aac",
                    "note": "default",
                    "url": u,
                    "backup_urls": [],
                }
            )

    for idx, mv in enumerate(photo.get("mainMvUrls") or []):
        u = mv.get("url") if isinstance(mv, dict) else (mv if isinstance(mv, str) else None)
        if isinstance(u, str) and u.startswith(("http://", "https://")) and u not in seen_urls:
            seen_urls.add(u)
            formats.append(
                {
                    "id": f"mv{idx + 1}",
                    "ext": "mp4",
                    "width": photo.get("width"),
                    "height": photo.get("height"),
                    "video": "h264",
                    "audio": "aac",
                    "note": "h5",
                    "url": u,
                    "backup_urls": [],
                }
            )

    formats.sort(key=lambda f: (f.get("height") or 0, f.get("tbr") or 0), reverse=True)
    return formats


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


def deref_apollo(dc: dict[str, Any], val: Any, depth: int = 0) -> Any:
    if depth > 10:
        return val
    if isinstance(val, dict):
        if val.get("type") == "id" and isinstance(val.get("id"), str) and val["id"] in dc:
            return deref_apollo(dc, dc[val["id"]], depth + 1)
        if val.get("type") == "json" and "json" in val:
            return val["json"]
        return {k: deref_apollo(dc, v, depth + 1) for k, v in val.items()}
    if isinstance(val, list):
        return [deref_apollo(dc, v, depth + 1) for v in val]
    return val


def extract_apollo_work(apollo: dict[str, Any], photo_id: str) -> tuple[dict[str, Any], dict[str, Any]]:
    dc = apollo.get("defaultClient")
    if not isinstance(dc, dict):
        return {}, {}
    photo_raw = dc.get(f"VisionVideoDetailPhoto:{photo_id}")
    if not isinstance(photo_raw, dict):
        for k, v in dc.items():
            if k.startswith("VisionVideoDetailPhoto:") and isinstance(v, dict):
                photo_raw = v
                break
    photo = deref_apollo(dc, photo_raw) if isinstance(photo_raw, dict) else {}
    author: dict[str, Any] = {}
    for k, v in dc.items():
        if k.startswith("VisionVideoDetailAuthor:") and isinstance(v, dict):
            author = deref_apollo(dc, v)
            break
    return photo, author


def extract_ssr_json(html: str) -> dict[str, Any] | None:
    for marker in ("window.pageData=", "window.pageData =", "window.__APOLLO_STATE__=", "window.__APOLLO_STATE__ ="):
        pos = html.find(marker)
        if pos == -1:
            continue
        start = html.find("{", pos + len(marker))
        if start == -1:
            continue
        depth = 0
        in_str = False
        escaped = False
        for idx in range(start, min(len(html), start + 2_000_000)):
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


class SafeRedirectHandler(urllib.request.HTTPRedirectHandler):
    """Strip Cookie headers whenever a redirect leaves trusted Kuaishou domains."""

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        next_req = super().redirect_request(req, fp, code, msg, headers, newurl)
        if next_req is not None and not is_trusted_cookie_host(newurl):
            next_req.remove_header("Cookie")
            next_req.unredirected_hdrs.pop("Cookie", None)
        return next_req


class KuaishouClient:
    def __init__(
        self,
        cookies: dict[str, str] | None = None,
        proxy: str | None = None,
        retries: int = 2,
        graphql_url: str = GRAPHQL_URL,
        h5_info_urls: tuple[str, ...] = H5_INFO_URLS,
        allow_loopback_cookies: bool = False,
    ) -> None:
        self.cookies = cookies or {}
        self.cookie_header = format_cookie_header(self.cookies)
        self.retries = max(0, int(retries))
        self.graphql_url = graphql_url
        self.h5_info_urls = h5_info_urls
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
        method: str = "GET",
        headers: dict[str, str] | None = None,
        body: bytes | None = None,
        timeout: int = 20,
        send_cookies: bool = True,
    ) -> tuple[bytes, str]:
        req_headers = {"User-Agent": DESKTOP_UA}
        if headers:
            req_headers.update(headers)
        if send_cookies and self.cookie_header and self._may_send_cookies(url):
            req_headers.setdefault("Cookie", self.cookie_header)
        last_err: Exception | None = None
        for attempt in range(self.retries + 1):
            try:
                req = urllib.request.Request(url, data=body, headers=req_headers, method=method)
                with self.opener.open(req, timeout=timeout) as resp:
                    return resp.read(), resp.geturl()
            except Exception as err:
                last_err = err
                if attempt < self.retries:
                    time.sleep(0.4 * (attempt + 1))
        raise RuntimeError(f"request failed for {urllib.parse.urlparse(url).hostname}: {last_err}")

    def graphql(self, operation: str, query: str, variables: dict[str, Any], referer: str) -> dict[str, Any]:
        payload = json.dumps(
            {"operationName": operation, "variables": variables, "query": query},
            ensure_ascii=False,
        ).encode("utf-8")
        raw, _ = self.request_bytes(
            self.graphql_url,
            method="POST",
            headers={
                "Content-Type": "application/json",
                "Origin": "https://www.kuaishou.com",
                "Referer": referer,
                "Accept": "*/*",
            },
            body=payload,
        )
        return json.loads(raw.decode("utf-8", errors="replace"))

    def resolve_final_url(self, url: str) -> tuple[str, str | None]:
        photo_id = extract_photo_id_from_url(url)
        if photo_id:
            return url, photo_id
        req_headers = {"User-Agent": MOBILE_UA, "Accept": "text/html,*/*"}
        if self.cookie_header and self._may_send_cookies(url):
            req_headers["Cookie"] = self.cookie_header
        try:
            req = urllib.request.Request(url, headers=req_headers, method="GET")
            with self.opener.open(req, timeout=20) as resp:
                raw = resp.read()
                final_url = resp.geturl()
        except urllib.error.HTTPError as err:
            final_url = err.geturl() or url
            pid = extract_photo_id_from_url(final_url)
            if pid:
                return final_url, pid
            raise RuntimeError(f"short link resolution failed: HTTP {err.code}") from err
        photo_id = extract_photo_id_from_url(final_url)
        if not photo_id:
            m = re.search(r'"photoId"\s*:\s*"([A-Za-z0-9_-]+)"', raw.decode("utf-8", errors="replace"))
            if m:
                photo_id = m.group(1)
        return final_url, photo_id

    def fetch_h5_photo(self, photo_id: str, referer: str) -> dict[str, Any] | None:
        payload = json.dumps({"photoId": photo_id, "isLongVideo": False}).encode("utf-8")
        for endpoint in self.h5_info_urls:
            try:
                raw, _ = self.request_bytes(
                    endpoint,
                    method="POST",
                    headers={
                        "User-Agent": MOBILE_UA,
                        "Content-Type": "application/json",
                        "Origin": "https://m.gifshow.com",
                        "Referer": referer,
                    },
                    body=payload,
                )
                data = json.loads(raw.decode("utf-8", errors="replace"))
                if isinstance(data, dict) and isinstance(data.get("photo"), dict):
                    return data
            except Exception:
                continue
        return None

    def resolve_work(self, url: str) -> dict[str, Any]:
        final_url, photo_id = self.resolve_final_url(url)
        if not photo_id:
            raise RuntimeError("could not extract Kuaishou photoId from URL")
        canonical = f"https://www.kuaishou.com/short-video/{photo_id}"

        detail: dict[str, Any] = {}
        try:
            gql = self.graphql(
                "visionVideoDetail",
                QUERY_VIDEO_DETAIL,
                {"photoId": photo_id, "page": "detail"},
                referer=canonical,
            )
            node = (gql.get("data") or {}).get("visionVideoDetail")
            if isinstance(node, dict) and isinstance(node.get("photo"), dict):
                detail = node
        except Exception:
            detail = {}

        photo: dict[str, Any] = dict(detail.get("photo") or {})
        author: dict[str, Any] = dict(detail.get("author") or {})
        images, music_url = parse_atlas_from_photo(photo)
        formats = parse_video_formats(photo)

        # Query H5 photo/info when atlas images are expected or GraphQL omitted streams
        raw_type = f"{photo.get('photoType') or ''} {detail.get('type') or ''}".upper()
        is_atlas_hint = any(tok in raw_type for tok in ("ATLAS", "IMAGE", "PHOTO", "PIC"))
        if not formats or is_atlas_hint:
            h5 = self.fetch_h5_photo(photo_id, final_url)
            if h5:
                h5_photo = h5.get("photo") or {}
                h5_images, h5_music = parse_atlas_from_photo(h5_photo)
                if h5_images:
                    images = h5_images
                    music_url = h5_music or music_url
                if not formats:
                    formats = parse_video_formats(h5_photo)
                if not photo.get("caption"):
                    photo["caption"] = h5_photo.get("caption")
                if not photo.get("duration"):
                    photo["duration"] = h5_photo.get("duration")
                if not author.get("name"):
                    author["name"] = h5_photo.get("userName")
                    author["id"] = h5_photo.get("userId")
                if not photo.get("coverUrl"):
                    covers = h5_photo.get("coverUrls") or []
                    if covers and isinstance(covers[0], dict):
                        photo["coverUrl"] = covers[0].get("url")

        # SSR fallback: PC window.__APOLLO_STATE__ (works without cookies!) + mobile window.pageData
        if not images and not formats:
            for page_url, ua in ((canonical, DESKTOP_UA), (final_url, MOBILE_UA)):
                try:
                    html_bytes, _ = self.request_bytes(
                        page_url,
                        headers={"User-Agent": ua, "Accept": "text/html,application/xhtml+xml,*/*;q=0.8"},
                        send_cookies=True,
                    )
                    ssr = extract_ssr_json(html_bytes.decode("utf-8", errors="replace"))
                    if not isinstance(ssr, dict):
                        continue
                    if "defaultClient" in ssr:
                        ap_photo, ap_author = extract_apollo_work(ssr, photo_id)
                        if ap_photo:
                            photo.update({k: v for k, v in ap_photo.items() if v is not None})
                            if ap_author and not author.get("name"):
                                author.update(ap_author)
                            images, music_url = parse_atlas_from_photo(photo)
                            formats = parse_video_formats(photo)
                    elif isinstance(ssr.get("photo"), dict):
                        ssr_photo = ssr["photo"]
                        images, music_url = parse_atlas_from_photo(ssr_photo)
                        formats = parse_video_formats(ssr_photo)
                        photo.setdefault("caption", ssr_photo.get("caption"))
                        author.setdefault("name", ssr_photo.get("userName"))
                    if images or formats:
                        break
                except Exception:
                    continue

        if not images and not formats:
            raise RuntimeError(
                "Kuaishou returned no playable video or atlas images (bind Kuaishou cookies in Accounts if rate-limited)"
            )

        title = (photo.get("caption") or "").strip().splitlines()[0] if photo.get("caption") else f"Kuaishou {photo_id}"
        duration_ms = photo.get("duration")
        duration = round(duration_ms / 1000.0, 2) if isinstance(duration_ms, (int, float)) and duration_ms > 1000 else duration_ms

        if images:
            return {
                "kind": "atlas",
                "photo_id": photo_id,
                "title": title,
                "author": author.get("name"),
                "author_id": author.get("id"),
                "extractor": "Kuaishou Atlas",
                "format": "original",
                "image_count": len(images),
                "items": [img["filename"] for img in images],
                "images": images,
                "music_url": music_url,
                "cover_url": normalize_https(photo.get("coverUrl")),
                "webpage_url": canonical,
            }

        return {
            "kind": "video",
            "photo_id": photo_id,
            "title": title,
            "author": author.get("name"),
            "author_id": author.get("id"),
            "extractor": "Kuaishou",
            "duration": duration,
            "like_count": photo.get("realLikeCount") or photo.get("likeCount"),
            "view_count": photo.get("viewCount"),
            "cover_url": normalize_https(photo.get("coverUrl")),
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
                try:
                    req = urllib.request.Request(
                        candidate,
                        headers={"User-Agent": DESKTOP_UA, "Referer": referer},
                    )
                    part = destination.with_suffix(destination.suffix + ".part")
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
                    try:
                        part.unlink(missing_ok=True)
                    except Exception:
                        pass
                    if attempt < self.retries:
                        time.sleep(0.5 * (attempt + 1))
        raise RuntimeError(f"failed to download media: {last_err}")

    def verify_account(self) -> dict[str, Any]:
        user_id = self.cookies.get("userId") or self.cookies.get("user_id") or ""
        if not self.cookies:
            raise RuntimeError("Kuaishou cookies are empty; paste Kuaishou Cookie or choose a browser")
        if not user_id:
            raise RuntimeError("Kuaishou cookies are missing 'userId' (log in at kuaishou.com and copy full cookies)")
        gql = self.graphql(
            "visionProfile",
            QUERY_PROFILE_INFO,
            {"userId": user_id},
            referer=f"https://www.kuaishou.com/profile/{user_id}",
        )
        profile = (((gql.get("data") or {}).get("visionProfile") or {}).get("userProfile") or {}).get("profile")
        if not isinstance(profile, dict) or not profile.get("user_name"):
            raise RuntimeError("Kuaishou cookies appear expired or blocked by risk control")
        return {
            "label": str(profile.get("user_name")).strip(),
            "handle": str(profile.get("user_id") or profile.get("kwaiId") or user_id).strip(),
            "avatar_url": normalize_https(profile.get("headurl")),
            "avatar_referer": "https://www.kuaishou.com/",
            "folders": [],
        }

    def list_collection(self, url: str, limit: int) -> dict[str, Any]:
        limit = max(1, min(200, int(limit)))
        parsed = urllib.parse.urlparse(url)
        qs = urllib.parse.parse_qs(parsed.query)
        tab = (qs.get("tab") or [""])[0].lower()
        path = parsed.path.rstrip("/").lower()

        if path.endswith("/liked") or tab == "like":
            op, query, title, extra_vars = "visionProfileLikePhotoList", QUERY_LIKE_PHOTOS, "快手 · 我的喜欢", {}
        elif path.endswith("/collected") or tab == "collect":
            op, query, title, extra_vars = "visionProfileCollectPhotoList", QUERY_COLLECT_PHOTOS, "快手 · 我的收藏", {}
        else:
            uid = extract_profile_user_id(url) or self.cookies.get("userId") or ""
            if not uid:
                raise RuntimeError("Kuaishou profile URL requires userId (e.g. https://www.kuaishou.com/profile/<uid>)")
            op, query, title, extra_vars = (
                "visionProfilePhotoList",
                QUERY_PROFILE_PHOTOS,
                f"快手 · {uid}",
                {"userId": uid},
            )

        items: list[dict[str, Any]] = []
        seen: set[str] = set()
        pcursor = ""
        truncated = False

        for _ in range(12):
            variables = {"pcursor": pcursor, "page": "profile", **extra_vars}
            gql = self.graphql(op, query, variables, referer=url)
            node = (gql.get("data") or {}).get(op)
            if not isinstance(node, dict):
                break
            feeds = node.get("feeds") or []
            if not feeds:
                break
            for feed in feeds:
                photo = (feed or {}).get("photo") or {}
                author = (feed or {}).get("author") or {}
                pid = photo.get("id")
                if not isinstance(pid, str) or not pid or pid in seen:
                    continue
                seen.add(pid)
                raw_caption = (photo.get("caption") or "").strip()
                item_title = raw_caption.splitlines()[0][:100] if raw_caption else f"Kuaishou {pid}"
                dur_raw = photo.get("duration")
                duration = round(dur_raw / 1000.0, 2) if isinstance(dur_raw, (int, float)) and dur_raw > 1000 else dur_raw
                is_atlas = str(photo.get("photoType") or "").upper() in {"ATLAS", "IMAGES", "PHOTO"}
                items.append(
                    {
                        "id": pid,
                        "title": item_title,
                        "url": f"https://www.kuaishou.com/short-video/{pid}",
                        "author": author.get("name"),
                        "duration": None if is_atlas else duration,
                        "media_type": "gallery" if is_atlas else "video",
                    }
                )
                if len(items) >= limit:
                    truncated = True
                    break
            if len(items) >= limit:
                break
            next_cursor = node.get("pcursor")
            if not next_cursor or next_cursor == "no_more" or next_cursor == pcursor:
                break
            pcursor = str(next_cursor)

        return {"title": title, "total": len(items), "truncated": truncated, "items": items}


def handle_request(req: dict[str, Any], client: KuaishouClient | None = None) -> dict[str, Any]:
    method = req.get("method")
    params = req.get("params") or {}
    if client is None:
        cookies = load_auth_cookies(params.get("auth"))
        client = KuaishouClient(
            cookies=cookies,
            proxy=params.get("proxy"),
            retries=params.get("retries", 2),
        )

    if method == "verify_account":
        return client.verify_account()

    if method == "list_collection":
        return client.list_collection(params["url"], params.get("limit", 50))

    if method == "inspect":
        work = client.resolve_work(params["url"])
        # Strip raw internal CDN mirror arrays from inspect response while keeping clean formats/items
        if work["kind"] == "video":
            public_formats = [{k: v for k, v in f.items() if k not in ("url", "backup_urls")} for f in work["formats"]]
            return {
                "title": work["title"],
                "author": work["author"],
                "extractor": work["extractor"],
                "duration": work["duration"],
                "view_count": work["view_count"],
                "like_count": work["like_count"],
                "webpage_url": work["webpage_url"],
                "formats": public_formats,
                "selected": work["selected"],
            }
        return {
            "title": work["title"],
            "author": work["author"],
            "extractor": work["extractor"],
            "type": "atlas",
            "format": "original",
            "image_count": work["image_count"],
            "items": work["items"],
            "webpage_url": work["webpage_url"],
        }

    if method == "download":
        work = client.resolve_work(params["url"])
        out_dir = Path(params["directory"])
        out_dir.mkdir(parents=True, exist_ok=True)
        rate_limit = params.get("rate_limit")
        safe_title = sanitize_filename(work["title"], fallback=f"kuaishou_{work['photo_id']}")
        saved_files: list[str] = []

        if work["kind"] == "atlas":
            folder = unique_path(out_dir, f"{safe_title}_{work['photo_id']}")
            folder.mkdir(parents=True, exist_ok=True)
            for img in work["images"]:
                dest = unique_path(folder, img["filename"])
                saved = client.download_file(img["urls"], dest, work["webpage_url"], rate_limit)
                saved_files.append(str(saved))
            if work.get("music_url") and params.get("audio_only"):
                dest = unique_path(folder, f"{safe_title}.mp3")
                saved = client.download_file([work["music_url"]], dest, work["webpage_url"], rate_limit)
                saved_files.append(str(saved))
            return {"files": saved_files}

        chosen = select_video_format(work["formats"], params.get("quality") or "best")
        dest = unique_path(out_dir, f"{safe_title}_{work['photo_id']}.mp4")
        urls = [chosen["url"], *chosen.get("backup_urls", [])]
        saved = client.download_file(urls, dest, work["webpage_url"], rate_limit)
        saved_files.append(str(saved))
        if params.get("thumbnail") and work.get("cover_url"):
            cover_dest = unique_path(out_dir, f"{safe_title}_{work['photo_id']}_cover.jpg")
            try:
                cover = client.download_file([work["cover_url"]], cover_dest, work["webpage_url"], rate_limit)
                saved_files.append(str(cover))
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
