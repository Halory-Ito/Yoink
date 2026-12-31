# Yoink GitHub JSON-RPC 插件

纯 Python 3 标准库实现（零第三方依赖），支持：

- **Releases 资产下载**：解析最新版本或指定 Tag 的 Release 资产并自动校验 GitHub 返回的 `sha256` 摘要。
- **仓库归档与单文件**：支持直接输入仓库地址下载默认分支源码 `.zip`，或输入 `blob` / `raw` 链接直接下载文件。
- **Gist 归档**：一键下载 Gist 内的全部文件。
- **账号与列表**：支持在「账号与收藏 → 平台账号」粘贴 `token=ghp_...`（Personal Access Token）校验账号与头像，并读取用户的 Star 列表、个人仓库或仓库 Releases 列表。

## 快速安装

在 Yoink 界面打开 **插件 → 注册本地插件**，直接选择 `plugins/github` 目录并点击 **注册并加载**，或执行：

```sh
cargo run -- plugin install plugins/github
```

## 本地测试

```sh
python plugins/github/test_github.py
```
