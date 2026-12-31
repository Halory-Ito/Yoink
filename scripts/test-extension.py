"""Verify the Chromium MV3 extension against a live loopback Yoink service."""
import os
import secrets
import subprocess
import tempfile
import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from playwright.sync_api import expect, sync_playwright

cli = Path("target/debug/yoink").resolve()
ext_dir = Path("apps/extension").resolve()

with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
    token = secrets.token_hex(32)
    home = Path(tmp, "home")
    downloads = Path(tmp, "downloads")
    profile = Path(tmp, "profile")
    downloads.mkdir()
    fixture_dir = Path(tmp, "fixture")
    fixture_dir.mkdir()
    Path(fixture_dir, "sample.txt").write_text("from-extension", encoding="utf-8")

    env = dict(os.environ, YOINK_HOME=str(home), YOINK_TOKEN=token)
    env.pop("YOINK_PLUGIN_DIR", None)

    fixture = ThreadingHTTPServer(
        ("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=str(fixture_dir))
    )
    threading.Thread(target=fixture.serve_forever, daemon=True).start()
    sample_url = f"http://127.0.0.1:{fixture.server_port}/sample.txt"

    with subprocess.Popen(
        [cli, "serve", "--port", "0"],
        env=env,
        cwd=str(downloads),
        stderr=subprocess.PIPE,
        encoding="utf-8",
    ) as service:
        context = None
        try:
            ready = service.stderr.readline()
            assert ready.startswith("Yoink API "), ready
            base = ready.split()[-1].split("/api/")[0]

            context = pw.chromium.launch_persistent_context(
                str(profile),
                channel="chromium",
                headless=True,
                args=[
                    f"--disable-extensions-except={ext_dir}",
                    f"--load-extension={ext_dir}",
                ],
            )
            sw = (
                context.service_workers[0]
                if context.service_workers
                else context.wait_for_event("serviceworker", timeout=10000)
            )
            ext_id = sw.url.split("/")[2]

            popup = context.new_page()
            popup.set_default_timeout(8000)
            errors = []
            popup.on("pageerror", lambda err: errors.append(str(err)))
            popup.goto(f"chrome-extension://{ext_id}/popup.html")

            # Reject remote non-loopback server URLs
            popup.locator("#server-input").fill("http://example.com:7890")
            popup.locator("#token-input").fill(token)
            popup.locator("#save-btn").click()
            expect(popup.locator("#setup-error")).to_contain_text("127.0.0.1")

            # Connect to loopback Yoink service
            popup.locator("#server-input").fill(base)
            popup.locator("#token-input").fill(token)
            popup.locator("#save-btn").click()
            expect(popup.locator("#main-view")).to_be_visible()
            expect(popup.locator("#plugin-select option[value='http']")).to_be_attached()

            # Inspect and submit a real download
            popup.locator("#url-input").fill(sample_url)
            popup.locator("#resolve-btn").click()
            expect(popup.locator("#preview-box")).to_contain_text("sample.txt")

            popup.locator("#send-btn").click()
            expect(popup.locator("#status-msg")).to_contain_text("已加入下载队列")

            # Wait for completion and verify file contents + recent tasks view
            for _ in range(40):
                popup.locator("#refresh-btn").click()
                if popup.locator("#task-list").inner_text().find("已完成") != -1:
                    break
                popup.wait_for_timeout(150)
            expect(popup.locator("#task-list")).to_contain_text("sample.txt")
            expect(popup.locator("#task-list")).to_contain_text("已完成")
            assert Path(downloads, "sample.txt").read_text(encoding="utf-8") == "from-extension"

            # Verify popup has no horizontal overflow
            assert popup.evaluate("document.documentElement.scrollWidth <= innerWidth")

            # Disconnect clears saved credentials
            popup.locator("#settings-btn").click()
            popup.locator("#disconnect-btn").click()
            expect(popup.locator("#setup-view")).to_be_visible()
            assert not errors, errors
            print("Extension E2E checks passed")
        finally:
            if context is not None:
                context.close()
            service.terminate()
            fixture.shutdown()
