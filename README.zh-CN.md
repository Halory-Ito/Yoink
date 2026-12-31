# Yoink! 拿来吧你！

[English](README.md)

Yoink 是一个本地优先的下载工具，由共享 Rust 核心驱动，提供 CLI、本地 REST/SSE 服务、Web 界面、Tauri 桌面客户端、Chromium 浏览器扩展以及插件系统。

## 本地运行

安装支持 Rust 2024 版的稳定版 Rust 和 Cargo，在仓库根目录运行以下命令。

```sh
cargo run -- --help
cargo run -- --version
cargo run -- doctor
cargo run -- "https://www.rfc-editor.org/rfc/rfc9110.txt" --info --json
cargo run -- "https://www.rfc-editor.org/rfc/rfc9110.txt" -o downloads
cargo run -- -i urls.txt -o downloads --json
```

批量文件使用 UTF-8，每行一个链接，跳过空行和以 `#` 开头的行。默认顺序执行。入队前逐条校验链接和插件，错误项会先报告，其余任务继续执行。只要有失败，最终退出码就非零。并发时按完成顺序输出，`--json` 每项一行，包含从零开始的输入索引和任务 ID。

## 下载队列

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

将示例 ID 换成实际任务编号。普通下载直接执行，`--enqueue` 只入队。同一个数据目录只能有一个执行进程。在另一终端可以暂停或取消，执行进程结束后用 `tasks resume ID` 恢复已暂停或失败的任务。取消不会删除已有文件。Ctrl+C 或异常退出后，运行 `tasks run` 接手未完成任务，按启动时的队列快照执行。插件能否续传取决于对应工具，任务恢复不保证文件只生成一次。

`config --init` 在 `~/.yoink`（可用绝对路径 `YOINK_HOME` 覆盖）创建不会覆盖已有文件的 `config.toml`。`config` 显示当前配置。支持 `directory`、`concurrency`（1–32）、`retries`（0–20）、`quality`、`port`（服务监听端口 1–65535）、`proxy`（`http`/`https`/`socks5`/`socks5h`）、`video_cookies`、`gallery_config`、`rate_limit_kbps`（限速 KB/s）和 `output_template`（如 `{platform}/{author}/{date}_{title}.{ext}`）。命令行优先，入队时保存绝对输出路径和参数。

入队时固定插件 ID，恢复时须能加载同名插件。插件配置失效时，仍可查看历史、列出任务、暂停和取消。同目录的 `tasks.sqlite3` 以明文保存待执行、暂停和失败任务的完整链接，可能含临时令牌，请妥善保护。完成或取消会清空任务记录中的请求参数，历史保留主机、状态、时间和成功结果。预览不入库。

## 本地 API

在 PowerShell 中生成临时令牌并启动服务。启动后会立即处理已有队列，按 Ctrl+C 退出。

```powershell
$env:YOINK_TOKEN = python -c "import secrets; print(secrets.token_hex(32))"
cargo run -- serve --port 7890
```

服务只监听本机，同时在根路径提供内置 Web 界面（编译前执行 `vp run build`）。另一个终端可用 `cargo run -- "https://www.rfc-editor.org/rfc/rfc9110.txt" --enqueue` 提交任务。服务占用执行锁期间，请用 API、Web 界面或扩展恢复任务。

API 根地址为 `http://127.0.0.1:7890/api/v1`，每次请求需带 `Authorization: Bearer <令牌>`。任务提交接受 `url` 及可选的 `quality`、`plugin`、`directory`、`audio_only`、`subtitles`、`thumbnail`。默认输出目录取自 `config.toml`，可在设置页修改并实时持久化生效。服务端可访问本机网络并执行已配置的插件，请保护令牌，不要公开转发端口。

| 请求 | 用途 |
| --- | --- |
| `POST /resolve`、`POST /tasks` | 预览资源信息、提交下载任务 |
| `GET /tasks`、`GET /tasks/{id}` | 最近 100 条记录、单个任务，使用 `?before=ID` 向前翻页 |
| `POST /tasks/{id}/pause`、`POST /tasks/{id}/resume`、`DELETE /tasks/{id}` | 暂停、继续、取消任务 |
| `DELETE /tasks/{id}/record`、`DELETE /history` | 删除单条记录或清空历史（保留磁盘文件，清理缩略图缓存） |
| `POST /tasks/{id}/open`、`POST /tasks/{id}/reveal`、`GET /tasks/{id}/thumbnail` | 打开已下载文件、在文件管理器定位、提取/缓存封面缩略图 |
| `GET /events` | SSE 状态、HTTP/媒体实时进度和重试事件 |
| `GET /plugins`、`GET /plugins/details`、`POST /plugins/install`、`DELETE /plugins/{id}`、`POST /plugins/reload` | 插件查询与热插拔重载 |
| `GET /config`、`PUT /config`、`GET /preferences`、`PUT /preferences`、`GET /fonts` | 服务配置、界面偏好持久化、本机字体枚举 |
| `GET /status`、`POST /status/probe`、`POST /deps/install`、`POST /deps/update` | 平台支持状态、网络连通性检测与一键安装/更新依赖工具 |
| `GET /window`、`POST /window` | 桌面端窗口控制与原生目录/文件选择器 |
| `GET /accounts`、`PUT /accounts/{platform}`、`DELETE /accounts/{platform}`、`POST /accounts/{platform}/verify` | 平台账号本机绑定、脱敏查询、校验与 Bilibili 收藏夹发现 |
| `POST /collections/fetch`、`POST /collections/inspect-batch`、`POST /tasks/batch` | 读取收藏列表、并发批量解析与原子批量导入队列 |
| `GET /openapi.json` | [OpenAPI 定义](docs/openapi.json) |

