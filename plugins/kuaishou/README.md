# Yoink 快手（Kuaishou）JSON-RPC 插件

基于 Python 3 标准库实现（零第三方依赖），参考开源社区 `KS-Downloader` 与快手 Web GraphQL / H5 接口方案，支持：

- **无水印视频解析与下载**：支持短链（`v.kuaishou.com/...`）、PC 端视频页（`kuaishou.com/short-video/...`）、移动端分享页，解析多清晰度流（`manifest.adaptationSet`）并支持封面保存与限速。
- **图文 / 图集（Atlas）解析与批量下载**：自动识别 `ext_params.atlas`（CDN + 图片列表），无水印批量保存至独立子目录。
- **账号绑定与校验**：支持在 Yoink「账号与收藏 → 平台账号」中粘贴快手网页版 Cookie（含 `userId`、`did`、`kuaishou.server.web_st` 等）或选择浏览器读取，验证后自动拉取快手昵称、UID 与头像。
- **收藏 / 喜欢 / 主页作品列表读取**：支持读取「我的喜欢」「我的收藏」与「主页作品」，并在 Yoink 内批量解析与一键导入下载队列。
- **安全隔离**：严格限制仅向 `*.kuaishou.com`、`*.gifshow.com`、`*.chenzhongtech.com` 发送 Cookie，302 跳转离开受信任域名时自动剥离 Cookie。

## 快速安装

本插件已自带跨平台清单 `plugin.toml`（`command = "python"` 会自动优先定位 Yoink 托管的 `~/.yoink/tools` Python 环境，其次查找系统 `PATH` 中的 Python 3，无需手动改路径）：

1. 在 Yoink 界面打开 **插件 → 安装本地插件**，直接选择 `plugins/kuaishou` 目录并点击 **注册并加载**；或执行命令：

```sh
cargo run -- plugin install plugins/kuaishou
```

2. 打开 **账号与收藏 → 平台账号**，即可看到 **快手** 卡片，粘贴快手网页版 Cookie（或选择浏览器读取）并点击 **验证** 即可同步昵称、UID 与头像。

## 本地自动化测试

```sh
python plugins/kuaishou/test_kuaishou.py
```
