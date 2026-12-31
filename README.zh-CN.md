<a id="readme-top"></a>

<div align="center">
  <a href="https://github.com/Halory-Ito/Yoink">
    <img src="apps/desktop/icons/128x128.png" alt="Yoink" width="84" height="84" />
  </a>

  <h1>Yoink</h1>

  <p><strong>简体中文</strong> · <a href="./README.md">English</a></p>

  <p>
    <a href="https://github.com/Halory-Ito/Yoink/stargazers"><img src="https://img.shields.io/github/stars/Halory-Ito/Yoink?style=flat-square" alt="Stars" /></a>
    <a href="https://github.com/Halory-Ito/Yoink/network/members"><img src="https://img.shields.io/github/forks/Halory-Ito/Yoink?style=flat-square" alt="Forks" /></a>
    <a href="https://github.com/Halory-Ito/Yoink/issues"><img src="https://img.shields.io/github/issues/Halory-Ito/Yoink?style=flat-square" alt="Issues" /></a>
    <a href="https://github.com/Halory-Ito/Yoink/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/Halory-Ito/Yoink/ci.yml?style=flat-square&label=CI" alt="CI" /></a>
  </p>

  <p><a href="https://github.com/Halory-Ito/Yoink/releases">版本发布</a> · <a href="#支持平台">支持平台</a> · <a href="#快速开始">快速开始</a> · <a href="docs/plugins.md">插件协议</a> · <a href="https://github.com/Halory-Ito/Yoink/issues">问题反馈</a></p>
</div>

Yoink 是本地运行的文件和媒体下载工具。命令行、Web 界面和桌面端共用 Rust 下载引擎与 SQLite 任务队列。浏览器扩展可将当前页面或链接发送到本机下载。

## 功能特性

- **文件下载**：HTTP(S) 直链支持断点续传、自动重试、限速、同名文件编号和 SHA-256 校验。
- **媒体解析**：通过 yt-dlp 和 gallery-dl 解析 YouTube、Bilibili、X、Pixiv 等站点的链接，支持选择视频清晰度、下载图集和使用 FFmpeg 合并音视频。
- **任务管理**：支持批量入队、并发下载、暂停、恢复和取消。可查看实时进度、传输速率及历史记录。
- **账号与插件**：可为不同站点配置登录凭据，按需导入收藏。

## 支持平台

| 下载方式 | 平台与资源 |
| --- | --- |
| `yt-dlp` | <img src="docs/platforms/youtube.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;YouTube &nbsp; · &nbsp; <img src="docs/platforms/bilibili.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Bilibili &nbsp; · &nbsp; <img src="docs/platforms/tiktok.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;TikTok<br><img src="docs/platforms/vimeo.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Vimeo &nbsp; · &nbsp; <img src="docs/platforms/twitch.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Twitch &nbsp; · &nbsp; <img src="docs/platforms/niconico.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Niconico<br><img src="docs/platforms/reddit.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Reddit &nbsp; · &nbsp; <img src="docs/platforms/soundcloud.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;SoundCloud &nbsp; · &nbsp; <img src="docs/platforms/bandcamp.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Bandcamp |
| `gallery-dl` | <img src="docs/platforms/pixiv.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Pixiv &nbsp; · &nbsp; <img src="docs/platforms/x.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;X &nbsp; · &nbsp; <img src="docs/platforms/instagram.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Instagram &nbsp; · &nbsp; <img src="docs/platforms/pinterest.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Pinterest<br><img src="docs/platforms/bluesky.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Bluesky &nbsp; · &nbsp; <img src="docs/platforms/tumblr.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Tumblr &nbsp; · &nbsp; <img src="docs/platforms/artstation.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;ArtStation &nbsp; · &nbsp; <img src="docs/platforms/deviantart.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;DeviantArt<br><img src="docs/platforms/flickr.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Flickr &nbsp; · &nbsp; <img src="docs/platforms/danbooru.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Danbooru &nbsp; · &nbsp; <img src="docs/platforms/yandere.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Yande.re &nbsp; · &nbsp; <img src="docs/platforms/gelbooru.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;Gelbooru |
| [可选插件](plugins/README.md) | <img src="docs/platforms/douyin.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;[抖音](plugins/douyin/README.md) &nbsp; · &nbsp; <img src="docs/platforms/kuaishou.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;[快手](plugins/kuaishou/README.md) &nbsp; · &nbsp; <img src="docs/platforms/xiaohongshu.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;[小红书](plugins/xiaohongshu/README.md) &nbsp; · &nbsp; <img src="docs/platforms/weibo.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;[微博](plugins/weibo/README.md)<br><img src="docs/platforms/threads.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;[Threads](plugins/threads/README.md) &nbsp; · &nbsp; <img src="docs/platforms/github.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;[GitHub](plugins/github/README.md) &nbsp; · &nbsp; <img src="docs/platforms/spotify.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;[Spotify](plugins/spotify/README.md)<br><img src="docs/platforms/wechat.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;[微信公众号](plugins/web-media/README.md) &nbsp; · &nbsp; <img src="docs/platforms/zhihu.svg" width="22" height="22" align="absmiddle" alt="" />&nbsp;[知乎](plugins/web-media/README.md) |