事件流不回放历史。重连或收到 `resync` 后重新拉取任务。使用 [TypeScript 客户端](apps/web/src/lib/yoink-client.ts) 时，令牌由调用方在运行时传入，不写入前端构建产物。

## 媒体与插件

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

将示例 ID 替换为有权下载的资源。YouTube、Bilibili、TikTok、Vimeo、Reddit、SoundCloud、Bandcamp、Twitch、Niconico 使用 yt-dlp。Pixiv、X、Instagram、Pinterest、Bluesky、Tumblr、ArtStation、DeviantArt、Flickr、Danbooru、Yande.re、Gelbooru 使用 gallery-dl。其他域名默认保存 HTTP 响应本身。用 `--plugin yt-dlp`、`--plugin gallery-dl` 或 `--plugin http` 手动指定。视频的 `1080p` 表示高度上限，分离流由 FFmpeg 合并。图集仅支持原始质量。预览使用 `--info`、`--dry-run` 或 `--list-formats`。

`plugin install` 只验证清单并把本地目录记录到 `~/.yoink/plugins.toml`，不执行任何安装脚本；`plugin remove` 只移除登记记录，不删除磁盘文件。示例插件见 [examples/plugins/echo](examples/plugins/echo/README.md)，8 个开箱即用的官方可选 JSON-RPC 插件（快手、小红书、微博、抖音、Threads、GitHub、Spotify 合规元数据、公众号/知乎/通用网页媒体嗅探）见 [plugins/README.md](plugins/README.md)。

`deps install` 需要 uv，将工具安装到用户目录下的 `.yoink/tools`。可用 `deps install gallery-dl` 单独安装，或用 `deps update` 更新全部工具。已有 PATH 工具可直接使用。登录配置、环境变量和外部插件见[插件协议](docs/plugins.md)。

## HTTP 直链

直链预览读取响应头后停止，不保存文件。`-q best` 与 `-q original` 等效。

默认对临时网络错误重试两次，可用 `--retries` 调整。按 Ctrl+C 中断后，在同一目录重新执行原命令。服务器提供强 ETag、已知长度且支持 Range 时可以续传，否则重新下载。已存在的目标文件会保留，新文件自动编号。每次下载都会计算 SHA-256，单文件可传入 `--sha256` 和预期摘要，校验失败不会发布文件。

## Web、桌面端与浏览器扩展

### Web 客户端（`apps/web`）

基于 Vite+、React 19、TanStack Query、Tailwind CSS v4 与 shadcn/ui，支持令牌认证、多平台账号本地绑定（浏览器读取 / Cookies 文件 / 粘贴 Cookie / Pixiv Refresh Token / gallery-dl 配置）、收藏列表与 Bilibili 收藏夹读取、批量粘贴与并发批量解析导入、拖拽链接、详尽资源预览与内嵌清晰度/仅音频/字幕/封面选项、实时 SSE 进度、下载前询问保存路径、可选剪贴板链接监听、历史记录清理与定位打开、插件热安装与移除、按插件分组的平台状态与一键工具更新、本机全量字体选择以及本地持久化的五维主题系统。安装 [Vite+](https://viteplus.dev/guide/) 后，在仓库根目录运行：

```sh
vp install
vp run dev
vp run check
vp -C apps/web test --run
vp run build
```

执行 `vp run build` 后重新构建 Rust，`yoink serve` 会自动内嵌静态资源并在根路径提供 Web 界面。

### 桌面客户端（`apps/desktop`）

基于 Tauri 2，内置本地 Yoink 服务和系统托盘，支持可选原生标题栏与自动隐藏悬浮窗口控制、原生目录与文件选择器，关闭窗口自动最小化到托盘，退出时释放队列锁。

```sh
vp run build
cargo run --manifest-path apps/desktop/Cargo.toml
```

如需固定端口（或同时给浏览器扩展连接桌面端），可通过 `--port <端口>` / `-p <端口>`、`YOINK_PORT` 环境变量，或在设置页 / `~/.yoink/config.toml` 中配置 `port`（优先级：命令行参数 > `YOINK_PORT` > `config.toml` > 默认）。设置 `YOINK_TOKEN` 且未指定端口时默认监听 `127.0.0.1:7890`。

### Chromium 浏览器扩展（`apps/extension`）

基于 Manifest V3，仅申请 `activeTab`、`storage`、`contextMenus` 与本机回环地址权限（`127.0.0.1` / `localhost`），只在用户点击扩展图标或右键菜单时读取当前标签页链接。打开 `chrome://extensions`（或 `edge://extensions`），开启开发者模式并加载已解压的扩展目录 `apps/extension` 即可使用；如需打包发布 zip，可运行 `python scripts/package-extension.py`，详情见 [扩展说明](apps/extension/README.md)。

## Rust 工作区

| 模块 | 计划职责 |
| --- | --- |
| `yoink-cli` | 提供 `yoink` 命令行入口 |
| `yoink-engine` | SQLite 队列、配置和共享调度器 |
| `yoink-server` | 本地 API 和事件流 |
| `yoink-core` | 定义共享资源模型，协调任务 |
| `yoink-download` | 传输文件，报告下载进度 |
| `yoink-plugin` | 发现插件并与插件通信 |

## 开发检查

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

## 自动构建与发布

仓库内置 [Release 工作流](.github/workflows/release.yml)：当根 `Cargo.toml` 中的 `[workspace.package].version` 更新为正式或预发布版本号（不以 `-dev` 结尾）并推送到 `main` 分支后，GitHub Actions 会自动构建多平台 CLI、桌面端、浏览器扩展包、内置插件包与 `SHA256SUMS.txt`，并以该版本号作为 Tag 与标题、以上一个 Tag 至今的提交记录作为内容自动创建 GitHub Release（也可通过 `workflow_dispatch` 手动触发）。
