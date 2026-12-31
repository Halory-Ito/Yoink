# Yoink! Browser Extension (Chromium MV3)

Send links, media, and the current page directly to your local Yoink service.

## Permissions & Privacy

- `activeTab`: reads the active tab URL **only** when you click the extension icon or use the context menu.
- `storage`: stores your local server address and Bearer token in `chrome.storage.local` only (never synced).
- `contextMenus`: adds a **发送到 Yoink!** right-click menu item for pages, links, images, videos, and audio.
- `host_permissions`: restricted strictly to `http://127.0.0.1/*` and `http://localhost/*`.

## Load unpacked in Chrome / Edge / Brave

1. Start Yoink locally:

   ```powershell
   $env:YOINK_TOKEN = python -c "import secrets; print(secrets.token_hex(32))"
   cargo run -- serve --port 7890
   ```

   (Or launch the Yoink desktop app with `YOINK_TOKEN` set, which also listens on `http://127.0.0.1:7890`.)

2. Open `chrome://extensions` (or `edge://extensions`), enable **Developer mode**, click **Load unpacked**, and select `apps/extension`.
3. Click the **Yoink!** toolbar icon, enter `http://127.0.0.1:7890` and your `YOINK_TOKEN`, and click **连接并保存**.

## Package a release zip

Build a reproducible Chromium store/release zip (`dist/yoink-extension-v<version>.zip`) excluding TypeScript dev declarations and docs:

```sh
python scripts/package-extension.py
```

Run `python scripts/package-extension.py --check` to validate packaging in a temporary directory without writing `dist/`.
