<a id="readme-top"></a>

<div align="center">
  <a href="https://github.com/Halory-Ito/Yoink">
    <img src="apps/desktop/icons/128x128.png" alt="Yoink" width="84" height="84" />
  </a>

  <h1>Yoink</h1>

  <p><a href="./README.zh-CN.md">简体中文</a> · <strong>English</strong></p>

  <p>
    <a href="https://github.com/Halory-Ito/Yoink/stargazers"><img src="https://img.shields.io/github/stars/Halory-Ito/Yoink?style=flat-square" alt="Stars" /></a>
    <a href="https://github.com/Halory-Ito/Yoink/network/members"><img src="https://img.shields.io/github/forks/Halory-Ito/Yoink?style=flat-square" alt="Forks" /></a>
    <a href="https://github.com/Halory-Ito/Yoink/issues"><img src="https://img.shields.io/github/issues/Halory-Ito/Yoink?style=flat-square" alt="Issues" /></a>
    <a href="https://github.com/Halory-Ito/Yoink/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/Halory-Ito/Yoink/ci.yml?style=flat-square&label=CI" alt="CI" /></a>
  </p>

  <p><a href="https://github.com/Halory-Ito/Yoink/releases">Releases</a> · <a href="#supported-platforms">Supported platforms</a> · <a href="#quick-start">Quick start</a> · <a href="docs/plugins.md">Plugin protocol</a> · <a href="https://github.com/Halory-Ito/Yoink/issues">Issues</a></p>
</div>

Yoink downloads files and media on your computer. The CLI, web interface and desktop app share a Rust engine and a SQLite queue. A browser extension sends pages and links to the local service.

## Features

- **Files** — Resume HTTP(S) transfers, retry network failures, limit bandwidth, avoid filename collisions and verify SHA-256 checksums.
- **Media** — Use yt-dlp and gallery-dl for sites including YouTube, Bilibili, X and Pixiv. Select video quality, save galleries and merge audio and video with FFmpeg.
- **Queue** — Submit batches, run concurrent downloads, pause, resume or cancel tasks, and review transfer speeds and history.
- **Accounts and plugins** — Configure site credentials and import supported collections.

## Supported platforms

| Adapter | Platforms and resources |
| --- | --- |
| `yt-dlp` | <img src="docs/platforms/youtube.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;YouTube &nbsp; · &nbsp; <img src="docs/platforms/bilibili.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Bilibili &nbsp; · &nbsp; <img src="docs/platforms/tiktok.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;TikTok<br><img src="docs/platforms/vimeo.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Vimeo &nbsp; · &nbsp; <img src="docs/platforms/twitch.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Twitch &nbsp; · &nbsp; <img src="docs/platforms/niconico.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Niconico<br><img src="docs/platforms/reddit.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Reddit &nbsp; · &nbsp; <img src="docs/platforms/soundcloud.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;SoundCloud &nbsp; · &nbsp; <img src="docs/platforms/bandcamp.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Bandcamp |
| `gallery-dl` | <img src="docs/platforms/pixiv.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Pixiv &nbsp; · &nbsp; <img src="docs/platforms/x.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;X &nbsp; · &nbsp; <img src="docs/platforms/instagram.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Instagram &nbsp; · &nbsp; <img src="docs/platforms/pinterest.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Pinterest<br><img src="docs/platforms/bluesky.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Bluesky &nbsp; · &nbsp; <img src="docs/platforms/tumblr.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Tumblr &nbsp; · &nbsp; <img src="docs/platforms/artstation.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;ArtStation &nbsp; · &nbsp; <img src="docs/platforms/deviantart.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;DeviantArt<br><img src="docs/platforms/flickr.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Flickr &nbsp; · &nbsp; <img src="docs/platforms/danbooru.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Danbooru &nbsp; · &nbsp; <img src="docs/platforms/yandere.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Yande.re &nbsp; · &nbsp; <img src="docs/platforms/gelbooru.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Gelbooru |
| [Optional plugins](plugins/README.md) | <img src="docs/platforms/douyin.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;[Douyin](plugins/douyin/README.md) &nbsp; · &nbsp; <img src="docs/platforms/kuaishou.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;[Kuaishou](plugins/kuaishou/README.md) &nbsp; · &nbsp; <img src="docs/platforms/xiaohongshu.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;[Xiaohongshu](plugins/xiaohongshu/README.md) &nbsp; · &nbsp; <img src="docs/platforms/weibo.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;[Weibo](plugins/weibo/README.md)<br><img src="docs/platforms/threads.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;[Threads](plugins/threads/README.md) &nbsp; · &nbsp; <img src="docs/platforms/github.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;[GitHub](plugins/github/README.md) &nbsp; · &nbsp; <img src="docs/platforms/spotify.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;[Spotify](plugins/spotify/README.md)<br><img src="docs/platforms/wechat.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;[WeChat Articles](plugins/web-media/README.md) &nbsp; · &nbsp; <img src="docs/platforms/zhihu.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;[Zhihu](plugins/web-media/README.md) |

Yoink routes the first two groups automatically once the corresponding tools are installed. Register optional plugins individually, for example with `yoink plugin install ./plugins/github`. Site availability depends on platform rules, account permissions and extractor versions. Only download content you have permission to save.

<sub>Selected icons from [Simple Icons](https://simpleicons.org/).</sub>

## Quick start

Choose a desktop or CLI archive from [Releases](https://github.com/Halory-Ito/Yoink/releases). The commands below assume `yoink` is on PATH. Direct downloads require no media tools.

```sh
yoink "https://www.rfc-editor.org/rfc/rfc9110.txt" -o downloads
yoink -i urls.txt -j 3
yoink tasks list
yoink history
```

Put one URL per line in `urls.txt`. Run `yoink doctor` to check media tools. With [uv](https://github.com/astral-sh/uv) installed, run `yoink deps install` to provision them in an isolated environment.

### Web interface and browser extension

In PowerShell, generate a temporary token and copy it before starting the service. Open the [local interface](http://127.0.0.1:7890) and sign in with that token.

```powershell
$env:YOINK_TOKEN = python -c "import secrets; print(secrets.token_hex(32))"
$env:YOINK_TOKEN | Set-Clipboard
yoink serve --port 7890
```

Follow the [extension guide](apps/extension/README.md) to load the extension in Chrome or Edge. Use the same address and token. The service listens on loopback. See the [OpenAPI specification](docs/openapi.json).

## Configuration and data

Run `yoink config --init` to create the configuration. Data defaults to `~/.yoink`. Set `YOINK_HOME` to an absolute path to override it.

| Path | Purpose |
| --- | --- |
| `config.toml` | Download directory, concurrency, proxy, bandwidth and filename templates |
| `tasks.sqlite3` | Queue and download history |
| `plugins.toml` | Local plugin registrations |
| `tools/` | Managed media tools |

Unfinished tasks may store URLs containing temporary credentials. Protect the data directory and access token. Install only trusted plugins.

## Development

Install stable Rust, Vite+ and the Tauri 2 prerequisites for your platform. Build the frontend first so Rust can embed the assets.

```sh
vp install --frozen-lockfile
vp run build
cargo build --locked
cargo run --manifest-path apps/desktop/Cargo.toml
```

Before submitting changes, run `vp run check`, `vp -C apps/web test --run` and `cargo test --locked --workspace`. When the workspace version in `Cargo.toml` changes on `main`, the [release workflow](.github/workflows/release.yml) packages new non-`-dev` versions, uses the version as the tag and title, and generates notes from commits.
