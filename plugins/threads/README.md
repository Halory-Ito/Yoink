# Yoink Threads JSON-RPC 插件

纯 Python 3 标准库实现（零第三方依赖），解析 Threads 帖子中的多图轮播（Carousel）、高清视频、账号校验与主页帖子列表（补足 `yt-dlp` / `gallery-dl` 当前未覆盖的 Threads 支持）。

## 快速安装

在 Yoink 界面打开 **插件 → 注册本地插件**，直接选择 `plugins/threads` 目录并点击 **注册并加载**，或执行：

```sh
cargo run -- plugin install plugins/threads
```

## 本地测试

```sh
python plugins/threads/test_threads.py
```
