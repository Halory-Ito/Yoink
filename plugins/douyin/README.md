# Yoink 抖音（Douyin）JSON-RPC 插件

纯 Python 3 标准库实现（零第三方依赖），支持抖音短链（`v.douyin.com`）与网页链接的无水印视频下载（自动 `/playwm/` → `/play/` 去水印及多码率选择）、多图图文（含实况视频）、账号绑定校验与「我的喜欢 / 我的收藏 / 主页作品」读取。

## 快速安装

1. 在 Yoink 界面打开 **插件 → 注册本地插件**，直接选择 `plugins/douyin` 目录并点击 **注册并加载**；或执行：

```sh
cargo run -- plugin install plugins/douyin
```

2. 单条公开视频/图文可免登录直接解析；如需读取个人「我的喜欢 / 我的收藏」或应对风控，请在 **账号与收藏 → 平台账号** 绑定抖音网页版 Cookie 并点击 **验证**。

## 本地测试

```sh
python plugins/douyin/test_douyin.py
```
