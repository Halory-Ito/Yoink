# Yoink media tools and plugins

Run `yoink doctor` or `yoink deps list` to inspect executable paths.
`yoink deps install [yt-dlp gallery-dl ffmpeg]` uses uv to install selected
tools in a private Python environment. Omitting names selects all three.
`yoink deps update` upgrades managed packages. FFmpeg comes from the
imageio-ffmpeg wheel on supported platforms. Existing PATH tools work without uv.

Resolution prefers explicit executable paths (`YOINK_YT_DLP`, `YOINK_GALLERY_DL`,
`YOINK_FFMPEG`), then the managed environment under `~/.yoink/tools`, then PATH.
Use an absolute `YOINK_HOME` to replace `~/.yoink`. Node on PATH can serve as
yt-dlp's JavaScript runtime.

Default tool configs are ignored. For authorized sessions, configure
`video_cookies` / `gallery_config` in `~/.yoink/config.toml` (or via the
Settings UI), or set `YOINK_VIDEO_COOKIES` (Netscape-format cookie file) /
`YOINK_GALLERY_CONFIG` (trusted gallery-dl configuration file, including Pixiv
OAuth settings if required). Keep these files outside the repository. Treat
gallery-dl configs as executable code. Authentication and site availability vary
by platform. Inspection may contact the site and times out after 120 seconds.
Media tools manage their own temporary files and retries, while emitting live
transfer progress to Yoink. SHA-256 verification is HTTP-only.

## External adapters

Register local adapters with `yoink plugin install <path>` (either a plugin
folder or its `plugin.toml`), or set `YOINK_PLUGIN_DIR` to an absolute
directory containing one folder per trusted adapter. Each folder contains a
`plugin.toml` like this one (see [examples/plugins/echo](../examples/plugins/echo/README.md)):

```toml
id = "example"
name = "Example Site"                # Optional display name in Web/Desktop UI
command = "python"                   # Portable shorthand ("python", "python3", "node") or absolute path
args = ["main.py"]
domains = ["example.org"]
cookie_domains = [".example.org"]    # Optional; defaults to `domains`
priority = 10
capabilities = ["inspect", "download", "account", "collection"]  # Optional

# Optional collection presets (shown in Accounts & Collections when `collection` is enabled)
[[presets]]
id = "liked"
label = "Liked Works"
url = "https://example.org/liked"
requires_handle = false
```

See [examples/plugins/echo](../examples/plugins/echo/README.md) for a minimal
echo adapter, and [plugins/kuaishou](../plugins/kuaishou/README.md) for a full
production JSON-RPC plugin supporting video, multi-image atlas, account binding,
and collection listing.

`yoink plugin install` validates the manifest and records the absolute plugin
directory in `~/.yoink/plugins.toml` (or `$YOINK_HOME/plugins.toml`). It never
executes install scripts or runs the plugin binary. `yoink plugin remove <id>`
unregisters the plugin without deleting its files on disk, and still succeeds
even if the plugin folder was moved or deleted. The running local API / Web UI /
Desktop app also supports live hot-install (`POST /api/v1/plugins/install`),
hot-removal (`DELETE /api/v1/plugins/{id}`), and reload
(`POST /api/v1/plugins/reload`) without restarting the service.

Use a portable runtime shorthand (`"python"`, `"python3"`, or `"node"`, where
Python automatically prefers Yoink's managed `~/.yoink/tools` environment before
system `PATH`) or an absolute executable path. On Windows absolute paths should
use a TOML literal string such as `'C:\Python314\python.exe'`. Arbitrary
relative paths (such as `./script.sh`) are rejected. Adapters run in their own
folder with full user permissions and inherited environment. There is no
sandbox. Leave `YOINK_PLUGIN_DIR` unset and do not install external plugins to
keep only built-ins active.

`--plugin` wins over automatic selection. External domains match the host or
its subdomains, highest priority first, then ascending ID, before built-ins.
Plugin IDs must be ASCII alphanumeric (`-` and `_` allowed, starting with a
letter or digit, up to 64 characters). Domains must be nonempty lowercase ASCII
hostnames. Duplicate and built-in IDs are rejected.
`yoink plugin list --json`, `yoink plugin info <id>`, and
`yoink plugin resolve URL` inspect plugins and routing without making network
requests.

One process handles one JSON-RPC 2.0 request on stdin, terminated by EOF.
Write a single JSON response to stdout and logs to stderr. Core methods are
`inspect` (no media writes) and `download`. The latter receives an absolute
output directory which the adapter should create if necessary. When an external
plugin declares `"account"` and/or `"collection"` in `capabilities`, Yoink also
exposes it in the Accounts & Collections UI and invokes `verify_account` /
`list_collection`. Any bound platform credentials are passed via `params.auth`
(using local Netscape cookie file paths or browser names; raw cookies are never
passed via CLI arguments).

```json
{"jsonrpc":"2.0","id":1,"method":"inspect","params":{"url":"https://example.org/item","directory":"/tmp/out","quality":"best","retries":2,"proxy":null,"rate_limit":null,"output_template":null,"audio_only":false,"subtitles":false,"thumbnail":false,"auth":{"cookies_file":"/home/user/.yoink/cookies/example.txt"}}}
```

```json
{"jsonrpc":"2.0","id":1,"result":{"items":["item.png"]}}
```

Optional capability methods:

- `verify_account` (`params: {"auth": {...}, "proxy": null, "retries": 2}`):
  returns `{"label": "Nickname", "handle": "uid", "avatar_url": "https://...", "avatar_referer": "https://...", "folders": []}`.
  Yoink downloads and caches `avatar_url` locally under `~/.yoink/avatars/`.
- `list_collection` (`params: {"url": "...", "limit": 50, "auth": {...}, "proxy": null, "retries": 2}`):
  returns `{"title": "My Likes", "total": 2, "truncated": false, "items": [{"id": "1", "title": "...", "url": "https://...", "author": "...", "duration": 12.5, "media_type": "video"}]}`.

For downloads return a result with a nonempty `files` array of path strings.
During `download`, adapters may emit newline-delimited JSON-RPC 2.0 progress
notifications on stdout before the final response (which Yoink forwards live to
the CLI progress bar and Web/Desktop SSE progress bar):

```json
{"jsonrpc":"2.0","method":"progress","params":{"bytes":1048576,"total":4194304}}
```

Each media tool or adapter may write up to 16 MiB to stdout per invocation.
This limit applies to metadata and paths, not downloaded file sizes.
On failure return a JSON-RPC
error with a message or exit nonzero. The CLI wraps successful results in
`{"plugin":"example","result":...}`. Run `python scripts/test-media.py` after
`cargo build` and tool installation to exercise all three tools and an external
adapter using local fixtures.
