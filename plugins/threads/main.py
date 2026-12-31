"""Yoink JSON-RPC 2.0 external plugin for Threads (posts, carousel images, videos, account, profile)."""
from __future__ import annotations

import html as html_lib
import json
import re
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any

DESKTOP_UA = (
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
    "(KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
)
TRUSTED_COOKIE_SUFFIXES = ("threads.net", "threads.com", "instagram.com")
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


def sanitize_filename(name: str, fallback: str = "threads") -> str:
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
    u = html_lib.unescape(url.strip())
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


def iter_sjs_posts(html: str) -> list[dict[str, Any]]:
    posts: list[dict[str, Any]] = []
    seen_codes: set[str] = set()
    for match in re.finditer(r'<script[^>]+type=["\']application/json["\'][^>]*>(.*?)</script>', html, re.DOTALL):
        raw = match.group(1).strip()
        if not raw or ("image_versions2" not in raw and "video_versions" not in raw and "carousel_media" not in raw):
            continue
        try:
            parsed = json.loads(raw)
        except json.JSONDecodeError:
            continue
        stack: list[Any] = [parsed]
        while stack:
            node = stack.pop()
            if isinstance(node, dict):
                post = node.get("post") if isinstance(node.get("post"), dict) else node
                if isinstance(post, dict) and (
                    isinstance(post.get("code"), str)
                    and (post.get("image_versions2") or post.get("video_versions") or post.get("carousel_media"))
                ):
                    code = post["code"]
                    if code not in seen_codes:
                        seen_codes.add(code)
                        posts.append(post)
                for v in node.values():
                    if isinstance(v, (dict, list)):
                        stack.append(v)
            elif isinstance(node, list):
                for item in node:
                    if isinstance(item, (dict, list)):
                        stack.append(item)
    return posts


def extract_meta(html: str, prop: str) -> str | None:
    m = re.search(
        rf'<meta[^>]+(?:property|name)=["\']{re.escape(prop)}["\'][^>]+content=["\']([^"\']+)["\']',
        html,
        re.IGNORECASE,
    )
    if not m:
        m = re.search(
            rf'<meta[^>]+content=["\']([^"\']+)["\'][^>]+(?:property|name)=["\']{re.escape(prop)}["\']',
            html,
            re.IGNORECASE,
        )
    return html_lib.unescape(m.group(1).strip()) if m else None


def best_candidate_url(media: dict[str, Any]) -> tuple[str | None, str]:
    videos = media.get("video_versions") or []
    if isinstance(videos, list) and videos:
        best_v = max(
            (v for v in videos if isinstance(v, dict) and v.get("url")),
            key=lambda v: (v.get("height") or 0) * (v.get("width") or 0),
            default=None,
        )
        if best_v:
            return normalize_https(best_v.get("url")), "mp4"
    cands = (media.get("image_versions2") or {}).get("candidates") or []
    if isinstance(cands, list) and cands:
        best_i = max(
            (c for c in cands if isinstance(c, dict) and c.get("url")),
            key=lambda c: (c.get("height") or 0) * (c.get("width") or 0),
            default=None,
        )
        if best_i:
            u = normalize_https(best_i.get("url"))
            ext = Path(urllib.parse.urlparse(u or "").path).suffix.lstrip(".").lower() or "jpg"
            if ext not in {"jpg", "jpeg", "png", "webp"}:
                ext = "jpg"
            return u, ext
    return None, "jpg"


