# Yoink Spotify 音乐插件（元数据 + YouTube 音频匹配）

采用开源社区主流的合规路线（同 `spotDL` 思路，**不触碰、不破解 Spotify DRM**）：

- **精准元数据提取**：从 Spotify 单曲 / 专辑 / 歌单公开页面读取歌名、歌手、时长、发行年份与 640×640 高清专辑封面。
- **智能音频匹配下载**：调用本机 `yt-dlp` 在 YouTube 搜索匹配官方音频（优先官方 `- Topic` 频道、按时长误差打分并过滤翻唱/伴奏/Live/Remix）。
- **自动内嵌封面与标签**：通过本机 `FFmpeg` 无损重封装写入 ID3v2.3 标签（歌名、歌手、专辑、年份、曲目号）及高清封面图，生成可直接导入播放器的 `.mp3`。
- **支持歌单浏览与批量下载**：支持在「账号与收藏 → 读取收藏列表」中直接拉取公开歌单/专辑曲目列表，勾选后批量导入队列。

## 快速安装

在 Yoink 界面打开 **插件 → 注册本地插件**，直接选择 `plugins/spotify` 目录并点击 **注册并加载**，或执行：

```sh
cargo run -- plugin install plugins/spotify
```

## 本地测试

```sh
python plugins/spotify/test_spotify.py
```
