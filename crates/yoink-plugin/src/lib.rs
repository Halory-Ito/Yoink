//! URL dispatch and trusted out-of-process media plugins.
pub mod collection;
mod media;
mod store;
pub mod tools;

pub use store::{PluginInfo, PluginPreset, install, remove};

use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{env, path::Path, process::Stdio, time::Duration};
use store::{BUILTINS, Plugin, load_manifest, read_dir, read_store, registry_file};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{Child, Command},
};
use url::Url;
use yoink_core::{DownloadRequest, YoinkEvent};

const VIDEO: &[&str] = &[
    "youtube.com",
    "youtu.be",
    "youtube-nocookie.com",
    "bilibili.com",
    "b23.tv",
    "vimeo.com",
    "tiktok.com",
    "reddit.com",
    "redd.it",
    "v.redd.it",
    "soundcloud.com",
    "on.soundcloud.com",
    "bandcamp.com",
    "twitch.tv",
    "nicovideo.jp",
    "nico.ms",
];
const GALLERY: &[&str] = &[
    "pixiv.net",
    "pixiv.me",
    "x.com",
    "twitter.com",
    "instagram.com",
    "pinterest.com",
    "bsky.app",
    "tumblr.com",
    "artstation.com",
    "deviantart.com",
    "fav.me",
    "flickr.com",
    "flic.kr",
    "danbooru.donmai.us",
    "yande.re",
    "gelbooru.com",
];

#[derive(Clone, Default)]
pub struct Registry(Vec<Plugin>);

fn matches_domain(host: &str, domain: &str) -> bool {
    host == domain || host.strip_suffix(domain).is_some_and(|p| p.ends_with('.'))
}

impl Registry {
    pub fn load() -> Result<Self> {
        let mut plugins = Vec::new();
        let store_path = if env::var_os("YOINK_HOME").is_some() {
            Some(registry_file()?)
        } else {
            env::home_dir().map(|p| p.join(".yoink").join("plugins.toml"))
        };
        if let Some(path) = store_path {
            let store = read_store(&path)?;
            for entry in store.plugins {
                ensure!(
                    entry.dir.is_absolute(),
                    "registered plugin '{}' must use an absolute path",
                    entry.id
                );
                let manifest = entry.dir.join("plugin.toml");
                let plugin = load_manifest(&manifest, "registered").with_context(|| {
                    format!(
                        "failed to load registered plugin '{}' from {} (run `yoink plugin remove {}` to unregister)",
                        entry.id,
                        entry.dir.display(),
                        entry.id
                    )
                })?;
                ensure!(
                    plugin.id == entry.id,
                    "registered plugin '{}' changed its id to '{}' in {}",
                    entry.id,
                    plugin.id,
                    manifest.display()
                );
                ensure!(
                    !plugins.iter().any(|x: &Plugin| x.id == plugin.id),
                    "duplicate plugin id: {}",
                    plugin.id
                );
                plugins.push(plugin);
            }
        }
        if let Some(dir) = env::var_os("YOINK_PLUGIN_DIR") {
            for plugin in read_dir(Path::new(&dir), "env")? {
                ensure!(
                    !plugins.iter().any(|x| x.id == plugin.id),
                    "duplicate plugin id: {}",
                    plugin.id
                );
                plugins.push(plugin);
            }
        }
        plugins.sort_by(|a, b| b.priority.cmp(&a.priority).then(a.id.cmp(&b.id)));
        Ok(Self(plugins))
    }

    pub fn from_dir(dir: &Path) -> Result<Self> {
        let mut plugins = read_dir(dir, "env")?;
        plugins.sort_by(|a, b| b.priority.cmp(&a.priority).then(a.id.cmp(&b.id)));
        Ok(Self(plugins))
    }

    pub fn list(&self) -> impl Iterator<Item = &str> {
        BUILTINS
            .into_iter()
            .chain(self.0.iter().map(|p| p.id.as_str()))
    }