class SafeRedirectHandler(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        next_req = super().redirect_request(req, fp, code, msg, headers, newurl)
        if next_req is not None and not is_trusted_cookie_host(newurl):
            next_req.remove_header("Cookie")
            next_req.unredirected_hdrs.pop("Cookie", None)
        return next_req


class ThreadsClient:
    def __init__(
        self,
        cookies: dict[str, str] | None = None,
        proxy: str | None = None,
        retries: int = 2,
        ig_api_base: str = "https://www.instagram.com",
        allow_loopback_cookies: bool = False,
    ) -> None:
        self.cookies = cookies or {}
        self.cookie_header = "; ".join(f"{k}={v}" for k, v in self.cookies.items() if k and v)
        self.retries = max(0, int(retries))
        self.ig_api_base = ig_api_base.rstrip("/")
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

    def fetch_html(self, url: str) -> tuple[str, str]:
        headers = {
            "User-Agent": DESKTOP_UA,
            "Accept": "text/html,application/xhtml+xml,*/*;q=0.8",
            "Sec-Fetch-Mode": "navigate",
        }
        if self.cookie_header and self._may_send_cookies(url):
            headers["Cookie"] = self.cookie_header
        last_err: Exception | None = None
        for attempt in range(self.retries + 1):
            try:
                req = urllib.request.Request(url, headers=headers)
                with self.opener.open(req, timeout=25) as resp:
                    return resp.read().decode("utf-8", errors="replace"), resp.geturl()
            except Exception as err:
                last_err = err
                if attempt < self.retries:
                    time.sleep(0.4 * (attempt + 1))
        raise RuntimeError(f"Threads request failed: {last_err}")

    def resolve_post(self, url: str) -> dict[str, Any]:
        html, final_url = self.fetch_html(url)
        m = re.search(r"/post/([A-Za-z0-9_-]+)", urllib.parse.urlparse(final_url).path)
        wanted_code = m.group(1) if m else None
        posts = iter_sjs_posts(html)
        post = next((p for p in posts if wanted_code and p.get("code") == wanted_code), None) or (posts[0] if posts else None)

        assets: list[dict[str, Any]] = []
        formats: list[dict[str, Any]] = []
        title = extract_meta(html, "og:title") or f"Threads {wanted_code or 'post'}"
        author: str | None = None
        code = wanted_code or "post"

        if post:
            code = str(post.get("code") or code)
            author = (post.get("user") or {}).get("username")
            cap = ((post.get("caption") or {}).get("text") or "").strip()
            if cap:
                title = cap.splitlines()[0][:80]
            carousel = post.get("carousel_media") or []
            if isinstance(carousel, list) and carousel:
                for idx, slide in enumerate(carousel):
                    u, ext = best_candidate_url(slide)
                    if u:
                        assets.append({"filename": f"{idx + 1:02d}.{ext}", "urls": [u]})
            elif post.get("video_versions"):
                for idx, v in enumerate(post.get("video_versions") or []):
                    u = normalize_https(v.get("url"))
                    if u:
                        formats.append(
                            {
                                "id": str(v.get("id") or f"v{idx + 1}"),
                                "ext": "mp4",
                                "width": v.get("width"),
                                "height": v.get("height"),
                                "video": "h264",
                                "audio": "aac",
                                "url": u,
                            }
                        )
                formats.sort(key=lambda f: f.get("height") or 0, reverse=True)
            else:
                u, ext = best_candidate_url(post)
                if u:
                    assets.append({"filename": f"01.{ext}", "urls": [u]})

        if not assets and not formats:
            og_vid = normalize_https(extract_meta(html, "og:video"))
            og_img = normalize_https(extract_meta(html, "og:image"))
            if og_vid:
                formats.append({"id": "og", "ext": "mp4", "video": "h264", "audio": "aac", "url": og_vid})
            elif og_img:
                assets.append({"filename": "01.jpg", "urls": [og_img]})

        if not assets and not formats:
            raise RuntimeError("Threads post contains no downloadable media (bind Threads cookies if login-walled)")

        if formats and not assets:
            return {
                "kind": "video",
                "code": code,
                "title": title,
                "author": author,
                "extractor": "Threads",
                "webpage_url": final_url,
                "formats": formats,
                "selected": formats[0]["id"],
            }
        return {
            "kind": "gallery",
            "code": code,
            "title": title,
            "author": author,
            "extractor": "Threads",
            "format": "original",
            "items": [a["filename"] for a in assets],
            "assets": assets,
            "webpage_url": final_url,
        }

    def download_file(self, urls: list[str], dest: Path, referer: str, rate_limit: int | None = None) -> Path:
        last_err: Exception | None = None
        for u in urls:
            for attempt in range(self.retries + 1):
                part = dest.with_suffix(dest.suffix + ".part")
                try:
                    req = urllib.request.Request(u, headers={"User-Agent": DESKTOP_UA, "Referer": referer})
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
        raise RuntimeError(f"failed to download Threads media: {last_err}")

    def verify_account(self) -> dict[str, Any]:
        uid = self.cookies.get("ds_user_id") or ""
        if not self.cookies or not uid.isdigit():
            raise RuntimeError("Threads cookies are missing ds_user_id/sessionid; paste logged-in Threads cookies")
        headers = {
            "User-Agent": DESKTOP_UA,
            "X-IG-App-ID": "238260118697367",
            "X-CSRFToken": self.cookies.get("csrftoken", ""),
            "Referer": "https://www.threads.com/",
            "Cookie": self.cookie_header,
        }
        req = urllib.request.Request(f"{self.ig_api_base}/api/v1/users/{uid}/info/", headers=headers)
        with self.opener.open(req, timeout=20) as resp:
            data = json.loads(resp.read().decode("utf-8", errors="replace"))
        user = data.get("user") or {}
        if not user.get("username"):
            raise RuntimeError("Threads cookies appear expired")
        return {
            "label": str(user.get("full_name") or user["username"]).strip(),
            "handle": str(user["username"]).strip(),
            "avatar_url": normalize_https(user.get("profile_pic_url")),
            "avatar_referer": "https://www.threads.com/",
            "folders": [],
        }

    def list_collection(self, url: str, limit: int) -> dict[str, Any]:
        limit = max(1, min(200, int(limit)))
        html, _ = self.fetch_html(url)
        posts = iter_sjs_posts(html)
        items: list[dict[str, Any]] = []
        for post in posts[:limit]:
            code = post["code"]
            user = (post.get("user") or {}).get("username") or "t"
            cap = ((post.get("caption") or {}).get("text") or "").strip()
            title = (cap.splitlines()[0][:80] if cap else "") or f"Threads {code}"
            is_vid = bool(post.get("video_versions")) and not post.get("carousel_media")
            items.append(
                {
                    "id": code,
                    "title": title,
                    "url": f"https://www.threads.com/@{user}/post/{code}",
                    "author": user,
                    "media_type": "video" if is_vid else "gallery",
                }
            )
        return {"title": "Threads", "total": len(items), "truncated": len(posts) > limit, "items": items}


def handle_request(req: dict[str, Any], client: ThreadsClient | None = None) -> dict[str, Any]:
    method = req.get("method")
    params = req.get("params") or {}
    if client is None:
        client = ThreadsClient(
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
            return {
                "title": work["title"],
                "author": work["author"],
                "extractor": work["extractor"],
                "webpage_url": work["webpage_url"],
                "formats": [{k: v for k, v in f.items() if k != "url"} for f in work["formats"]],
                "selected": work["selected"],
            }
        return {
            "title": work["title"],
            "author": work["author"],
            "extractor": work["extractor"],
            "format": "original",
            "items": work["items"],
            "webpage_url": work["webpage_url"],
        }
    if method == "download":
        work = client.resolve_post(params["url"])
        out_dir = Path(params["directory"])
        out_dir.mkdir(parents=True, exist_ok=True)
        rate_limit = params.get("rate_limit")
        safe = sanitize_filename(work["title"], fallback=f"threads_{work['code']}")
        saved: list[str] = []
        if work["kind"] == "gallery":
            folder = unique_path(out_dir, f"{safe}_{work['code']}")
            folder.mkdir(parents=True, exist_ok=True)
            for asset in work["assets"]:
                dest = unique_path(folder, asset["filename"])
                saved.append(str(client.download_file(asset["urls"], dest, work["webpage_url"], rate_limit)))
            return {"files": saved}
        chosen = work["formats"][0]
        dest = unique_path(out_dir, f"{safe}_{work['code']}.mp4")
        saved.append(str(client.download_file([chosen["url"]], dest, work["webpage_url"], rate_limit)))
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
