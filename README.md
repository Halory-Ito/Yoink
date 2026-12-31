# Yoink!

[简体中文](README.zh-CN.md)

Yoink is a local-first downloader built around a shared Rust core with a CLI,
authenticated local REST/SSE service, embedded Web UI, Tauri 2 desktop app,
Chromium MV3 browser extension, and JSON-RPC plugin ecosystem.

## Run

Use stable Rust with Cargo and edition 2024 support. From the repository root, run

```sh
cargo run -- --help
cargo run -- --version
cargo run -- doctor
cargo run -- "https://www.rfc-editor.org/rfc/rfc9110.txt" --info --json
cargo run -- "https://www.rfc-editor.org/rfc/rfc9110.txt" -o downloads
cargo run -- -i urls.txt -o downloads --json
```

Batch input takes one URL per UTF-8 line and skips blanks and `#` comments.
Invalid URLs and unknown plugins are reported before valid items run. The queue
stores the selected plugin ID so routing stays consistent across restarts.
Items run sequentially by default. Any failure produces a nonzero final exit status.
`--json` emits one JSON record per item.

## Queue and history

```sh
cargo run -- config --init
cargo run -- -i urls.txt -j 3
cargo run -- -i urls.txt --enqueue
cargo run -- tasks list --json
cargo run -- tasks run -j 3
cargo run -- tasks pause 1
cargo run -- tasks resume 1
cargo run -- tasks cancel 2
cargo run -- history --json
```

One runner owns a data directory. Pause or cancel from another terminal.
After the runner exits, resume a paused or failed ID. Run `tasks run` after
an interruption to process a snapshot of queued and abandoned tasks. Media
resume depends on the tool. Recovery can repeat a transfer. Cancellation
leaves files on disk. Concurrent JSON results include the zero-based index
and task ID in completion order.

`config --init` creates `~/.yoink/config.toml` without overwriting it.
Supported settings include `directory`, `concurrency` (1–32), `retries` (0–20),
`quality`, `port` (1–65535), `proxy` (`http`/`https`/`socks5`/`socks5h`),
`video_cookies`, `gallery_config`, `rate_limit_kbps`, and `output_template`
(relative placeholders such as `{platform}/{author}/{date}_{title}.{ext}`). CLI
flags override defaults. Jobs capture options and absolute output paths at
enqueue. Protect `tasks.sqlite3` in the same directory. Unfinished and failed
jobs store full URLs in plain text, including query tokens. Completion or
cancellation clears request fields. History retains host, state, timestamp and
successful results. Inspections bypass the queue.

## Local API

```sh
export YOINK_TOKEN="$(python -c 'import secrets; print(secrets.token_hex(32))')"
cargo run -- serve --port 7890
```

The foreground service binds to loopback, serves the embedded Web UI (built via
`vp run build`), and immediately runs pending jobs. Use `--enqueue` from another
terminal. While the service holds the runner lock, resume jobs through the API,
Web UI, or extension. API downloads use the configured directory, which defaults
to the working directory. Keep the token private and do not expose the port.
Authorized clients can request local network URLs and run trusted plugins.

Send `Authorization: Bearer <token>` to all endpoints under
`http://127.0.0.1:7890/api/v1` (tasks, history deletion/open/reveal, live plugin
install/remove/reload, config, preferences, system fonts, platform status &
connectivity probe, dependency install/update, and desktop window controls).
POST JSON such as `{"url":"https://www.rfc-editor.org/rfc/rfc9110.txt"}` to
`/resolve` or `/tasks` (with optional `quality`, `plugin`, `directory`,
`audio_only`, `subtitles`, and `thumbnail`). Read
[OpenAPI](docs/openapi.json) or use the
[TypeScript client](apps/web/src/lib/yoink-client.ts). Refresh the task list
after SSE reconnects or a `resync` event. The stream has no replay.

## Media and plugins

```sh
cargo run -- deps install
cargo run -- plugin list --json
cargo run -- plugin info yt-dlp
cargo run -- plugin install /path/to/plugin
cargo run -- plugin remove example
cargo run -- plugin resolve "https://x.com/user/status/123"
cargo run -- "https://www.youtube.com/watch?v=VIDEO_ID" --list-formats
cargo run -- "https://www.youtube.com/watch?v=VIDEO_ID" -q 1080p -o downloads
cargo run -- "https://www.pixiv.net/artworks/ARTWORK_ID" --info --json
```

