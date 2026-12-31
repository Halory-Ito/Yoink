"""Yoink JSON-RPC 2.0 external plugin for GitHub (Releases assets, repo zipball, Gists, raw blobs, account, collections)."""
from __future__ import annotations

import hashlib
import json
import re
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any

USER_AGENT = "Yoink-GitHub-Plugin/1.0"
API_BASE = "https://api.github.com"
RAW_BASE = "https://raw.githubusercontent.com"
TRUSTED_COOKIE_SUFFIXES = ("github.com", "githubusercontent.com")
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


def load_token_from_auth(auth: dict[str, Any] | None) -> str | None:
    if not isinstance(auth, dict):
        return None
    cookies_file = auth.get("cookies_file")
    if isinstance(cookies_file, str) and cookies_file.strip():
        cookies = load_netscape_cookies(Path(cookies_file))
        for key in ("token", "pat", "gh_token", "GITHUB_TOKEN"):
            val = (cookies.get(key) or "").strip()
            if val:
                return val
    return None


def sanitize_filename(name: str, fallback: str = "github") -> str:
    cleaned = re.sub(r'[<>:"/\\|?*\x00-\x1f\r\n]+', "_", (name or "").strip())
    cleaned = re.sub(r"\s+", " ", cleaned).strip(" .")
    cleaned = cleaned[:100].strip(" .")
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


