# Yoink 内置可选 JSON-RPC 插件目录

以下所有插件均为纯 Python 3 标准库实现（零第三方依赖），且已自带跨平台清单 `plugin.toml`（`command = "python"` 自动优先定位 Yoink 托管 Python 或系统 `PATH`），在 Yoink 界面 **插件 → 注册本地插件** 中直接选中对应目录即可热加载使用，或通过 CLI 一行注册：

| 插件目录 | 平台 | 能力 | 快速注册命令 |
| :--- | :--- | :--- | :--- |
| [kuaishou](kuaishou/README.md) | 快手 | 无水印视频、多图图文、账号绑定/头像、喜欢/收藏/主页列表 | `yoink plugin install plugins/kuaishou` |
| [xiaohongshu](xiaohongshu/README.md) | 小红书 | 无水印图文、LivePhoto 实况图、视频、账号绑定/头像、收藏/点赞/主页 | `yoink plugin install plugins/xiaohongshu` |
| [weibo](weibo/README.md) | 微博 | 原图九宫格、LivePhoto、视频、账号绑定/头像、收藏/赞过/博主微博 | `yoink plugin install plugins/weibo` |
| [douyin](douyin/README.md) | 抖音 | 无水印视频、多图图文、账号绑定/头像、喜欢/收藏/主页作品 | `yoink plugin install plugins/douyin` |
| [threads](threads/README.md) | Threads | 多图轮播、高清视频、账号校验、主页帖子列表 | `yoink plugin install plugins/threads` |
| [github](github/README.md) | GitHub | Releases 资产（SHA-256 校验）、仓库归档、Gist、单文件、Star/仓库列表 | `yoink plugin install plugins/github` |
| [spotify](spotify/README.md) | Spotify | 读取元数据与 640px 封面，通过本机 `yt-dlp` 智能匹配公开音频并用 FFmpeg 内嵌封面与 ID3 标签（支持单曲/专辑/歌单） | `yoink plugin install plugins/spotify` |
| [web-media](web-media/README.md) | 公众号 / 知乎 / 通用网页 | 自动嗅探文章高清原图与嵌入音视频（可用 `--plugin web-media` 适配任意网页） | `yoink plugin install plugins/web-media` |

## 批量运行全部插件测试

```sh
python plugins/kuaishou/test_kuaishou.py
python plugins/xiaohongshu/test_xiaohongshu.py
python plugins/weibo/test_weibo.py
python plugins/douyin/test_douyin.py
python plugins/threads/test_threads.py
python plugins/github/test_github.py
python plugins/spotify/test_spotify.py
python plugins/web-media/test_web_media.py
```
