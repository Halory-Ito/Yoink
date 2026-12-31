"""Run against a disposable Yoink instance and a loopback HTTP fixture."""
import json
import os
import secrets
import subprocess
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen

cli = Path("target/debug/yoink").resolve()
token = secrets.token_hex(32)
headers = {"Authorization": f"Bearer {token}", "Content-Type": "application/json"}
gate = threading.Event()


class Fixture(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/hold":
            gate.wait(10)
        if self.path == "/avatar.png":
            png = b"\x89PNG\r\n\x1a\n" + b"\x00" * 16
            self.send_response(200)
            self.send_header("Content-Type", "image/png")
            self.send_header("Content-Length", str(len(png)))
            self.end_headers()
            self.wfile.write(png)
            return
        try:
            self.send_response(200)
            self.send_header("Content-Length", "3")
            self.end_headers()
            self.wfile.write(b"abc")
        except ConnectionError:
            pass


def api(path, method="GET", body=None, status=200, auth=True):
    data = json.dumps(body).encode() if body is not None else None
    req = Request(base + path, data, headers if auth else {}, method=method)
    try:
        with urlopen(req, timeout=5) as response:
            assert response.status == status
            return json.load(response)
    except HTTPError as error:
        assert error.code == status, (error.code, error.read())


def wait_for(task, state):
    for _ in range(100):
        record = api(f"/tasks/{task}")
        if record["state"] == state:
            return record
        time.sleep(0.05)
    raise AssertionError(record)


with tempfile.TemporaryDirectory() as tmp:
    env = dict(os.environ, YOINK_HOME=tmp, YOINK_TOKEN=token)
    env.pop("YOINK_PLUGIN_DIR", None)
    Path(tmp, "config.toml").write_text('directory="downloads"\n')
    fixture = ThreadingHTTPServer(("127.0.0.1", 0), Fixture)
    threading.Thread(target=fixture.serve_forever, daemon=True).start()
    url = f"http://127.0.0.1:{fixture.server_port}"
    with subprocess.Popen([cli, "serve", "--port", "0"], env=env, cwd=tmp,
                          stderr=subprocess.PIPE, encoding="utf-8") as service:
        try:
            ready = service.stderr.readline()
            assert ready.startswith("Yoink API "), ready
            base = ready.split()[-1]
            api("/tasks", status=401, auth=False)
            assert "/events" in api("/openapi.json")["paths"]
            api("/tasks/999", status=404)
            assert "http" in api("/plugins")
            details = api("/plugins/details")
            assert any(p["id"] == "http" and p["kind"] == "builtin" for p in details)
            # Hot-install, reload, and hot-remove a local plugin without restarting the service
            hot_plugin = Path(tmp, "hot_plug")
            hot_plugin.mkdir()
            Path(hot_plugin, "plugin.toml").write_text(
                f"id = 'hotdemo'\ncommand = {json.dumps(sys.executable)}\ndomains = ['hot.example']\npriority = 5\n",
                encoding="utf-8",
            )
            installed = api("/plugins/install", "POST", {"path": str(hot_plugin)})
            assert installed["id"] == "hotdemo" and "hotdemo" in api("/plugins")
            assert any(p["id"] == "hotdemo" for p in api("/plugins/reload", "POST"))
            api("/plugins/hotdemo", "DELETE")
            assert "hotdemo" not in api("/plugins")
            assert Path(hot_plugin, "plugin.toml").is_file()
            assert api("/config")["directory"] == "downloads"
            fonts = api("/fonts")
            assert isinstance(fonts, list) and len(fonts) > 0 and "family" in fonts[0]
            cookies_file = Path(tmp, "cookies.txt")
            cookies_file.write_text("# Netscape HTTP Cookie File\n", encoding="utf-8")
            updated_cfg = api(
                "/config",
                "PUT",
                {
                    "directory": "downloads",
                    "concurrency": 2,
                    "retries": 3,
                    "quality": "1080p",
                    "proxy": "http://127.0.0.1:7890",
                    "video_cookies": str(cookies_file),
                },
            )
            assert updated_cfg["concurrency"] == 2 and updated_cfg["proxy"] == "http://127.0.0.1:7890"
            assert "concurrency = 2" in Path(tmp, "config.toml").read_text(encoding="utf-8")
            authed_status = api("/status")
            assert any(p["id"] == "youtube" and p["auth_configured"] for p in authed_status["platforms"])
            # Reject invalid proxy scheme and missing cookies file
            api(
                "/config",
                "PUT",
                {"directory": "downloads", "concurrency": 1, "retries": 2, "quality": "best", "proxy": "ftp://127.0.0.1:21"},
                status=400,
            )
            api(
                "/config",
                "PUT",
                {"directory": "downloads", "concurrency": 1, "retries": 2, "quality": "best", "video_cookies": str(Path(tmp, "missing.txt"))},
                status=400,
            )
            # Reject unsafe path traversal template and excessive rate limit
            api(
                "/config",
                "PUT",
                {"directory": "downloads", "concurrency": 1, "retries": 2, "quality": "best", "output_template": "../escape.mp4"},
                status=400,
            )
            api(
                "/config",
                "PUT",
                {"directory": "downloads", "concurrency": 1, "retries": 2, "quality": "best", "rate_limit_kbps": 9999999},
                status=400,
            )
            # Save valid rate limit and output template
            limited = api(
                "/config",
                "PUT",
                {
                    "directory": "downloads",
                    "concurrency": 1,
                    "retries": 2,
                    "quality": "best",
                    "rate_limit_kbps": 5120,
                    "output_template": "{platform}/{author}/{title}.{ext}",
                    "port": 17890,
                },
            )
            assert (
                limited["rate_limit_kbps"] == 5120
                and limited["output_template"] == "{platform}/{author}/{title}.{ext}"
                and limited["port"] == 17890
            )
            api(
                "/config",
                "PUT",
                {"directory": "downloads", "concurrency": 1, "retries": 2, "quality": "best"},
            )
            prefs = api(
                "/preferences",
                "PUT",
                {
                    "language": "zh-CN",
                    "mode": "light",
                    "brand": "#539df5",
                    "radius": "rounded",
                    "font": fonts[0]["family"],
                    "scale": 110,
                    "notifications": False,
                    "nativeTitlebar": True,
                    "askSavePath": True,
                },
            )
            assert prefs["mode"] == "light" and prefs["nativeTitlebar"] is True
            assert prefs["askSavePath"] is True
            assert api("/preferences")["font"] == fonts[0]["family"]
            assert api("/window")["supported"] is False
            status_report = api("/status")
            assert any(t["id"] == "http" and t["status"] == "ready" for t in status_report["tools"])
            assert any(p["id"] == "http" and p["status"] == "ready" for p in status_report["platforms"])
            assert Path(tmp, "preferences.json").is_file()
            # Account binding, secret redaction, verification, and cleanup
            accounts = api("/accounts")
            assert len(accounts) == 21 and all(not a["bound"] for a in accounts)
            bound_bili = api(
                "/accounts/bilibili",
                "PUT",
                {
                    "kind": "cookie_text",
                    "secret": "Cookie: SESSDATA=topsecret123; DedeUserID=42",
                    "label": "Bili Main",
                    "handle": "42",
                },
            )
            assert bound_bili["bound"] and bound_bili["cookie_count"] == 2 and bound_bili["has_avatar"] is False
            api("/accounts/bilibili/avatar", status=404)
            assert "topsecret123" not in json.dumps(api("/accounts"))
            assert Path(tmp, "cookies", "bilibili.txt").is_file()
            bili_status = api("/status")["platforms"]
            assert any(p["id"] == "bilibili" and p["auth_configured"] for p in bili_status)
            assert any(p["id"] == "youtube" and not p["auth_configured"] for p in bili_status)
            bound_yt = api(
                "/accounts/youtube",
                "PUT",
                {"kind": "browser", "browser": "edge", "profile": "Default", "label": "Edge"},
            )
            assert bound_yt["bound"] and bound_yt["browser"] == "edge"
            bound_pixiv = api(
                "/accounts/pixiv",
                "PUT",
                {"kind": "pixiv_token", "secret": "pixiv_secret_refresh_token_123456"},
            )
            assert bound_pixiv["bound"] and "pixiv_secret_refresh_token_123456" not in json.dumps(bound_pixiv)
            assert Path(tmp, "cookies", "pixiv.json").is_file()
            api("/accounts/bilibili", "DELETE")
            api("/accounts/youtube", "DELETE")
            api("/accounts/pixiv", "DELETE")
            assert not Path(tmp, "cookies", "bilibili.txt").exists()
            assert not Path(tmp, "cookies", "pixiv.json").exists()
            # External JSON-RPC plugin with account + collection capabilities
            ext_plug = Path(tmp, "ext_acct_plug")
            ext_plug.mkdir()
            Path(ext_plug, "main.py").write_text(
                f"""import json, sys
from pathlib import Path
req = json.loads(sys.stdin.read())
m = req.get("method")
p = req.get("params") or {{}}
cf = (p.get("auth") or {{}}).get("cookies_file")
assert cf and "ext_secret_cookie" in Path(cf).read_text(encoding="utf-8")
if m == "verify_account":
    res = {{"label": "中文用户 淘汰", "handle": "u777", "avatar_url": {json.dumps(url + "/avatar.png")}, "folders": []}}
elif m == "list_collection":
    res = {{"title": "Ext Likes", "total": 1, "truncated": False, "items": [{{"id": "item1", "title": "测试片段 🎵", "url": "https://extacct.example/v/1", "author": "Author A", "media_type": "video"}}]}}
else:
    res = {{"files": []}}
print(json.dumps({{"jsonrpc": "2.0", "id": req.get("id", 1), "result": res}}, ensure_ascii=False))
""",
                encoding="utf-8",
            )
            Path(ext_plug, "plugin.toml").write_text(
                f"id = 'extacct'\n"
                f"name = 'Ext Demo'\n"
                f"command = {json.dumps(sys.executable)}\n"
                f"args = ['main.py']\n"
                f"domains = ['extacct.example']\n"
                f"cookie_domains = ['.extacct.example']\n"
                f"capabilities = ['inspect', 'download', 'account', 'collection']\n"
                f"priority = 9\n"
                f"[[presets]]\n"
                f"id = 'liked'\n"
                f"label = 'Demo Liked'\n"
                f"url = 'https://extacct.example/liked'\n",
                encoding="utf-8",
            )
            ext_installed = api("/plugins/install", "POST", {"path": str(ext_plug)})
            assert ext_installed["name"] == "Ext Demo" and "account" in ext_installed["capabilities"]
            accounts_with_ext = api("/accounts")
            ext_acct = next((a for a in accounts_with_ext if a["platform"] == "extacct"), None)
            assert ext_acct is not None and ext_acct["name"] == "Ext Demo"
            assert ext_acct["presets"][0]["label"] == "Demo Liked"
            bound_ext = api(
                "/accounts/extacct",
                "PUT",
                {"kind": "cookie_text", "secret": "userId=u777; sid=ext_secret_cookie"},
            )
            assert bound_ext["bound"] and "ext_secret_cookie" not in json.dumps(bound_ext)
            verified_ext = api("/accounts/extacct/verify", "POST")
            assert verified_ext["ok"] and verified_ext["username"] == "中文用户 淘汰" and verified_ext["uid"] == "u777"
            assert verified_ext["account"]["has_avatar"] is True
            with urlopen(Request(base + "/accounts/extacct/avatar", headers=headers), timeout=5) as av_resp:
                assert av_resp.status == 200 and av_resp.read().startswith(b"\x89PNG")
            ext_list = api(
                "/collections/fetch",
                "POST",
                {"url": "https://extacct.example/liked", "platform": "extacct", "limit": 10},
            )
            assert ext_list["plugin"] == "extacct" and len(ext_list["items"]) == 1
            assert ext_list["items"][0]["title"] == "测试片段 🎵"
            # Verify external JSON-RPC streaming progress notification updates task cleanly
            Path(ext_plug, "main.py").write_text(
                f"""import json, sys
from pathlib import Path
req = json.loads(sys.stdin.buffer.read().decode("utf-8"))
m = req.get("method")
p = req.get("params") or {{}}
if m == "download":
    out = Path(p["directory"]) / "prog.png"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(b"\\x89PNG\\r\\n\\x1a\\n" + b"\\x00" * 16)
    sys.stdout.buffer.write((json.dumps({{"jsonrpc":"2.0","method":"progress","params":{{"bytes":12,"total":24}}}}) + "\\n").encode())
    sys.stdout.buffer.write((json.dumps({{"jsonrpc":"2.0","method":"progress","params":{{"bytes":24,"total":24}}}}) + "\\n").encode())
    sys.stdout.buffer.flush()
    res = {{"files": [str(out)]}}
else:
    res = {{"items": ["prog.png"]}}
sys.stdout.buffer.write((json.dumps({{"jsonrpc":"2.0","id":req.get("id",1),"result":res}}) + "\\n").encode())
sys.stdout.buffer.flush()
""",
                encoding="utf-8",
            )
            prog_task = api("/tasks", "POST", {"url": "https://extacct.example/v/1"})["id"]
            wait_for(prog_task, "completed")
            with urlopen(Request(f"{base}/tasks/{prog_task}/thumbnail", headers=headers), timeout=5) as pth:
                assert pth.status == 200 and pth.read().startswith(b"\x89PNG")
            api(f"/tasks/{prog_task}/record", "DELETE")
            assert not Path(tmp, "thumbnails", f"{prog_task}.png").exists()
            api("/accounts/extacct", "DELETE")
            api("/plugins/extacct", "DELETE")
            assert len(api("/accounts")) == 21
            # Collection fetch & batch inspect on local fixture
            fetched = api("/collections/fetch", "POST", {"url": url + "/test", "limit": 10})
            assert fetched["plugin"] == "http" and len(fetched["items"]) == 1
            batch_inspected = api(
                "/collections/inspect-batch",
                "POST",
                {"items": [{"url": url + "/test"}, {"url": "file:///nope"}]},
            )
            assert len(batch_inspected["results"]) == 2
            assert batch_inspected["results"][0]["ok"] is True
            assert batch_inspected["results"][1]["ok"] is False
            api("/tasks", "POST", {"url": "file:///tmp"}, 400)
            assert api("/resolve", "POST", {"url": url+"/test"})["resource"]["size"] == 3
            assert api("/tasks") == []
            # Batch import (mixed valid + invalid; 1080p normalizes cleanly for HTTP item)
            batch_res = api(
                "/tasks/batch",
                "POST",
                {"items": [{"url": url + "/avatar.png", "quality": "1080p"}, {"url": "file:///bad"}]},
            )
            assert len(batch_res["created"]) == 1 and len(batch_res["failed"]) == 1
            batch_task_id = batch_res["created"][0]["id"]
            wait_for(batch_task_id, "completed")
            # Completed image download serves cover thumbnail and cleans up on clear_history
            with urlopen(Request(f"{base}/tasks/{batch_task_id}/thumbnail", headers=headers), timeout=5) as th_resp:
                assert th_resp.status == 200 and th_resp.read().startswith(b"\x89PNG")
            api("/history", "DELETE")
            assert api("/tasks") == []
            assert not Path(tmp, "thumbnails", f"{batch_task_id}.png").exists()
            with urlopen(Request(base+"/events", headers=headers), timeout=5) as events:
                task = api("/tasks", "POST", {"url": url+"/hold"})["id"]
                wait_for(task, "running")
                api(f"/tasks/{task}/pause", "POST")
                wait_for(task, "paused")
                time.sleep(0.4)
                api(f"/tasks/{task}/resume", "POST")
                wait_for(task, "running")
                api(f"/tasks/{task}", "DELETE")
                wait_for(task, "cancelled")
                api(f"/tasks/{task}/resume", "POST", status=409)
                subprocess.run([cli, url+"/test", "--enqueue"], cwd=tmp, env=env,
                               check=True, timeout=5)
                record = wait_for(task+1, "completed")
                assert Path(record["result"]["path"]).read_bytes() == b"abc"
                seen = []
                for line in events:
                    if line.startswith(b"data:"):
                        event = json.loads(line[5:])
                        seen.append(event)
                        if event.get("state") == "completed":
                            break
                assert any("bytes" in e for e in seen)
                assert any(e.get("state") == "cancelled" for e in seen)
                assert api(f"/tasks?before={task+1}")[0]["id"] == task
                # History deletion endpoints keep downloaded file intact
                api(f"/tasks/{task}/record", "DELETE")
                assert api(f"/tasks/{task}", status=404) is None
                cleared = api("/history", "DELETE")
                assert cleared["deleted"] == 1
                assert api("/tasks") == []
                assert Path(record["result"]["path"]).read_bytes() == b"abc"
        finally:
            gate.set()
            service.terminate()
            fixture.shutdown()
    print("API and SSE checks passed")