    pub fn details(&self) -> Vec<PluginInfo> {
        let mut items = vec![
            PluginInfo {
                id: "http".into(),
                name: "HTTP".into(),
                kind: "builtin",
                source: "builtin",
                domains: Vec::new(),
                cookie_domains: Vec::new(),
                capabilities: vec!["inspect".into(), "download".into()],
                presets: Vec::new(),
                priority: 0,
                dir: None,
            },
            PluginInfo {
                id: "yt-dlp".into(),
                name: "yt-dlp".into(),
                kind: "builtin",
                source: "builtin",
                domains: VIDEO.iter().map(|&d| d.to_owned()).collect(),
                cookie_domains: Vec::new(),
                capabilities: vec!["inspect".into(), "download".into(), "collection".into()],
                presets: Vec::new(),
                priority: 0,
                dir: None,
            },
            PluginInfo {
                id: "gallery-dl".into(),
                name: "gallery-dl".into(),
                kind: "builtin",
                source: "builtin",
                domains: GALLERY.iter().map(|&d| d.to_owned()).collect(),
                cookie_domains: Vec::new(),
                capabilities: vec!["inspect".into(), "download".into(), "collection".into()],
                presets: Vec::new(),
                priority: 0,
                dir: None,
            },
        ];
        items.extend(self.0.iter().map(Plugin::info));
        items
    }

    pub fn external_account_plugins(&self) -> Vec<PluginInfo> {
        self.0
            .iter()
            .filter(|p| p.supports("account"))
            .map(Plugin::info)
            .collect()
    }

    pub fn supports(&self, id: &str, capability: &str) -> bool {
        if let Some(plugin) = self.0.iter().find(|p| p.id == id) {
            return plugin.supports(capability);
        }
        match id {
            "http" => matches!(capability, "inspect" | "download"),
            "yt-dlp" | "gallery-dl" => matches!(capability, "inspect" | "download" | "collection"),
            _ => false,
        }
    }

    pub async fn verify_account(
        &self,
        id: &str,
        auth: &yoink_core::PlatformAuth,
        proxy: Option<&str>,
    ) -> Result<Value> {
        let plugin = self
            .0
            .iter()
            .find(|p| p.id == id)
            .with_context(|| format!("unknown external plugin: {id}"))?;
        ensure!(
            plugin.supports("account"),
            "{id} does not support account verification"
        );
        tokio::time::timeout(
            Duration::from_secs(30),
            plugin.call_rpc("verify_account", json!({"auth": auth, "proxy": proxy})),
        )
        .await
        .context("account verification timed out")?
    }

    pub async fn fetch_collection(
        &self,
        id: &str,
        req: &DownloadRequest,
        limit: usize,
    ) -> Result<collection::CollectionListing> {
        let plugin = self
            .0
            .iter()
            .find(|p| p.id == id)
            .with_context(|| format!("unknown external plugin: {id}"))?;
        ensure!(
            plugin.supports("collection"),
            "{id} does not support collection listing"
        );
        let limit = limit.clamp(1, 200);
        let raw = tokio::time::timeout(
            Duration::from_secs(120),
            plugin.call_rpc(
                "list_collection",
                json!({
                    "url": req.url,
                    "limit": limit,
                    "retries": req.retries,
                    "proxy": req.proxy,
                    "auth": req.platform_auth,
                }),
            ),
        )
        .await
        .context("collection fetch timed out")??;
        let items: Vec<collection::CollectionItem> = raw["items"]
            .as_array()
            .context("plugin list_collection must return an items array")?
            .iter()
            .enumerate()
            .filter_map(|(idx, item)| {
                let url = item["url"].as_str()?.trim().to_owned();
                if !(url.starts_with("http://") || url.starts_with("https://")) {
                    return None;
                }
                let item_id = item["id"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("item-{}", idx + 1));
                let title = item["title"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned)
                    .unwrap_or_else(|| url.clone());
                let author = item["author"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);
                let duration = item["duration"].as_f64().filter(|d| *d > 0.0);
                let item_count = item["item_count"].as_u64().map(|n| n as usize);
                let media_type = match item["media_type"].as_str() {
                    Some("gallery") => "gallery",
                    Some("file") => "file",
                    _ => "video",
                };
                Some(collection::CollectionItem {
                    id: item_id,
                    title,
                    url,
                    author,
                    duration,
                    item_count,
                    media_type,
                })
            })
            .take(limit)
            .collect();
        let title = raw["title"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&req.url)
            .to_owned();
        let total = raw["total"]
            .as_u64()
            .map(|n| n as usize)
            .unwrap_or(items.len())
            .max(items.len());
        let truncated = raw["truncated"].as_bool().unwrap_or(total > items.len());
        Ok(collection::CollectionListing {
            plugin: id.to_owned(),
            source_url: req.url.clone(),
            title,
            total,
            truncated,
            items,
        })
    }

