# Yoink 网页媒体嗅探（公众号 / 知乎 / 通用网页）JSON-RPC 插件

纯 Python 3 标准库实现（零第三方依赖），自动适配微信公众号文章（`mp.weixin.qq.com`）和知乎专栏/问答（`zhuanlan.zhihu.com` / `zhihu.com`），也可在 CLI 使用 `--plugin web-media` 或在 Web 界面手动选择适配器对**任意网页**提取高清原图、嵌入视频与音频。

## 快速安装

在 Yoink 界面打开 **插件 → 注册本地插件**，直接选择 `plugins/web-media` 目录并点击 **注册并加载**，或执行：

```sh
cargo run -- plugin install plugins/web-media
```

## 本地测试

```sh
python plugins/web-media/test_web_media.py
```