前两组由 Yoink 自动识别，需安装对应工具。可选插件需单独注册，例如 `yoink plugin install ./plugins/github`。站点可用性取决于平台规则、账号权限和解析工具版本。请仅下载有权保存的内容。

<sub>部分图标来自 [Simple Icons](https://simpleicons.org/)。</sub>

## 快速开始

从 [Releases](https://github.com/Halory-Ito/Yoink/releases) 选择对应平台的桌面端或 CLI 压缩包。以下命令假定 `yoink` 已加入 PATH。直链下载无需安装媒体工具。

```sh
yoink "https://www.rfc-editor.org/rfc/rfc9110.txt" -o downloads
yoink -i urls.txt -j 3
yoink tasks list
yoink history
```

`urls.txt` 每行填写一个链接。下载媒体前，运行 `yoink doctor` 检查依赖。已安装 [uv](https://github.com/astral-sh/uv) 时，可用 `yoink deps install` 在独立环境中安装媒体工具。

### Web 界面与浏览器扩展

在 PowerShell 中生成临时令牌并复制到剪贴板。启动服务后，打开 [本地界面](http://127.0.0.1:7890) 并粘贴令牌登录。

```powershell
$env:YOINK_TOKEN = python -c "import secrets; print(secrets.token_hex(32))"
$env:YOINK_TOKEN | Set-Clipboard
yoink serve --port 7890
```

按[扩展安装说明](apps/extension/README.md)在 Chrome 或 Edge 中加载扩展，填写同一服务地址和令牌。服务仅监听本机，接口见 [OpenAPI](docs/openapi.json)。

## 配置与数据

运行 `yoink config --init` 生成配置。默认数据目录为 `~/.yoink`，可用环境变量 `YOINK_HOME` 指定绝对路径。

| 路径 | 用途 |
| --- | --- |
| `config.toml` | 下载目录、并发数、代理、限速和命名模板 |
| `tasks.sqlite3` | 任务队列与下载历史 |
| `plugins.toml` | 本地插件注册信息 |
| `tools/` | 由 Yoink 管理的外部工具 |

未完成任务的完整链接可能包含临时凭据。请保护数据目录和访问令牌，仅安装可信插件。

## 本地开发

需要稳定版 Rust、Vite+ 和目标平台的 Tauri 2 构建依赖。先构建前端，Rust 编译时会嵌入静态资源。

```sh
vp install --frozen-lockfile
vp run build
cargo build --locked
cargo run --manifest-path apps/desktop/Cargo.toml
```

提交前运行 `vp run check`、`vp -C apps/web test --run` 和 `cargo test --locked --workspace`。更新根目录 `Cargo.toml` 中的工作区版本并推送到 `main` 后，[发布工作流](.github/workflows/release.yml) 会为非 `-dev` 新版本打包，使用版本号作为标签和标题，按提交记录生成发布说明。