    pub fn detail(&self, id: &str) -> Option<PluginInfo> {
        self.details().into_iter().find(|info| info.id == id)
    }

    pub fn route<'a>(&'a self, input: &str, forced: Option<&str>) -> Result<&'a str> {
        let url = Url::parse(input)?;
        ensure!(
            matches!(url.scheme(), "http" | "https")
                && url.username().is_empty()
                && url.password().is_none(),
            "expected HTTP(S) URL without credentials"
        );
        if let Some(name) = forced {
            return self
                .list()
                .find(|&id| id == name)
                .with_context(|| format!("unknown plugin: {name}"));
        }
        let host = url
            .host_str()
            .context("missing host")?
            .trim_end_matches('.');
        if let Some(p) = self
            .0
            .iter()
            .find(|p| p.domains.iter().any(|d| matches_domain(host, d)))
        {
            return Ok(&p.id);
        }
        if VIDEO.iter().any(|d| matches_domain(host, d)) {
            Ok("yt-dlp")
        } else if GALLERY.iter().any(|d| matches_domain(host, d)) {
            Ok("gallery-dl")
        } else {
            Ok("http")
        }
    }

    pub async fn run(
        &self,
        id: &str,
        req: &DownloadRequest,
        info: bool,
        quality: &str,
        emit: impl FnMut(YoinkEvent),
    ) -> Result<Value> {
        ensure!(req.sha256.is_none(), "--sha256 requires --plugin http");
        let action = async {
            if let Some(plugin) = self.0.iter().find(|p| p.id == id) {
                plugin.call(req, info, quality, emit).await
            } else {
                media::run(id, req, info, quality, emit).await
            }
        };
        let result = if info {
            tokio::time::timeout(Duration::from_secs(120), action)
                .await
                .context("inspection timed out")??
        } else {
            action.await?
        };
        Ok(json!({"plugin":id,"result":result}))
    }
}

pub(crate) async fn drain_stderr(stderr: Option<tokio::process::ChildStderr>) -> String {
    let Some(mut err) = stderr else {
        return String::new();
    };
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    const KEEP: usize = 16 * 1024;
    while let Ok(n) = err.read(&mut chunk).await {
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.len() > KEEP * 2 {
            let drop_len = buf.len() - KEEP;
            buf.drain(..drop_len);
        }
    }
    String::from_utf8_lossy(&buf).into_owned()
}

pub(crate) fn summarize_stderr(raw: &str) -> Option<String> {
    let lines: Vec<&str> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let picked = lines
        .iter()
        .rev()
        .find(|l| l.contains("ERROR:") || l.contains("[error]") || l.starts_with("Error"))
        .or_else(|| lines.last())?;
    let mut out: String = picked.chars().take(240).collect();
    if picked.chars().count() > 240 {
        out.push('…');
    }
    Some(out)
}

// Stop a noisy adapter before it can exhaust the runner's memory.
async fn read_reply(mut child: Child, id: &str) -> Result<Vec<u8>> {
    const MAX: u64 = 16 * 1024 * 1024;
    let stdout = child.stdout.take().context("missing plugin stdout")?;
    let stderr = child.stderr.take();
    let read_out = async move {
        let mut data = Vec::new();
        stdout.take(MAX + 1).read_to_end(&mut data).await?;
        Ok::<Vec<u8>, std::io::Error>(data)
    };
    let (out_res, err_text) = tokio::join!(read_out, drain_stderr(stderr));
    let data = out_res?;
    ensure!(data.len() as u64 <= MAX, "{id} output exceeded 16 MiB");
    let status = child.wait().await?;
    if !status.success() {
        if let Some(detail) = summarize_stderr(&err_text) {
            bail!("{id}: {detail}");
        }
        bail!("{id} exited with {status}");
    }
    Ok(data)
}