Replace IDs with content you have permission to download. YouTube, Bilibili,
TikTok, Vimeo, Reddit, SoundCloud, Bandcamp, Twitch, and Niconico use yt-dlp.
Pixiv, X, Instagram, Pinterest, Bluesky, Tumblr, ArtStation, DeviantArt,
Flickr, Danbooru, Yande.re, and Gelbooru use gallery-dl. Other hosts fall back
to HTTP. Override with `--plugin http`, `--plugin yt-dlp` or `--plugin gallery-dl`.
Video heights are upper bounds. FFmpeg merges separate streams.
`plugin install` only validates and records local directories
in `~/.yoink/plugins.toml` without executing scripts, and `plugin remove`
unregisters them without deleting files. See
[plugin setup and protocol](docs/plugins.md),
[examples/plugins/echo](examples/plugins/echo/README.md), and the 8 ready-to-use
JSON-RPC plugins in [plugins/README.md](plugins/README.md) (Kuaishou,
Xiaohongshu, Weibo, Douyin, Threads, GitHub, Spotify compliant metadata, and
WeChat/Zhihu/generic Web-Media).

## HTTP transfers

`--info`, `--dry-run` and `--list-formats` inspect response headers without
saving files. Direct links offer one format, so `-q best` and `-q original` agree.

Transient failures get two retries by default. Set `--retries` to adjust.
After Ctrl+C, repeat the command in the same directory to resume with a
strong ETag, known length and Range support. Otherwise the transfer restarts.
Name collisions get numbered suffixes. Every download reports SHA-256.
Use `--sha256` with an expected digest to reject a mismatched single file.

## Web, Desktop, and Browser Extension

### Web (`apps/web`)

Built with [Vite+](https://viteplus.dev/guide/), React 19, TanStack Query,
Tailwind CSS v4, and shadcn/ui. Includes per-platform local account binding
(browser cookies, Netscape cookie files, pasted cookies, Pixiv OAuth token, and
gallery-dl configs), personal collection/favorites/bookmarks fetching (including
Bilibili favorite folder discovery), batch inspection and batch queue import,
detailed media inspection with embedded quality/audio-only/subtitle/thumbnail
options, live HTTP and media SSE progress, ask-before-download path dialog,
optional clipboard URL watcher, history record management (open file / reveal
folder / delete / clear), live plugin hot-reload, plugin-grouped platform status
with one-click tool install/update, local system font picker, and locally
persisted five-dimensional themes. Run from the repository root:

```sh
vp install
vp run dev
vp run check
vp -C apps/web test --run
vp run build
```

Building `apps/web/dist` before `cargo build` embeds the Web UI directly into
`yoink serve`.

### Desktop (`apps/desktop`)

Tauri 2 wrapper hosting the same local service and UI with system tray support,
native directory/file pickers, optional native titlebar with auto-hiding custom
window controls, and clean queue lock release on exit:

```sh
vp run build
cargo run --manifest-path apps/desktop/Cargo.toml
```

Set `YOINK_TOKEN` before launching to listen on `127.0.0.1:7890` for browser
extension access, or specify a custom port via `--port <PORT>` / `-p <PORT>`,
`YOINK_PORT`, or `port` in `~/.yoink/config.toml` (precedence: CLI flag >
`YOINK_PORT` > `config.toml` > default).

### Chromium Browser Extension (`apps/extension`)

Manifest V3 extension requesting only `activeTab`, `storage`, `contextMenus`,
and loopback host permissions (`127.0.0.1` / `localhost`). Load `apps/extension`
unpacked from `chrome://extensions`, or package a clean zip with
`python scripts/package-extension.py`; see [extension docs](apps/extension/README.md).

## Rust workspace

| Crate | Intended role |
| --- | --- |
| `yoink-cli` | The `yoink` command |
| `yoink-engine` | Shared queue, configuration and scheduler |
| `yoink-server` | Local REST API and SSE |
| `yoink-core` | Shared resource models and task coordination |
| `yoink-download` | File transfers and progress reporting |
| `yoink-plugin` | Plugin discovery and communication |

## Checks

```sh
cargo fmt --all --check
cargo fmt --manifest-path apps/desktop/Cargo.toml --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
vp run check
vp -C apps/web test --run
vp run build
python scripts/package-extension.py --check
```

## Automatic Releases

The [Release workflow](.github/workflows/release.yml) watches `[workspace.package].version` in the root `Cargo.toml` on `main`. Whenever the version is updated to a non-`-dev` release version and pushed, GitHub Actions builds cross-platform CLI and desktop archives, packages the Chromium extension and bundled JSON-RPC plugins, computes `SHA256SUMS.txt`, and publishes a GitHub Release using the version as both the Git tag and release title and the commit log since the previous tag as the release body (also supports manual `workflow_dispatch`).
