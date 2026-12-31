# Yoink 微博（Weibo）JSON-RPC 插件

纯 Python 3 标准库实现（零第三方依赖），支持微博原图九宫格、LivePhoto 实况图、微博视频（多清晰度）、转发原博媒体回退、账号绑定校验以及「我的收藏 / 我的赞 / 博主微博」读取。

## 快速安装

1. 在 Yoink 界面打开 **插件 → 注册本地插件**，直接选择 `plugins/weibo` 目录并点击 **注册并加载**；或执行：

```sh
cargo run -- plugin install plugins/weibo
```

2. 打开 **账号与收藏 → 平台账号** 找到 **微博**，粘贴网页版 Cookie（含 `SUB` / `SUBP`）或选择浏览器读取，点击 **验证** 即可同步昵称、UID 与头像。

## 本地测试

```sh
python plugins/weibo/test_weibo.py
```
