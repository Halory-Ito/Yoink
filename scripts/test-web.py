"""Run after vp run build and cargo build, with Python Playwright installed."""
import json, os, secrets, subprocess, sys, tempfile, threading
from pathlib import Path
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from functools import partial
from playwright.sync_api import sync_playwright, expect

cli = Path("target/debug/yoink").resolve()
with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
    token = secrets.token_hex(32)
    env = dict(os.environ, YOINK_HOME=tmp, YOINK_TOKEN=token)
    env.pop("YOINK_PLUGIN_DIR", None)
    Path(tmp, "sample.txt").write_text("sample")
    fixture = ThreadingHTTPServer(("127.0.0.1",0), partial(SimpleHTTPRequestHandler,directory=tmp))
    threading.Thread(target=fixture.serve_forever,daemon=True).start()
    url = f"http://127.0.0.1:{fixture.server_port}/sample.txt"
    with subprocess.Popen([cli,"serve","--port","0"],env=env,cwd=tmp,stderr=subprocess.PIPE,encoding="utf8") as service:
        try:
            base = service.stderr.readline().split()[-1].split("/api/")[0]
            browser = pw.chromium.launch()
            # Verify English system locale automatically renders English UI
            en_ctx = browser.new_context(locale="en-US")
            en_page = en_ctx.new_page()
            en_page.set_default_timeout(5000)
            en_page.goto(base)
            expect(en_page.get_by_text("Connect to local Yoink service")).to_be_visible()
            en_ctx.close()

            # Verify Chinese system locale automatically renders Chinese UI
            zh_ctx = browser.new_context(locale="zh-CN")
            page = zh_ctx.new_page()
            page.set_default_timeout(5000)
            page_errors = []
            page.on("pageerror", lambda e: page_errors.append(str(e)))
            page.goto(base)
            page.get_by_label("访问令牌").fill(token)
            page.get_by_text("连接 Yoink").click()
            page.get_by_label("下载链接").fill(url)
            page.get_by_role("button", name="设置").click()
            assert page.evaluate("document.documentElement.scrollHeight <= innerHeight")
            page.get_by_role("tab", name="浅色").click()
            assert page.evaluate("document.documentElement.dataset.theme") == "light"
            # Pick a real installed system font from the automatic local font list
            page.get_by_role("combobox", name="界面字体").click()
            first_installed = page.locator("[role='option']").nth(3)
            chosen_font_label = first_installed.inner_text()
            first_installed.click()
            expect(page.get_by_role("combobox", name="界面字体")).to_contain_text(chosen_font_label)
            # Enable clipboard watcher and verify it persists alongside light theme + font + config
            page.get_by_role("switch", name="剪贴板链接监听").click()
            # Save service config locally to config.toml (including low-code template & port)
            page.get_by_label("并发任务").fill("2")
            page.get_by_label("服务监听端口").fill("17890")
            page.get_by_role("button", name="平台 / 作者").click()
            expect(page.get_by_text("Bilibili/_Karaku/Sample_Video.mp4")).to_be_visible()
            page.get_by_role("button", name="保存配置").click()
            expect(page.get_by_text("已保存", exact=True)).to_be_visible()
            saved_toml = Path(tmp, "config.toml").read_text(encoding="utf-8")
            assert "concurrency = 2" in saved_toml
            assert "port = 17890" in saved_toml
            assert "{platform}/{author}/{title}.{ext}" in saved_toml
            # Test "跟随系统" appearance mode tab
            page.get_by_role("tab", name="跟随系统").nth(1).click()
            page.get_by_role("tab", name="浅色").click()
            # Simulate fresh browser / desktop restart (empty localStorage) and verify persistence
            fresh_ctx = browser.new_context(locale="zh-CN")
            fresh_page = fresh_ctx.new_page()
            fresh_page.set_default_timeout(5000)
            fresh_page.goto(base)
            fresh_page.get_by_label("访问令牌").fill(token)
            fresh_page.get_by_text("连接 Yoink").click()
            expect(fresh_page.locator("html")).to_have_attribute("data-theme", "light")
            fresh_page.get_by_role("button", name="设置").click()
            expect(fresh_page.get_by_role("combobox", name="界面字体")).to_contain_text(
                chosen_font_label
            )
            expect(fresh_page.get_by_label("并发任务")).to_have_value("2")
            expect(fresh_page.get_by_role("switch", name="剪贴板链接监听")).to_be_checked()
            fresh_ctx.close()
            # Disable clipboard watcher again and switch back to dark mode for the rest of the checks
            page.get_by_role("switch", name="剪贴板链接监听").click()
            page.get_by_role("tab", name="深色").click()
            assert page.evaluate("document.documentElement.dataset.theme") == "dark"
            # Enable askSavePath and verify save-path dialog saves into custom subfolder
            page.get_by_role("switch", name="下载时询问下载保存路径").click()
            page.get_by_role("button", name="下载队列").click()
            expect(page.get_by_label("下载链接")).to_have_value(url)
            page.get_by_role("combobox", name="下载插件").click()
            page.get_by_role("option", name="http").click()
            page.get_by_text("解析链接").click()
            expect(page.get_by_text("解析结果", exact=True)).to_be_visible()
            expect(page.get_by_text("sample.txt", exact=False)).to_be_visible()
            expect(page.get_by_text("文件大小", exact=True)).to_be_visible()
            expect(page.get_by_text("清晰度与质量选项", exact=True)).to_be_visible()
            expect(page.get_by_role("tab", name="原始文件")).to_be_visible()
            page.get_by_role("button", name="按所选清晰度下载").click()
            expect(page.get_by_role("dialog")).to_be_visible()
            custom_out = str(Path(tmp, "picked"))
            page.get_by_role("textbox", name="保存路径").fill(custom_out)
            page.get_by_role("button", name="开始下载").click()
            page.get_by_text("历史记录").click()
            expect(page.get_by_text("已完成", exact=True)).to_be_visible()
            assert Path(tmp, "picked", "sample.txt").read_text() == "sample"
            # Verify clear history confirmation dialog keeps downloaded file on disk
            page.get_by_role("button", name="清空历史").click()
            expect(page.get_by_role("dialog")).to_be_visible()
            page.get_by_role("button", name="确认清空").click()
            expect(page.get_by_text("暂无下载记录", exact=True)).to_be_visible()
            assert Path(tmp, "picked", "sample.txt").read_text() == "sample"
            # Verify hot-installing and removing a local plugin via the Plugins UI
            ui_plugin = Path(tmp, "ui_plug")
            ui_plugin.mkdir()
            Path(ui_plugin, "plugin.toml").write_text(
                f"id = 'uidemo'\ncommand = {json.dumps(sys.executable)}\ndomains = ['ui.example']\npriority = 3\n",
                encoding="utf-8",
            )
            page.get_by_role("button", name="插件").click()
            page.get_by_role("button", name="安装本地插件").click()
            expect(page.get_by_role("dialog")).to_be_visible()
            page.get_by_role("textbox", name="插件目录路径").fill(str(ui_plugin))
            page.get_by_role("button", name="注册并加载").click()
            expect(page.get_by_role("button", name="移除 uidemo")).to_be_visible()
            page.get_by_role("button", name="移除 uidemo").click()
            expect(page.get_by_role("button", name="移除 uidemo")).to_have_count(0)
            assert Path(ui_plugin, "plugin.toml").is_file()
            expect(page.get_by_label("下载链接")).to_have_attribute("autocomplete", "off")
            # Verify Accounts binding + Cascading platform menu + Batch paste + Batch inspect + Batch import UI
            page.get_by_role("button", name="账号与收藏", exact=True).click()
            # Test cascading dropdown menu (视频与音频 / 图片与社区 -> ArtStation)
            page.get_by_role("button", name="平台与预设").click()
            page.get_by_role("menuitem", name="图片与社区").hover()
            page.get_by_role("menuitem", name="ArtStation").click()
            expect(page.get_by_role("button", name="平台与预设")).to_contain_text("ArtStation")
            page.get_by_role("tab", name="平台账号").click()
            expect(page.locator("[data-account='bilibili'][data-bound='false']")).to_be_visible()
            page.get_by_role("button", name="绑定账号 Bilibili").click()
            expect(page.get_by_role("dialog")).to_be_visible()
            page.get_by_role("tab", name="粘贴 Cookie").click()
            page.get_by_label("Cookie 内容").fill("SESSDATA=demo_secret_token; DedeUserID=12345")
            page.get_by_role("button", name="保存", exact=True).click()
            expect(page.locator("[data-account='bilibili'][data-bound='true']")).to_be_visible()
            page.get_by_role("button", name="解绑 Bilibili").click()
            expect(page.locator("[data-account='bilibili'][data-bound='false']")).to_be_visible()

            page.get_by_role("tab", name="批量粘贴链接").click()
            page.get_by_label("批量链接（每行一条，支持 # 注释）").fill(f"{url}\n# comment\n{url}?v=2")
            page.get_by_role("button", name="载入链接列表").click()
            expect(page.get_by_text("已选 2 项", exact=True)).to_be_visible()
            page.get_by_role("button", name="批量解析所选").click()
            expect(page.get_by_text("已解析", exact=True).first).to_be_visible()
            page.get_by_role("button", name="批量导入队列 (2)").click()
            expect(page.get_by_role("dialog")).to_be_visible()
            batch_out = str(Path(tmp, "batch_out"))
            page.get_by_role("textbox", name="保存路径").fill(batch_out)
            page.get_by_role("button", name="开始下载").click()
            expect(page.get_by_text("已成功导入 2 个任务到下载队列", exact=True)).to_be_visible()

            page.set_viewport_size({"width": 375, "height": 740})
            for label in ["账号与收藏", "插件", "设置", "状态", "下载队列"]:
                page.get_by_role("button", name=label, exact=True).click()
                if label == "状态":
                    expect(page.locator("[data-platform='http'][data-status='ready']")).to_be_visible()
                assert page.evaluate("document.documentElement.scrollWidth<=innerWidth"), label
            assert not page_errors, page_errors
            page.get_by_label("断开连接").click()
            expect(page.get_by_label("访问令牌")).to_be_visible()
            zh_ctx.close()
            browser.close()
            print("Web checks passed")
        finally:
            service.terminate()
            fixture.shutdown()
