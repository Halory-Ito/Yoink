use futures_util::future::join_all;
use serde::Serialize;
use std::env;
use yoink_download::Downloader;
use yoink_engine::{accounts::AccountStore, queue::Config};
use yoink_plugin::{Registry, tools};

#[derive(Debug, Clone, Serialize)]
pub struct ToolStatus {
    pub id: String,
    pub name: String,
    pub status: &'static str, // "ready" | "missing"
    pub required: bool,
    pub path: Option<String>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlatformStatus {
    pub id: String,
    pub name: String,
    pub category: &'static str, // "direct" | "video" | "gallery" | "plugin"
    pub plugin: String,
    pub domains: Vec<String>,
    pub status: &'static str, // "ready" | "degraded" | "unavailable"
    pub auth_configured: bool,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub probe_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusReport {
    pub tools: Vec<ToolStatus>,
    pub platforms: Vec<PlatformStatus>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProbeResult {
    pub id: String,
    pub reachable: bool,
    pub latency_ms: Option<u64>,
    pub error: Option<String>,
}

struct BuiltinPlatform {
    id: &'static str,
    name: &'static str,
    category: &'static str,
    plugin: &'static str,
    domains: &'static [&'static str],
    needs_ffmpeg: bool,
    probe_url: Option<&'static str>,
}

const PLATFORMS: &[BuiltinPlatform] = &[
    BuiltinPlatform {
        id: "http",
        name: "HTTP(S) 直链",
        category: "direct",
        plugin: "http",
        domains: &[],
        needs_ffmpeg: false,
        probe_url: None,
    },
    BuiltinPlatform {
        id: "youtube",
        name: "YouTube",
        category: "video",
        plugin: "yt-dlp",
        domains: &["youtube.com", "youtu.be", "youtube-nocookie.com"],
        needs_ffmpeg: true,
        probe_url: Some("https://www.youtube.com/"),
    },
    BuiltinPlatform {
        id: "bilibili",
        name: "Bilibili",
        category: "video",
        plugin: "yt-dlp",
        domains: &["bilibili.com", "b23.tv"],
        needs_ffmpeg: true,
        probe_url: Some("https://www.bilibili.com/"),
    },
    BuiltinPlatform {
        id: "tiktok",
        name: "TikTok",
        category: "video",
        plugin: "yt-dlp",
        domains: &["tiktok.com"],
        needs_ffmpeg: false,
        probe_url: Some("https://www.tiktok.com/"),
    },
    BuiltinPlatform {
        id: "vimeo",
        name: "Vimeo",
        category: "video",
        plugin: "yt-dlp",
        domains: &["vimeo.com"],
        needs_ffmpeg: true,
        probe_url: Some("https://vimeo.com/"),
    },
    BuiltinPlatform {
        id: "pixiv",
        name: "Pixiv",
        category: "gallery",
        plugin: "gallery-dl",
        domains: &["pixiv.net", "pixiv.me"],
        needs_ffmpeg: false,
        probe_url: Some("https://www.pixiv.net/"),
    },
    BuiltinPlatform {
        id: "x",
        name: "X (Twitter)",
        category: "gallery",
        plugin: "gallery-dl",
        domains: &["x.com", "twitter.com"],
        needs_ffmpeg: false,
        probe_url: Some("https://x.com/"),
    },
    BuiltinPlatform {
        id: "instagram",
        name: "Instagram",
        category: "gallery",
        plugin: "gallery-dl",
        domains: &["instagram.com"],
        needs_ffmpeg: false,
        probe_url: Some("https://www.instagram.com/"),
    },
    BuiltinPlatform {
        id: "pinterest",
        name: "Pinterest",
        category: "gallery",
        plugin: "gallery-dl",
        domains: &["pinterest.com"],
        needs_ffmpeg: false,
        probe_url: Some("https://www.pinterest.com/"),
    },
    BuiltinPlatform {
        id: "reddit",
        name: "Reddit",
        category: "video",
        plugin: "yt-dlp",
        domains: &["reddit.com", "redd.it", "v.redd.it"],
        needs_ffmpeg: true,
        probe_url: Some("https://www.reddit.com/"),
    },
    BuiltinPlatform {
        id: "soundcloud",
        name: "SoundCloud",
        category: "video",
        plugin: "yt-dlp",
        domains: &["soundcloud.com", "on.soundcloud.com"],
        needs_ffmpeg: false,
        probe_url: Some("https://soundcloud.com/"),
    },
    BuiltinPlatform {
        id: "bandcamp",
        name: "Bandcamp",
        category: "video",
        plugin: "yt-dlp",
        domains: &["bandcamp.com"],
        needs_ffmpeg: false,
        probe_url: Some("https://bandcamp.com/"),
    },
    BuiltinPlatform {
        id: "twitch",
        name: "Twitch",
        category: "video",
        plugin: "yt-dlp",
        domains: &["twitch.tv"],
        needs_ffmpeg: true,
        probe_url: Some("https://www.twitch.tv/"),
    },
    BuiltinPlatform {
        id: "niconico",
        name: "Niconico",
        category: "video",
        plugin: "yt-dlp",
        domains: &["nicovideo.jp", "nico.ms"],
        needs_ffmpeg: true,
        probe_url: Some("https://www.nicovideo.jp/"),
    },
    BuiltinPlatform {
        id: "bluesky",
        name: "Bluesky",
        category: "gallery",
        plugin: "gallery-dl",
        domains: &["bsky.app"],
        needs_ffmpeg: false,
        probe_url: Some("https://bsky.app/"),
    },
    BuiltinPlatform {
        id: "tumblr",
        name: "Tumblr",
        category: "gallery",
        plugin: "gallery-dl",
        domains: &["tumblr.com"],
        needs_ffmpeg: false,
        probe_url: Some("https://www.tumblr.com/"),
    },
    BuiltinPlatform {
        id: "artstation",
        name: "ArtStation",
        category: "gallery",
        plugin: "gallery-dl",
        domains: &["artstation.com"],
        needs_ffmpeg: false,
        probe_url: Some("https://www.artstation.com/"),
    },
    BuiltinPlatform {
        id: "deviantart",
        name: "DeviantArt",
        category: "gallery",
        plugin: "gallery-dl",
        domains: &["deviantart.com", "fav.me"],
        needs_ffmpeg: false,
        probe_url: Some("https://www.deviantart.com/"),
    },
    BuiltinPlatform {
        id: "flickr",
        name: "Flickr",
        category: "gallery",
        plugin: "gallery-dl",
        domains: &["flickr.com", "flic.kr"],
        needs_ffmpeg: false,
        probe_url: Some("https://www.flickr.com/"),
    },
    BuiltinPlatform {
        id: "danbooru",
        name: "Danbooru",
        category: "gallery",
        plugin: "gallery-dl",
        domains: &["danbooru.donmai.us"],
        needs_ffmpeg: false,
        probe_url: Some("https://danbooru.donmai.us/"),
    },
    BuiltinPlatform {
        id: "yandere",
        name: "Yande.re",
        category: "gallery",
        plugin: "gallery-dl",
        domains: &["yande.re"],
        needs_ffmpeg: false,
        probe_url: Some("https://yande.re/"),
    },
    BuiltinPlatform {
        id: "gelbooru",
        name: "Gelbooru",
        category: "gallery",
        plugin: "gallery-dl",
        domains: &["gelbooru.com"],
        needs_ffmpeg: false,
        probe_url: Some("https://gelbooru.com/"),
    },
];

pub fn collect(registry: &Registry, config: &Config, accounts: &AccountStore) -> StatusReport {
    let yt_dlp = tools::find("yt-dlp");
    let gallery_dl = tools::find("gallery-dl");
    let ffmpeg = tools::find("ffmpeg");
    let node = tools::find("node");
    let video_cookies =
        config.video_cookies.is_some() || env::var_os("YOINK_VIDEO_COOKIES").is_some();
    let gallery_config =
        config.gallery_config.is_some() || env::var_os("YOINK_GALLERY_CONFIG").is_some();

    let tools_list = vec![
        ToolStatus {
            id: "http".into(),
            name: "HTTP(S) Engine".into(),
            status: "ready",
            required: true,
            path: None,
            note: "builtin".into(),
        },
        ToolStatus {
            id: "yt-dlp".into(),
            name: "yt-dlp".into(),
            status: if yt_dlp.is_some() { "ready" } else { "missing" },
            required: true,
            path: yt_dlp.as_ref().map(|p| p.display().to_string()),
            note: if yt_dlp.is_some() {
                "ready".into()
            } else {
                "yoink deps install yt-dlp".into()
            },
        },
        ToolStatus {
            id: "gallery-dl".into(),
            name: "gallery-dl".into(),
            status: if gallery_dl.is_some() {
                "ready"
            } else {
                "missing"
            },
            required: true,
            path: gallery_dl.as_ref().map(|p| p.display().to_string()),
            note: if gallery_dl.is_some() {
                "ready".into()
            } else {
                "yoink deps install gallery-dl".into()
            },
        },
        ToolStatus {
            id: "ffmpeg".into(),
            name: "FFmpeg".into(),
            status: if ffmpeg.is_some() { "ready" } else { "missing" },
            required: true,
            path: ffmpeg.as_ref().map(|p| p.display().to_string()),
            note: if ffmpeg.is_some() {
                "ready".into()
            } else {
                "yoink deps install ffmpeg".into()
            },
        },
        ToolStatus {
            id: "node".into(),
            name: "Node.js".into(),
            status: if node.is_some() { "ready" } else { "missing" },
            required: false,
            path: node.as_ref().map(|p| p.display().to_string()),
            note: if node.is_some() {
                "js_runtime".into()
            } else {
                "optional".into()
            },
        },
    ];

    let mut platforms: Vec<PlatformStatus> = PLATFORMS
        .iter()
        .map(|spec| {
            let platform_bound = accounts.is_bound(spec.id);
            let (status, detail, auth_configured) = match spec.plugin {
                "http" => ("ready", "builtin_direct", false),
                "yt-dlp" => {
                    let authed = platform_bound || video_cookies;
                    if yt_dlp.is_none() {
                        ("unavailable", "missing_yt_dlp", authed)
                    } else if spec.needs_ffmpeg && ffmpeg.is_none() {
                        ("degraded", "missing_ffmpeg", authed)
                    } else {
                        ("ready", "ready", authed)
                    }
                }
                "gallery-dl" => {
                    let authed = platform_bound || gallery_config;
                    if gallery_dl.is_none() {
                        ("unavailable", "missing_gallery_dl", authed)
                    } else {
                        ("ready", "ready", authed)
                    }
                }
                _ => ("ready", "ready", false),
            };
            PlatformStatus {
                id: spec.id.into(),
                name: spec.name.into(),
                category: spec.category,
                plugin: spec.plugin.into(),
                domains: spec.domains.iter().map(|&d| d.to_owned()).collect(),
                status,
                auth_configured,
                detail: detail.into(),
                probe_url: spec.probe_url.map(str::to_owned),
            }
        })
        .collect();

    for plugin in registry
        .details()
        .into_iter()
        .filter(|p| p.kind == "external")
    {
        let probe_url = plugin.domains.first().map(|d| format!("https://{d}/"));
        let auth_configured = accounts.is_bound(&plugin.id);
        platforms.push(PlatformStatus {
            id: format!("plugin:{}", plugin.id),
            name: plugin.name,
            category: "plugin",
            plugin: plugin.id,
            domains: plugin.domains,
            status: "ready",
            auth_configured,
            detail: "external_plugin".into(),
            probe_url,
        });
    }

    StatusReport {
        tools: tools_list,
        platforms,
    }
}

pub async fn probe_all(
    registry: &Registry,
    config: &Config,
    accounts: &AccountStore,
    client: &Downloader,
) -> Vec<ProbeResult> {
    let report = collect(registry, config, accounts);
    let tasks = report.platforms.into_iter().filter_map(|platform| {
        let url = platform.probe_url?;
        let id = platform.id;
        Some(async move {
            match client.probe(&url).await {
                Ok(ms) => ProbeResult {
                    id,
                    reachable: true,
                    latency_ms: Some(ms),
                    error: None,
                },
                Err(err) => ProbeResult {
                    id,
                    reachable: false,
                    latency_ms: None,
                    error: Some(err.to_string()),
                },
            }
        })
    });
    join_all(tasks).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_status_for_builtin_tools_and_platforms() {
        let report = collect(
            &Registry::default(),
            &Config::default(),
            &AccountStore::default(),
        );
        assert!(
            report
                .tools
                .iter()
                .any(|t| t.id == "http" && t.status == "ready")
        );
        assert!(
            report
                .platforms
                .iter()
                .any(|p| p.id == "http" && p.status == "ready")
        );
        assert!(report.platforms.iter().any(|p| p.id == "youtube"));
        assert!(report.platforms.iter().any(|p| p.id == "pixiv"));
    }
}