class SafeRedirectHandler(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        next_req = super().redirect_request(req, fp, code, msg, headers, newurl)
        if next_req is not None and not is_trusted_cookie_host(newurl):
            next_req.remove_header("Authorization")
            next_req.unredirected_hdrs.pop("Authorization", None)
        return next_req


class GitHubClient:
    def __init__(
        self,
        token: str | None = None,
        proxy: str | None = None,
        retries: int = 2,
        api_base: str = API_BASE,
        raw_base: str = RAW_BASE,
    ) -> None:
        self.token = token
        self.retries = max(0, int(retries))
        self.api_base = api_base.rstrip("/")
        self.raw_base = raw_base.rstrip("/")

        handlers: list[Any] = [SafeRedirectHandler()]
        if proxy and proxy.strip().startswith(("http://", "https://")):
            handlers.append(urllib.request.ProxyHandler({"http": proxy.strip(), "https": proxy.strip()}))
        self.opener = urllib.request.build_opener(*handlers)

    def api_get(self, path: str) -> Any:
        url = f"{self.api_base}{path}"
        headers = {
            "User-Agent": USER_AGENT,
            "Accept": "application/vnd.github+json",
            "X-GitHub-Api-Version": "2022-11-28",
        }
        if self.token:
            headers["Authorization"] = f"Bearer {self.token}"
        last_err: Exception | None = None
        for attempt in range(self.retries + 1):
            try:
                req = urllib.request.Request(url, headers=headers)
                with self.opener.open(req, timeout=25) as resp:
                    return json.loads(resp.read().decode("utf-8", errors="replace"))
            except Exception as err:
                last_err = err
                if attempt < self.retries:
                    time.sleep(0.4 * (attempt + 1))
        raise RuntimeError(f"GitHub API request failed ({path}): {last_err}")

    def download_file(
        self,
        url: str,
        dest: Path,
        expected_sha256: str | None = None,
        rate_limit: int | None = None,
    ) -> Path:
        last_err: Exception | None = None
        for attempt in range(self.retries + 1):
            part = dest.with_suffix(dest.suffix + ".part")
            try:
                headers = {"User-Agent": USER_AGENT}
                if self.token and is_trusted_cookie_host(url):
                    headers["Authorization"] = f"Bearer {self.token}"
                req = urllib.request.Request(url, headers=headers)
                hasher = hashlib.sha256()
                transferred = 0
                started = time.monotonic()
                last_emit = 0.0
                with self.opener.open(req, timeout=60) as resp, part.open("wb") as out:
                    raw_len = resp.headers.get("Content-Length")
                    total = int(raw_len) if raw_len and raw_len.isdigit() else None
                    emit_progress(0, total)
                    while True:
                        chunk = resp.read(65536)
                        if not chunk:
                            break
                        out.write(chunk)
                        hasher.update(chunk)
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
                if expected_sha256 and hasher.hexdigest().lower() != expected_sha256.lower():
                    raise RuntimeError(f"SHA-256 mismatch for {dest.name}")
                part.replace(dest)
                return dest
            except Exception as err:
                last_err = err
                part.unlink(missing_ok=True)
                if attempt < self.retries:
                    time.sleep(0.5 * (attempt + 1))
        raise RuntimeError(f"failed to download GitHub asset: {last_err}")

    def resolve_target(self, url: str) -> dict[str, Any]:
        parsed = urllib.parse.urlparse(url)
        host = (parsed.hostname or "").lower()
        parts = [p for p in parsed.path.split("/") if p]

        # 1. Gist
        if host == "gist.github.com" and parts:
            gist_id = parts[-1]
            data = self.api_get(f"/gists/{urllib.parse.quote(gist_id)}")
            files = data.get("files") or {}
            assets = [
                {"filename": sanitize_filename(fname), "url": info["raw_url"], "sha256": None}
                for fname, info in files.items()
                if isinstance(info, dict) and info.get("raw_url")
            ]
            if not assets:
                raise RuntimeError("Gist has no downloadable files")
            return {
                "title": (data.get("description") or "").strip() or f"Gist {gist_id}",
                "author": (data.get("owner") or {}).get("login"),
                "extractor": "GitHub Gist",
                "folder": sanitize_filename(f"gist_{gist_id}"),
                "assets": assets,
                "webpage_url": data.get("html_url") or url,
            }

        # 2. Raw file directly
        if host == "raw.githubusercontent.com" and parts:
            fname = sanitize_filename(parts[-1], fallback="file")
            return {
                "title": fname,
                "author": parts[0] if parts else None,
                "extractor": "GitHub Raw",
                "folder": None,
                "assets": [{"filename": fname, "url": url, "sha256": None}],
                "webpage_url": url,
            }

        if len(parts) < 2:
            raise RuntimeError("expected a GitHub repository, release, blob, or gist URL")
        owner, repo = parts[0], parts[1].removesuffix(".git")

        # 3. Direct release asset download URL
        if len(parts) >= 6 and parts[2] == "releases" and parts[3] == "download":
            fname = sanitize_filename(urllib.parse.unquote(parts[-1]), fallback="asset")
            return {
                "title": f"{owner}/{repo} · {fname}",
                "author": owner,
                "extractor": "GitHub Release Asset",
                "folder": None,
                "assets": [{"filename": fname, "url": url, "sha256": None}],
                "webpage_url": url,
            }

        # 4. Blob -> raw file
        if len(parts) >= 5 and parts[2] == "blob":
            ref = parts[3]
            rel_path = "/".join(parts[4:])
            raw_url = f"{self.raw_base}/{owner}/{repo}/{ref}/{rel_path}"
            fname = sanitize_filename(parts[-1], fallback="file")
            return {
                "title": f"{owner}/{repo}: {rel_path}",
                "author": owner,
                "extractor": "GitHub File",
                "folder": None,
                "assets": [{"filename": fname, "url": raw_url, "sha256": None}],
                "webpage_url": url,
            }

        # 5. Releases (latest or specific tag)
        if len(parts) >= 3 and parts[2] == "releases":
            if len(parts) >= 5 and parts[3] == "tag":
                tag = urllib.parse.unquote(parts[4])
                rel = self.api_get(f"/repos/{owner}/{repo}/releases/tags/{urllib.parse.quote(tag)}")
            else:
                rel = self.api_get(f"/repos/{owner}/{repo}/releases/latest")
            tag_name = str(rel.get("tag_name") or "latest")
            assets = []
            for a in rel.get("assets") or []:
                dl_url = a.get("browser_download_url")
                if not dl_url:
                    continue
                digest = str(a.get("digest") or "")
                sha = digest.removeprefix("sha256:") if digest.startswith("sha256:") else None
                assets.append({"filename": sanitize_filename(a.get("name") or "asset"), "url": dl_url, "sha256": sha})
            if not assets and rel.get("zipball_url"):
                assets.append({"filename": f"{repo}-{tag_name}.zip", "url": rel["zipball_url"], "sha256": None})
            if not assets:
                raise RuntimeError("release contains no downloadable assets")
            return {
                "title": (rel.get("name") or "").strip() or f"{owner}/{repo} {tag_name}",
                "author": owner,
                "extractor": "GitHub Releases",
                "folder": sanitize_filename(f"{repo}_{tag_name}"),
                "assets": assets,
                "webpage_url": rel.get("html_url") or url,
            }

        # 6. Repository archive zipball
        repo_info = self.api_get(f"/repos/{owner}/{repo}")
        branch = repo_info.get("default_branch") or "main"
        zip_url = f"{self.api_base}/repos/{owner}/{repo}/zipball/{urllib.parse.quote(branch)}"
        return {
            "title": f"{owner}/{repo} ({branch})",
            "author": owner,
            "extractor": "GitHub Repository",
            "folder": None,
            "assets": [{"filename": sanitize_filename(f"{repo}-{branch}.zip"), "url": zip_url, "sha256": None}],
            "webpage_url": repo_info.get("html_url") or url,
        }

    def verify_account(self) -> dict[str, Any]:
        if not self.token:
            raise RuntimeError("GitHub verification expects `token=ghp_...` (Personal Access Token) in Cookie text")
        user = self.api_get("/user")
        if not isinstance(user, dict) or not user.get("login"):
            raise RuntimeError("GitHub token invalid or expired")
        return {
            "label": str(user.get("name") or user["login"]).strip(),
            "handle": str(user["login"]).strip(),
            "avatar_url": user.get("avatar_url"),
            "avatar_referer": "https://github.com/",
            "folders": [],
        }

    def list_collection(self, url: str, limit: int) -> dict[str, Any]:
        limit = max(1, min(100, int(limit)))
        parsed = urllib.parse.urlparse(url)
        parts = [p for p in parsed.path.split("/") if p]
        qs = urllib.parse.parse_qs(parsed.query)
        tab = (qs.get("tab") or [""])[0].lower()

        # Repo releases list
        if len(parts) >= 3 and parts[2] == "releases":
            owner, repo = parts[0], parts[1]
            rels = self.api_get(f"/repos/{owner}/{repo}/releases?per_page={limit}")
            items = [
                {
                    "id": str(r.get("id") or r.get("tag_name")),
                    "title": (r.get("name") or r.get("tag_name") or "Release").strip(),
                    "url": r.get("html_url") or f"https://github.com/{owner}/{repo}/releases/tag/{r.get('tag_name')}",
                    "author": owner,
                    "media_type": "file",
                }
                for r in rels[:limit]
                if isinstance(r, dict)
            ]
            return {"title": f"{owner}/{repo} Releases", "total": len(items), "truncated": len(rels) >= limit, "items": items}

        # User stars or repos
        if parts:
            handle = parts[0]
            if tab == "stars":
                repos = self.api_get(f"/users/{urllib.parse.quote(handle)}/starred?per_page={limit}")
                title = f"GitHub · {handle} Stars"
            else:
                repos = self.api_get(f"/users/{urllib.parse.quote(handle)}/repos?sort=updated&per_page={limit}")
                title = f"GitHub · {handle} Repositories"
            items = [
                {
                    "id": str(r.get("id") or r.get("full_name")),
                    "title": str(r.get("full_name") or r.get("name")),
                    "url": r.get("html_url") or f"https://github.com/{r.get('full_name')}",
                    "author": (r.get("owner") or {}).get("login"),
                    "media_type": "file",
                }
                for r in repos[:limit]
                if isinstance(r, dict)
            ]
            return {"title": title, "total": len(items), "truncated": len(repos) >= limit, "items": items}

        raise RuntimeError("unsupported GitHub collection URL")


def handle_request(req: dict[str, Any], client: GitHubClient | None = None) -> dict[str, Any]:
    method = req.get("method")
    params = req.get("params") or {}
    if client is None:
        client = GitHubClient(
            token=load_token_from_auth(params.get("auth")),
            proxy=params.get("proxy"),
            retries=params.get("retries", 2),
        )
    if method == "verify_account":
        return client.verify_account()
    if method == "list_collection":
        return client.list_collection(params["url"], params.get("limit", 50))
    if method == "inspect":
        target = client.resolve_target(params["url"])
        return {
            "title": target["title"],
            "author": target["author"],
            "extractor": target["extractor"],
            "format": "original",
            "items": [a["filename"] for a in target["assets"]],
            "webpage_url": target["webpage_url"],
        }
    if method == "download":
        target = client.resolve_target(params["url"])
        out_dir = Path(params["directory"])
        out_dir.mkdir(parents=True, exist_ok=True)
        rate_limit = params.get("rate_limit")
        dest_dir = unique_path(out_dir, target["folder"]) if target["folder"] and len(target["assets"]) > 1 else out_dir
        dest_dir.mkdir(parents=True, exist_ok=True)
        saved = []
        for asset in target["assets"]:
            dest = unique_path(dest_dir, asset["filename"])
            saved.append(str(client.download_file(asset["url"], dest, asset.get("sha256"), rate_limit)))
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
