# Yoink 小红书（Xiaohongshu）JSON-RPC 插件

纯 Python 3 标准库实现（零第三方依赖），支持无水印图文、LivePhoto 实况图（静图 + 动图视频）、视频笔记、账号绑定校验与收藏/点赞/主页笔记读取。

## 快速安装

1. 在 Yoink 界面打开 **插件 → 注册本地插件**，直接选择 `plugins/xiaohongshu` 目录并点击 **注册并加载**；或执行：

```sh
cargo run -- plugin install plugins/xiaohongshu
```

2. 打开 **账号与收藏 → 平台账号** 找到 **小红书**，粘贴网页版 Cookie（含 `web_session` / `a1`）或选择浏览器读取，点击 **验证** 即可同步昵称、UID 与头像，随后可在「读取收藏列表」使用「我的收藏 / 我的点赞 / 主页笔记」预设。

## 本地测试

```sh
python plugins/xiaohongshu/test_xiaohongshu.py
```