impl Plugin {
    async fn call_rpc(&self, method: &str, params: Value) -> Result<Value> {
        self.call_rpc_with_progress(method, params, |_| {}).await
    }

    async fn call_rpc_with_progress(
        &self,
        method: &str,
        params: Value,
        mut emit: impl FnMut(YoinkEvent),
    ) -> Result<Value> {
        const MAX: u64 = 16 * 1024 * 1024;
        let request = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": method,
            "params": params,
        });
        let mut child = Command::new(&self.command)
            .env_remove("YOINK_TOKEN")
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .args(&self.args)
            .current_dir(&self.dir)
            .kill_on_drop(true)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut input = child.stdin.take().unwrap();
        input.write_all(format!("{request}\n").as_bytes()).await?;
        drop(input);

        let stdout = child.stdout.take().context("missing plugin stdout")?;
        let stderr = child.stderr.take();
        let read_out = async move {
            let mut reader = BufReader::new(stdout.take(MAX + 1));
            let mut total_read: u64 = 0;
            let mut last_total: Option<Option<u64>> = None;
            let mut response_buf = String::new();
            let mut line = String::new();

            loop {
                line.clear();
                let n = reader.read_line(&mut line).await?;
                if n == 0 {
                    break;
                }
                total_read += n as u64;
                ensure!(total_read <= MAX, "{} output exceeded 16 MiB", self.id);
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if let Ok(val) = serde_json::from_str::<Value>(trimmed)
                    && val.get("id").is_none()
                    && val["method"].as_str() == Some("progress")
                {
                    let p = &val["params"];
                    let total = p["total"].as_u64().filter(|&t| t > 0);
                    if last_total != Some(total) {
                        emit(YoinkEvent::Started(total));
                        last_total = Some(total);
                    }
                    if let Some(bytes) = p["bytes"].as_u64() {
                        emit(YoinkEvent::Progress(bytes));
                    }
                    continue;
                }
                response_buf.push_str(&line);
            }
            Ok::<String, anyhow::Error>(response_buf)
        };

        let (out_res, err_text) = tokio::join!(read_out, drain_stderr(stderr));
        let out = out_res?;
        let status = child.wait().await?;
        if !status.success() {
            if let Some(detail) = summarize_stderr(&err_text) {
                bail!("{}: {detail}", self.id);
            }
            bail!("{} exited with {status}", self.id);
        }

        let mut reply: Value = serde_json::from_str(out.trim())?;
        ensure!(
            reply["jsonrpc"] == "2.0" && reply["id"] == 1,
            "invalid JSON-RPC response"
        );
        if let Some(e) = reply.get("error") {
            bail!("{}: {}", self.id, e["message"])
        }
        Ok(reply
            .get_mut("result")
            .context("missing plugin result")?
            .take())
    }

    async fn call(
        &self,
        req: &DownloadRequest,
        info: bool,
        quality: &str,
        emit: impl FnMut(YoinkEvent),
    ) -> Result<Value> {
        let method = if info { "inspect" } else { "download" };
        let params = json!({
            "url": req.url,
            "directory": std::path::absolute(&req.directory)?,
            "quality": quality,
            "retries": req.retries,
            "proxy": req.proxy,
            "auth": req.platform_auth,
            "rate_limit": req.rate_limit,
            "output_template": req.output_template,
            "audio_only": req.audio_only,
            "subtitles": req.subtitles,
            "thumbnail": req.thumbnail,
        });
        let result = self.call_rpc_with_progress(method, params, emit).await?;
        if !info {
            ensure!(
                result["files"]
                    .as_array()
                    .is_some_and(|files| !files.is_empty()
                        && files
                            .iter()
                            .all(|p| p.as_str().is_some_and(|s| !s.trim().is_empty()))),
                "{} returned no valid file paths",
                self.id
            );
        }
        Ok(result)
    }
}
