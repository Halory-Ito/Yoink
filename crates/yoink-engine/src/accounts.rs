use crate::config::home;
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use yoink_core::PlatformAuth;
use yoink_plugin::PluginInfo;

pub const ALLOWED_BROWSERS: [&str; 8] = [
    "edge", "chrome", "firefox", "brave", "chromium", "vivaldi", "opera", "safari",
];

#[derive(Debug, Clone, Copy)]
pub struct PlatformSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub plugin: &'static str,
    pub domains: &'static [&'static str],
    pub cookie_domains: &'static [&'static str],
    pub supports_pixiv_token: bool,
    pub supports_gallery_config: bool,
}

pub const SUPPORTED_PLATFORMS: &[PlatformSpec] = &[
    PlatformSpec {
        id: "youtube",
        name: "YouTube",
        plugin: "yt-dlp",
        domains: &["youtube.com", "youtu.be", "youtube-nocookie.com"],
        cookie_domains: &[".youtube.com"],
        supports_pixiv_token: false,
        supports_gallery_config: false,
    },
    PlatformSpec {
        id: "bilibili",
        name: "Bilibili",
        plugin: "yt-dlp",
        domains: &["bilibili.com", "b23.tv"],
        cookie_domains: &[".bilibili.com"],
        supports_pixiv_token: false,
        supports_gallery_config: false,
    },
    PlatformSpec {
        id: "tiktok",
        name: "TikTok",
        plugin: "yt-dlp",
        domains: &["tiktok.com"],
        cookie_domains: &[".tiktok.com"],
        supports_pixiv_token: false,
        supports_gallery_config: false,
    },
    PlatformSpec {
        id: "vimeo",
        name: "Vimeo",
        plugin: "yt-dlp",
        domains: &["vimeo.com"],
        cookie_domains: &[".vimeo.com"],
        supports_pixiv_token: false,
        supports_gallery_config: false,
    },
    PlatformSpec {
        id: "pixiv",
        name: "Pixiv",
        plugin: "gallery-dl",
        domains: &["pixiv.net", "pixiv.me"],
        cookie_domains: &[".pixiv.net"],
        supports_pixiv_token: true,
        supports_gallery_config: true,
    },
    PlatformSpec {
        id: "x",
        name: "X (Twitter)",
        plugin: "gallery-dl",
        domains: &["x.com", "twitter.com"],
        cookie_domains: &[".x.com", ".twitter.com"],
        supports_pixiv_token: false,
        supports_gallery_config: true,
    },
    PlatformSpec {
        id: "instagram",
        name: "Instagram",
        plugin: "gallery-dl",
        domains: &["instagram.com"],
        cookie_domains: &[".instagram.com"],
        supports_pixiv_token: false,
        supports_gallery_config: true,
    },
    PlatformSpec {
        id: "pinterest",
        name: "Pinterest",
        plugin: "gallery-dl",
        domains: &["pinterest.com"],
        cookie_domains: &[".pinterest.com"],
        supports_pixiv_token: false,
        supports_gallery_config: true,
    },
    PlatformSpec {
        id: "reddit",
        name: "Reddit",
        plugin: "yt-dlp",
        domains: &["reddit.com", "redd.it", "v.redd.it"],
        cookie_domains: &[".reddit.com"],
        supports_pixiv_token: false,
        supports_gallery_config: false,
    },
    PlatformSpec {
        id: "soundcloud",
        name: "SoundCloud",
        plugin: "yt-dlp",
        domains: &["soundcloud.com", "on.soundcloud.com"],
        cookie_domains: &[".soundcloud.com"],
        supports_pixiv_token: false,
        supports_gallery_config: false,
    },
    PlatformSpec {
        id: "bandcamp",
        name: "Bandcamp",
        plugin: "yt-dlp",
        domains: &["bandcamp.com"],
        cookie_domains: &[".bandcamp.com"],
        supports_pixiv_token: false,
        supports_gallery_config: false,
    },
    PlatformSpec {
        id: "twitch",
        name: "Twitch",
        plugin: "yt-dlp",
        domains: &["twitch.tv"],
        cookie_domains: &[".twitch.tv"],
        supports_pixiv_token: false,
        supports_gallery_config: false,
    },
    PlatformSpec {
        id: "niconico",
        name: "Niconico",
        plugin: "yt-dlp",
        domains: &["nicovideo.jp", "nico.ms"],
        cookie_domains: &[".nicovideo.jp"],
        supports_pixiv_token: false,
        supports_gallery_config: false,
    },
    PlatformSpec {
        id: "bluesky",
        name: "Bluesky",
        plugin: "gallery-dl",
        domains: &["bsky.app"],
        cookie_domains: &[".bsky.app"],
        supports_pixiv_token: false,
        supports_gallery_config: true,
    },
    PlatformSpec {
        id: "tumblr",
        name: "Tumblr",
        plugin: "gallery-dl",
        domains: &["tumblr.com"],
        cookie_domains: &[".tumblr.com"],
        supports_pixiv_token: false,
        supports_gallery_config: true,
    },
    PlatformSpec {
        id: "artstation",
        name: "ArtStation",
        plugin: "gallery-dl",
        domains: &["artstation.com"],
        cookie_domains: &[".artstation.com"],
        supports_pixiv_token: false,
        supports_gallery_config: true,
    },
    PlatformSpec {
        id: "deviantart",
        name: "DeviantArt",
        plugin: "gallery-dl",
        domains: &["deviantart.com", "fav.me"],
        cookie_domains: &[".deviantart.com"],
        supports_pixiv_token: false,
        supports_gallery_config: true,
    },
    PlatformSpec {
        id: "flickr",
        name: "Flickr",
        plugin: "gallery-dl",
        domains: &["flickr.com", "flic.kr"],
        cookie_domains: &[".flickr.com"],
        supports_pixiv_token: false,
        supports_gallery_config: true,
    },
    PlatformSpec {
        id: "danbooru",
        name: "Danbooru",
        plugin: "gallery-dl",
        domains: &["danbooru.donmai.us"],
        cookie_domains: &[".danbooru.donmai.us"],
        supports_pixiv_token: false,
        supports_gallery_config: true,
    },
    PlatformSpec {
        id: "yandere",
        name: "Yande.re",
        plugin: "gallery-dl",
        domains: &["yande.re"],
        cookie_domains: &[".yande.re"],
        supports_pixiv_token: false,
        supports_gallery_config: true,
    },
    PlatformSpec {
        id: "gelbooru",
        name: "Gelbooru",
        plugin: "gallery-dl",
        domains: &["gelbooru.com"],
        cookie_domains: &[".gelbooru.com"],
        supports_pixiv_token: false,
        supports_gallery_config: true,
    },
];

pub fn platform_spec(id: &str) -> Option<&'static PlatformSpec> {
    SUPPORTED_PLATFORMS.iter().find(|p| p.id == id)
}

fn matches_domain(host: &str, domain: &str) -> bool {
    host == domain || host.strip_suffix(domain).is_some_and(|p| p.ends_with('.'))
}

pub fn platform_for_url(raw: &str) -> Option<&'static str> {
    let parsed = url::Url::parse(raw).ok()?;
    let host = parsed
        .host_str()?
        .trim_end_matches('.')
        .to_ascii_lowercase();
    SUPPORTED_PLATFORMS
        .iter()
        .find(|spec| spec.domains.iter().any(|d| matches_domain(&host, d)))
        .map(|spec| spec.id)
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StoredAuth {
    Browser {
        browser: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        profile: Option<String>,
    },
    CookiesFile {
        path: PathBuf,
    },
    CookieText {
        managed_path: PathBuf,
        cookie_count: usize,
    },
    PixivToken {
        managed_path: PathBuf,
    },
    GalleryConfig {
        path: PathBuf,
    },
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct StoredAccount {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_path: Option<PathBuf>,
    pub auth: StoredAuth,
    pub updated_epoch: u64,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct AccountStore {
    #[serde(default)]
    pub accounts: BTreeMap<String, StoredAccount>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BindAccountInput {
    pub kind: String,
    #[serde(default)]
    pub browser: Option<String>,
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub file_path: Option<String>,
    #[serde(default)]
    pub secret: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub handle: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CollectionPreset {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub requires_handle: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AccountSummary {
    pub platform: String,
    pub name: String,
    pub plugin: String,
    pub bound: bool,
    pub supports_pixiv_token: bool,
    pub supports_gallery_config: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auth_kind: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub browser: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cookie_count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
    pub has_avatar: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_epoch: Option<u64>,
    pub presets: Vec<CollectionPreset>,
}

pub fn detect_image_format(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some(("png", "image/png"));
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some(("jpg", "image/jpeg"));
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(("webp", "image/webp"));
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some(("gif", "image/gif"));
    }
    None
}

fn validate_optional_text(raw: Option<&str>, max_len: usize, name: &str) -> Result<Option<String>> {
    let Some(text) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    ensure!(
        text.chars().count() <= max_len && !text.chars().any(|c| c.is_control()),
        "invalid {name}"
    );
    Ok(Some(text.to_owned()))
}

fn validate_handle(raw: Option<&str>) -> Result<Option<String>> {
    let Some(text) = raw
        .map(str::trim)
        .map(|s| s.trim_start_matches('@'))
        .filter(|s| !s.is_empty())
    else {
        return Ok(None);
    };
    ensure!(
        text.len() <= 64
            && text
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.')),
        "handle / UID may only contain letters, digits, '_', '-', and '.'"
    );
    Ok(Some(text.to_owned()))
}

fn validate_browser(raw: Option<&str>) -> Result<String> {
    let name = raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .context("browser is required")?
        .to_ascii_lowercase();
    ensure!(
        ALLOWED_BROWSERS.contains(&name.as_str()),
        "unsupported browser: {name}"
    );
    Ok(name)
}

fn validate_browser_profile(raw: Option<&str>) -> Result<Option<String>> {
    let Some(profile) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    ensure!(
        profile.len() <= 64
            && !profile.starts_with('-')
            && profile
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'_' | b'-' | b'.')),
        "invalid browser profile name"
    );
    Ok(Some(profile.to_owned()))
}

pub fn normalize_netscape_cookies(raw: &str, default_domains: &[&str]) -> Result<(String, usize)> {
    let trimmed = raw.trim();
    ensure!(!trimmed.is_empty(), "cookie content cannot be empty");
    ensure!(
        trimmed.len() <= 512 * 1024,
        "cookie content exceeds 512 KiB"
    );

    let looks_netscape = trimmed.lines().any(|line| {
        let l = line.trim();
        l.starts_with("# Netscape HTTP Cookie File")
            || l.starts_with("# HTTP Cookie File")
            || (!l.starts_with('#') && l.split('\t').count() == 7)
    });

    if looks_netscape {
        let mut out = String::from("# Netscape HTTP Cookie File\n");
        let mut count = 0usize;
        for line in trimmed.lines() {
            let clean = line.trim_end_matches('\r');
            if clean.trim().is_empty() {
                continue;
            }
            if clean.starts_with('#') {
                if clean.starts_with("#HttpOnly_") && clean.split('\t').count() == 7 {
                    out.push_str(clean);
                    out.push('\n');
                    count += 1;
                }
                continue;
            }
            ensure!(
                clean.split('\t').count() == 7,
                "invalid Netscape cookie line (expected 7 tab-separated columns)"
            );
            ensure!(
                !clean.chars().any(|c| c.is_control() && c != '\t'),
                "cookie line contains control characters"
            );
            out.push_str(clean);
            out.push('\n');
            count += 1;
        }
        ensure!(count > 0, "no valid cookies found in Netscape text");
        return Ok((out, count));
    }

    // Raw HTTP Cookie header format: "Cookie: a=1; b=2" or "a=1; b=2"
    let flattened = trimmed
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("; ");
    let body = flattened
        .strip_prefix("Cookie:")
        .or_else(|| flattened.strip_prefix("cookie:"))
        .unwrap_or(&flattened)
        .trim();

    let mut pairs = Vec::new();
    for segment in body.split(';') {
        let item = segment.trim();
        if item.is_empty() {
            continue;
        }
        let Some((name, value)) = item.split_once('=') else {
            bail!("invalid cookie pair: expected name=value");
        };
        let name = name.trim();
        let value = value.trim();
        ensure!(
            !name.is_empty()
                && !value.is_empty()
                && !name
                    .chars()
                    .any(|c| c.is_control() || c == '\t' || c.is_whitespace())
                && !value.chars().any(|c| c.is_control() || c == '\t'),
            "invalid cookie name or value"
        );
        pairs.push((name.to_owned(), value.to_owned()));
    }
    ensure!(!pairs.is_empty(), "no valid name=value cookies found");

    let mut out = String::from("# Netscape HTTP Cookie File\n");
    for &domain in default_domains {
        for (name, value) in &pairs {
            out.push_str(&format!("{domain}\tTRUE\t/\tTRUE\t0\t{name}\t{value}\n"));
        }
    }
    Ok((out, pairs.len()))
}

pub fn extract_cookie_map(path: &Path) -> Result<BTreeMap<String, String>> {
    let text = fs::read_to_string(path)
        .with_context(|| format!("failed to read cookies file {}", path.display()))?;
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let clean = line.trim_end_matches('\r');
        if clean.trim().is_empty() {
            continue;
        }
        let data = if let Some(rest) = clean.strip_prefix("#HttpOnly_") {
            rest
        } else if clean.starts_with('#') {
            continue;
        } else {
            clean
        };
        let cols: Vec<&str> = data.split('\t').collect();
        if cols.len() == 7 && !cols[5].is_empty() {
            map.insert(cols[5].to_owned(), cols[6].to_owned());
        }
    }
    ensure!(!map.is_empty(), "no cookies found in {}", path.display());
    Ok(map)
}

pub fn extract_cookie_header(path: &Path) -> Result<String> {
    let text = fs::read_to_string(path)
        .with_context(|| format!("failed to read cookies file {}", path.display()))?;
    let mut pairs = Vec::new();
    for line in text.lines() {
        let clean = line.trim_end_matches('\r');
        if clean.trim().is_empty() {
            continue;
        }
        let data = if let Some(rest) = clean.strip_prefix("#HttpOnly_") {
            rest
        } else if clean.starts_with('#') {
            continue;
        } else {
            clean
        };
        let cols: Vec<&str> = data.split('\t').collect();
        if cols.len() == 7 && !cols[5].is_empty() {
            pairs.push(format!("{}={}", cols[5], cols[6]));
        }
    }
    ensure!(!pairs.is_empty(), "no cookies found in {}", path.display());
    Ok(pairs.join("; "))
}

pub fn read_pixiv_refresh_token(path: &Path) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    let json: serde_json::Value = serde_json::from_str(&raw).ok()?;
    json["extractor"]["pixiv"]["refresh-token"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

pub fn presets_for(platform: &str, handle: Option<&str>) -> Vec<CollectionPreset> {
    let h = handle.map(str::trim).filter(|s| !s.is_empty());
    match platform {
        "youtube" => vec![
            CollectionPreset {
                id: "wl".into(),
                label_key: Some("presetWatchLater".into()),
                label: None,
                url: Some("https://www.youtube.com/playlist?list=WL".into()),
                requires_handle: false,
            },
            CollectionPreset {
                id: "ll".into(),
                label_key: Some("presetLikedVideos".into()),
                label: None,
                url: Some("https://www.youtube.com/playlist?list=LL".into()),
                requires_handle: false,
            },
            CollectionPreset {
                id: "subscriptions".into(),
                label_key: Some("presetSubscriptions".into()),
                label: None,
                url: Some("https://www.youtube.com/feed/subscriptions".into()),
                requires_handle: false,
            },
        ],
        "bilibili" => vec![
            CollectionPreset {
                id: "watchlater".into(),
                label_key: Some("presetWatchLater".into()),
                label: None,
                url: Some("https://www.bilibili.com/watchlater/".into()),
                requires_handle: false,
            },
            CollectionPreset {
                id: "space_videos".into(),
                label_key: Some("presetSpaceVideos".into()),
                label: None,
                url: h
                    .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
                    .map(|uid| format!("https://space.bilibili.com/{uid}/video")),
                requires_handle: true,
            },
        ],
        "pixiv" => vec![
            CollectionPreset {
                id: "bookmarks_public".into(),
                label_key: Some("presetBookmarksPublic".into()),
                label: None,
                url: Some("https://www.pixiv.net/bookmark.php".into()),
                requires_handle: false,
            },
            CollectionPreset {
                id: "bookmarks_private".into(),
                label_key: Some("presetBookmarksPrivate".into()),
                label: None,
                url: Some("https://www.pixiv.net/bookmark.php?rest=hide".into()),
                requires_handle: false,
            },
            CollectionPreset {
                id: "following".into(),
                label_key: Some("presetFollowingWorks".into()),
                label: None,
                url: Some("https://www.pixiv.net/bookmark_new_illust.php".into()),
                requires_handle: false,
            },
        ],
        "x" => vec![
            CollectionPreset {
                id: "bookmarks".into(),
                label_key: Some("presetBookmarks".into()),
                label: None,
                url: Some("https://x.com/i/bookmarks".into()),
                requires_handle: false,
            },
            CollectionPreset {
                id: "likes".into(),
                label_key: Some("presetLikes".into()),
                label: None,
                url: h.map(|u| format!("https://x.com/{u}/likes")),
                requires_handle: true,
            },
            CollectionPreset {
                id: "media".into(),
                label_key: Some("presetUserMedia".into()),
                label: None,
                url: h.map(|u| format!("https://x.com/{u}/media")),
                requires_handle: true,
            },
        ],
        "instagram" => vec![CollectionPreset {
            id: "saved".into(),
            label_key: Some("presetSavedPosts".into()),
            label: None,
            url: h.map(|u| format!("https://www.instagram.com/{u}/saved/all-posts/")),
            requires_handle: true,
        }],
        "pinterest" => vec![
            CollectionPreset {
                id: "saved".into(),
                label_key: Some("presetSavedPins".into()),
                label: None,
                url: h.map(|u| format!("https://www.pinterest.com/{u}/_saved/")),
                requires_handle: true,
            },
            CollectionPreset {
                id: "pins".into(),
                label_key: Some("presetAllPins".into()),
                label: None,
                url: h.map(|u| format!("https://www.pinterest.com/{u}/pins/")),
                requires_handle: true,
            },
        ],
        "tiktok" => vec![CollectionPreset {
            id: "profile".into(),
            label_key: Some("presetUserPosts".into()),
            label: None,
            url: h.map(|u| format!("https://www.tiktok.com/@{u}")),
            requires_handle: true,
        }],
        "vimeo" => vec![
            CollectionPreset {
                id: "watchlater".into(),
                label_key: Some("presetWatchLater".into()),
                label: None,
                url: Some("https://vimeo.com/watchlater".into()),
                requires_handle: false,
            },
            CollectionPreset {
                id: "likes".into(),
                label_key: Some("presetLikedVideos".into()),
                label: None,
                url: h.map(|u| format!("https://vimeo.com/{u}/likes")),
                requires_handle: true,
            },
        ],
        "reddit" => vec![
            CollectionPreset {
                id: "saved".into(),
                label_key: Some("presetSavedPosts".into()),
                label: None,
                url: h.map(|u| format!("https://www.reddit.com/user/{u}/saved/")),
                requires_handle: true,
            },
            CollectionPreset {
                id: "upvoted".into(),
                label_key: Some("presetUpvoted".into()),
                label: None,
                url: h.map(|u| format!("https://www.reddit.com/user/{u}/upvoted/")),
                requires_handle: true,
            },
            CollectionPreset {
                id: "submitted".into(),
                label_key: Some("presetUserPosts".into()),
                label: None,
                url: h.map(|u| format!("https://www.reddit.com/user/{u}/submitted/")),
                requires_handle: true,
            },
        ],
        "soundcloud" => vec![
            CollectionPreset {
                id: "likes".into(),
                label_key: Some("presetLikes".into()),
                label: None,
                url: h.map(|u| format!("https://soundcloud.com/{u}/likes")),
                requires_handle: true,
            },
            CollectionPreset {
                id: "sets".into(),
                label_key: Some("presetPlaylists".into()),
                label: None,
                url: h.map(|u| format!("https://soundcloud.com/{u}/sets")),
                requires_handle: true,
            },
            CollectionPreset {
                id: "tracks".into(),
                label_key: Some("presetTracks".into()),
                label: None,
                url: h.map(|u| format!("https://soundcloud.com/{u}/tracks")),
                requires_handle: true,
            },
        ],
        "bandcamp" => vec![
            CollectionPreset {
                id: "collection".into(),
                label_key: Some("presetCollection".into()),
                label: None,
                url: h.map(|u| format!("https://bandcamp.com/{u}")),
                requires_handle: true,
            },
            CollectionPreset {
                id: "wishlist".into(),
                label_key: Some("presetWishlist".into()),
                label: None,
                url: h.map(|u| format!("https://bandcamp.com/{u}/wishlist")),
                requires_handle: true,
            },
        ],
        "twitch" => vec![
            CollectionPreset {
                id: "videos".into(),
                label_key: Some("presetVods".into()),
                label: None,
                url: h.map(|u| format!("https://www.twitch.tv/{u}/videos")),
                requires_handle: true,
            },
            CollectionPreset {
                id: "clips".into(),
                label_key: Some("presetClips".into()),
                label: None,
                url: h.map(|u| format!("https://www.twitch.tv/{u}/clips")),
                requires_handle: true,
            },
        ],
        "niconico" => vec![
            CollectionPreset {
                id: "watchlater".into(),
                label_key: Some("presetWatchLater".into()),
                label: None,
                url: Some("https://www.nicovideo.jp/my/watchlater".into()),
                requires_handle: false,
            },
            CollectionPreset {
                id: "likes".into(),
                label_key: Some("presetLikedVideos".into()),
                label: None,
                url: Some("https://www.nicovideo.jp/my/history/like".into()),
                requires_handle: false,
            },
            CollectionPreset {
                id: "mylist".into(),
                label_key: Some("presetMylists".into()),
                label: None,
                url: h.map(|u| format!("https://www.nicovideo.jp/user/{u}/mylist")),
                requires_handle: true,
            },
        ],
        "bluesky" => vec![
            CollectionPreset {
                id: "media".into(),
                label_key: Some("presetUserMedia".into()),
                label: None,
                url: h.map(|u| format!("https://bsky.app/profile/{u}/media")),
                requires_handle: true,
            },
            CollectionPreset {
                id: "likes".into(),
                label_key: Some("presetLikes".into()),
                label: None,
                url: h.map(|u| format!("https://bsky.app/profile/{u}/likes")),
                requires_handle: true,
            },
            CollectionPreset {
                id: "posts".into(),
                label_key: Some("presetUserPosts".into()),
                label: None,
                url: h.map(|u| format!("https://bsky.app/profile/{u}")),
                requires_handle: true,
            },
        ],
        "tumblr" => vec![
            CollectionPreset {
                id: "likes".into(),
                label_key: Some("presetLikes".into()),
                label: None,
                url: Some("https://www.tumblr.com/likes".into()),
                requires_handle: false,
            },
            CollectionPreset {
                id: "blog".into(),
                label_key: Some("presetUserPosts".into()),
                label: None,
                url: h.map(|u| format!("https://{u}.tumblr.com/")),
                requires_handle: true,
            },
        ],
        "artstation" => vec![
            CollectionPreset {
                id: "likes".into(),
                label_key: Some("presetLikes".into()),
                label: None,
                url: h.map(|u| format!("https://www.artstation.com/{u}/likes")),
                requires_handle: true,
            },
            CollectionPreset {
                id: "portfolio".into(),
                label_key: Some("presetPortfolio".into()),
                label: None,
                url: h.map(|u| format!("https://www.artstation.com/{u}")),
                requires_handle: true,
            },
        ],
        "deviantart" => vec![
            CollectionPreset {
                id: "favourites".into(),
                label_key: Some("presetFavorites".into()),
                label: None,
                url: h.map(|u| format!("https://www.deviantart.com/{u}/favourites")),
                requires_handle: true,
            },
            CollectionPreset {
                id: "gallery".into(),
                label_key: Some("presetGallery".into()),
                label: None,
                url: h.map(|u| format!("https://www.deviantart.com/{u}/gallery")),
                requires_handle: true,
            },
        ],
        "flickr" => vec![
            CollectionPreset {
                id: "favorites".into(),
                label_key: Some("presetFavorites".into()),
                label: None,
                url: h.map(|u| format!("https://www.flickr.com/photos/{u}/favorites")),
                requires_handle: true,
            },
            CollectionPreset {
                id: "photostream".into(),
                label_key: Some("presetGallery".into()),
                label: None,
                url: h.map(|u| format!("https://www.flickr.com/photos/{u}/")),
                requires_handle: true,
            },
        ],
        "danbooru" => vec![CollectionPreset {
            id: "favorites".into(),
            label_key: Some("presetFavorites".into()),
            label: None,
            url: h.map(|u| format!("https://danbooru.donmai.us/posts?tags=ordfav%3A{u}")),
            requires_handle: true,
        }],
        "yandere" => vec![CollectionPreset {
            id: "favorites".into(),
            label_key: Some("presetFavorites".into()),
            label: None,
            url: h.map(|u| format!("https://yande.re/post?tags=vote%3A3%3A{u}+order%3Avote")),
            requires_handle: true,
        }],
        "gelbooru" => vec![CollectionPreset {
            id: "favorites".into(),
            label_key: Some("presetFavorites".into()),
            label: None,
            url: h.map(|u| format!("https://gelbooru.com/index.php?page=favorites&s=view&id={u}")),
            requires_handle: true,
        }],
        _ => Vec::new(),
    }
}

fn write_private_bytes(path: &Path, content: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    #[cfg(unix)]
    {
        use std::{io::Write, os::unix::fs::OpenOptionsExt};
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)?;
        f.write_all(content)?;
    }
    #[cfg(not(unix))]
    {
        fs::write(&tmp, content)?;
    }
    fs::rename(&tmp, path).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })?;
    Ok(())
}

fn write_private_file(path: &Path, content: &str) -> Result<()> {
    write_private_bytes(path, content.as_bytes())
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl AccountStore {
    pub fn load() -> Result<Self> {
        Self::load_at(&home()?)
    }

    pub fn load_at(root: &Path) -> Result<Self> {
        let path = root.join("accounts.json");
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        serde_json::from_str(&fs::read_to_string(&path)?)
            .with_context(|| format!("invalid {}", path.display()))
    }

    pub fn save(&self) -> Result<()> {
        self.save_at(&home()?)
    }

    pub fn save_at(&self, root: &Path) -> Result<()> {
        let path = root.join("accounts.json");
        write_private_file(&path, &serde_json::to_string_pretty(self)?)
    }

    pub fn is_bound(&self, platform: &str) -> bool {
        self.accounts.contains_key(platform)
    }

    pub fn auth_for_platform(&self, platform: &str) -> Option<PlatformAuth> {
        let account = self.accounts.get(platform)?;
        match &account.auth {
            StoredAuth::Browser { browser, profile } => Some(PlatformAuth {
                browser: Some(browser.clone()),
                browser_profile: profile.clone(),
                cookies_file: None,
                gallery_config: None,
            }),
            StoredAuth::CookiesFile { path } => Some(PlatformAuth {
                browser: None,
                browser_profile: None,
                cookies_file: Some(path.clone()),
                gallery_config: None,
            }),
            StoredAuth::CookieText { managed_path, .. } => Some(PlatformAuth {
                browser: None,
                browser_profile: None,
                cookies_file: Some(managed_path.clone()),
                gallery_config: None,
            }),
            StoredAuth::PixivToken { managed_path }
            | StoredAuth::GalleryConfig { path: managed_path } => Some(PlatformAuth {
                browser: None,
                browser_profile: None,
                cookies_file: None,
                gallery_config: Some(managed_path.clone()),
            }),
        }
    }

    pub fn auth_for_url(&self, url: &str) -> Option<PlatformAuth> {
        platform_for_url(url).and_then(|platform| self.auth_for_platform(platform))
    }

    pub fn cookies_file_for(&self, platform: &str) -> Option<&Path> {
        match &self.accounts.get(platform)?.auth {
            StoredAuth::CookiesFile { path }
            | StoredAuth::CookieText {
                managed_path: path, ..
            } => Some(path.as_path()),
            _ => None,
        }
    }

    pub fn gallery_config_for(&self, platform: &str) -> Option<&Path> {
        match &self.accounts.get(platform)?.auth {
            StoredAuth::PixivToken { managed_path: path } | StoredAuth::GalleryConfig { path } => {
                Some(path.as_path())
            }
            _ => None,
        }
    }

    pub fn avatar_path(&self, platform: &str) -> Option<&Path> {
        self.accounts
            .get(platform)?
            .avatar_path
            .as_deref()
            .filter(|p| p.is_file())
    }

    pub fn summary(&self, platform: &str) -> Option<AccountSummary> {
        let spec = platform_spec(platform)?;
        let stored = self.accounts.get(platform);
        let handle = stored.and_then(|a| a.handle.clone());
        let has_avatar = stored
            .and_then(|a| a.avatar_path.as_deref())
            .is_some_and(Path::is_file);
        let (auth_kind, browser, profile, file_path, cookie_count) = match stored.map(|a| &a.auth) {
            Some(StoredAuth::Browser { browser, profile }) => (
                Some("browser"),
                Some(browser.clone()),
                profile.clone(),
                None,
                None,
            ),
            Some(StoredAuth::CookiesFile { path }) => (
                Some("cookies_file"),
                None,
                None,
                Some(path.display().to_string()),
                None,
            ),
            Some(StoredAuth::CookieText { cookie_count, .. }) => {
                (Some("cookie_text"), None, None, None, Some(*cookie_count))
            }
            Some(StoredAuth::PixivToken { .. }) => (Some("pixiv_token"), None, None, None, None),
            Some(StoredAuth::GalleryConfig { path }) => (
                Some("gallery_config"),
                None,
                None,
                Some(path.display().to_string()),
                None,
            ),
            None => (None, None, None, None, None),
        };
        Some(AccountSummary {
            platform: spec.id.into(),
            name: spec.name.into(),
            plugin: spec.plugin.into(),
            bound: stored.is_some(),
            supports_pixiv_token: spec.supports_pixiv_token,
            supports_gallery_config: spec.supports_gallery_config,
            auth_kind,
            browser,
            profile,
            file_path,
            cookie_count,
            label: stored.and_then(|a| a.label.clone()),
            handle: handle.clone(),
            has_avatar,
            updated_epoch: stored.map(|a| a.updated_epoch),
            presets: presets_for(spec.id, handle.as_deref()),
        })
    }

    pub fn summary_for_plugin(&self, plugin: &PluginInfo) -> AccountSummary {
        let stored = self.accounts.get(&plugin.id);
        let handle = stored.and_then(|a| a.handle.clone());
        let has_avatar = stored
            .and_then(|a| a.avatar_path.as_deref())
            .is_some_and(Path::is_file);
        let (auth_kind, browser, profile, file_path, cookie_count) = match stored.map(|a| &a.auth) {
            Some(StoredAuth::Browser { browser, profile }) => (
                Some("browser"),
                Some(browser.clone()),
                profile.clone(),
                None,
                None,
            ),
            Some(StoredAuth::CookiesFile { path }) => (
                Some("cookies_file"),
                None,
                None,
                Some(path.display().to_string()),
                None,
            ),
            Some(StoredAuth::CookieText { cookie_count, .. }) => {
                (Some("cookie_text"), None, None, None, Some(*cookie_count))
            }
            Some(StoredAuth::PixivToken { .. }) => (Some("pixiv_token"), None, None, None, None),
            Some(StoredAuth::GalleryConfig { path }) => (
                Some("gallery_config"),
                None,
                None,
                Some(path.display().to_string()),
                None,
            ),
            None => (None, None, None, None, None),
        };
        let presets = plugin
            .presets
            .iter()
            .map(|p| {
                let resolved_url = if p.requires_handle || p.url.contains("{handle}") {
                    handle.as_deref().map(|h| p.url.replace("{handle}", h))
                } else {
                    Some(p.url.clone())
                };
                CollectionPreset {
                    id: p.id.clone(),
                    label_key: None,
                    label: Some(p.label.clone()),
                    url: resolved_url,
                    requires_handle: p.requires_handle || p.url.contains("{handle}"),
                }
            })
            .collect();
        AccountSummary {
            platform: plugin.id.clone(),
            name: plugin.name.clone(),
            plugin: plugin.id.clone(),
            bound: stored.is_some(),
            supports_pixiv_token: false,
            supports_gallery_config: false,
            auth_kind,
            browser,
            profile,
            file_path,
            cookie_count,
            label: stored.and_then(|a| a.label.clone()),
            handle,
            has_avatar,
            updated_epoch: stored.map(|a| a.updated_epoch),
            presets,
        }
    }

    pub fn summaries(&self) -> Vec<AccountSummary> {
        SUPPORTED_PLATFORMS
            .iter()
            .filter_map(|spec| self.summary(spec.id))
            .collect()
    }

    pub fn summaries_with_plugins(&self, external: &[PluginInfo]) -> Vec<AccountSummary> {
        let mut items = self.summaries();
        items.extend(external.iter().map(|p| self.summary_for_plugin(p)));
        items
    }

    pub fn bind_for_plugin(
        &mut self,
        plugin: &PluginInfo,
        input: BindAccountInput,
    ) -> Result<AccountSummary> {
        self.bind_for_plugin_at(&home()?, plugin, input)
    }

    pub fn bind_for_plugin_at(
        &mut self,
        root: &Path,
        plugin: &PluginInfo,
        input: BindAccountInput,
    ) -> Result<AccountSummary> {
        let platform = plugin.id.as_str();
        let label = validate_optional_text(input.label.as_deref(), 64, "label")?;
        let handle = validate_handle(input.handle.as_deref())?;
        let existing = self.accounts.get(platform).cloned();
        let cookies_dir = root.join("cookies");
        let domain_refs: Vec<&str> = plugin.cookie_domains.iter().map(String::as_str).collect();

        let auth = match input.kind.as_str() {
            "browser" => StoredAuth::Browser {
                browser: validate_browser(input.browser.as_deref())?,
                profile: validate_browser_profile(input.profile.as_deref())?,
            },
            "cookies_file" => {
                let raw = input
                    .file_path
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .context("cookies file path is required")?;
                let path = PathBuf::from(raw);
                ensure!(path.is_absolute(), "cookies_file must be an absolute path");
                ensure!(path.is_file(), "cookies file not found: {}", path.display());
                StoredAuth::CookiesFile { path }
            }
            "cookie_text" => {
                let secret = input
                    .secret
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                if let Some(raw_cookie) = secret {
                    let (content, count) = normalize_netscape_cookies(raw_cookie, &domain_refs)?;
                    let managed_path = cookies_dir.join(format!("{platform}.txt"));
                    write_private_file(&managed_path, &content)?;
                    StoredAuth::CookieText {
                        managed_path,
                        cookie_count: count,
                    }
                } else if let Some(StoredAccount {
                    auth:
                        StoredAuth::CookieText {
                            managed_path,
                            cookie_count,
                        },
                    ..
                }) = &existing
                    && managed_path.is_file()
                {
                    StoredAuth::CookieText {
                        managed_path: managed_path.clone(),
                        cookie_count: *cookie_count,
                    }
                } else {
                    bail!("cookie text is required");
                }
            }
            other => bail!("unsupported auth kind for plugin {platform}: {other}"),
        };

        let kept_avatar = existing
            .as_ref()
            .and_then(|prev| prev.avatar_path.clone())
            .filter(|p| p.is_file());
        if let Some(prev) = existing
            && let StoredAuth::CookieText { managed_path, .. } = prev.auth
            && !matches!(&auth, StoredAuth::CookieText { .. })
        {
            let _ = fs::remove_file(managed_path);
        }

        self.accounts.insert(
            platform.to_owned(),
            StoredAccount {
                label,
                handle,
                avatar_path: kept_avatar,
                auth,
                updated_epoch: now_epoch(),
            },
        );
        self.save_at(root)?;
        Ok(self.summary_for_plugin(plugin))
    }

    pub fn unbind_for_plugin(&mut self, plugin: &PluginInfo) -> Result<AccountSummary> {
        self.unbind_for_plugin_at(&home()?, plugin)
    }

    pub fn unbind_for_plugin_at(
        &mut self,
        root: &Path,
        plugin: &PluginInfo,
    ) -> Result<AccountSummary> {
        if let Some(removed) = self.accounts.remove(&plugin.id) {
            if let StoredAuth::CookieText { managed_path, .. }
            | StoredAuth::PixivToken { managed_path } = removed.auth
            {
                let _ = fs::remove_file(managed_path);
            }
            if let Some(avatar) = removed.avatar_path {
                let _ = fs::remove_file(avatar);
            }
            self.save_at(root)?;
        }
        Ok(self.summary_for_plugin(plugin))
    }

    pub fn update_identity_for_plugin(
        &mut self,
        plugin: &PluginInfo,
        label: Option<String>,
        handle: Option<String>,
    ) -> Result<AccountSummary> {
        self.update_identity_at_raw(&home()?, &plugin.id, label, handle)?;
        Ok(self.summary_for_plugin(plugin))
    }

    fn update_identity_at_raw(
        &mut self,
        root: &Path,
        platform: &str,
        label: Option<String>,
        handle: Option<String>,
    ) -> Result<()> {
        let entry = self
            .accounts
            .get_mut(platform)
            .with_context(|| format!("account not bound: {platform}"))?;
        if let Some(next_label) = validate_optional_text(label.as_deref(), 64, "label")
            .ok()
            .flatten()
        {
            entry.label = Some(next_label);
        }
        if let Some(next_handle) = validate_handle(handle.as_deref()).ok().flatten() {
            entry.handle = Some(next_handle);
        }
        entry.updated_epoch = now_epoch();
        self.save_at(root)?;
        Ok(())
    }

    pub fn bind(&mut self, platform: &str, input: BindAccountInput) -> Result<AccountSummary> {
        self.bind_at(&home()?, platform, input)
    }

    pub fn bind_at(
        &mut self,
        root: &Path,
        platform: &str,
        input: BindAccountInput,
    ) -> Result<AccountSummary> {
        let spec =
            platform_spec(platform).with_context(|| format!("unsupported platform: {platform}"))?;
        let label = validate_optional_text(input.label.as_deref(), 64, "label")?;
        let handle = validate_handle(input.handle.as_deref())?;
        let existing = self.accounts.get(platform).cloned();
        let cookies_dir = root.join("cookies");

        let auth = match input.kind.as_str() {
            "browser" => StoredAuth::Browser {
                browser: validate_browser(input.browser.as_deref())?,
                profile: validate_browser_profile(input.profile.as_deref())?,
            },
            "cookies_file" => {
                let raw = input
                    .file_path
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .context("cookies file path is required")?;
                let path = PathBuf::from(raw);
                ensure!(path.is_absolute(), "cookies_file must be an absolute path");
                ensure!(path.is_file(), "cookies file not found: {}", path.display());
                StoredAuth::CookiesFile { path }
            }
            "cookie_text" => {
                let secret = input
                    .secret
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                if let Some(raw_cookie) = secret {
                    let (content, count) =
                        normalize_netscape_cookies(raw_cookie, spec.cookie_domains)?;
                    let managed_path = cookies_dir.join(format!("{platform}.txt"));
                    write_private_file(&managed_path, &content)?;
                    StoredAuth::CookieText {
                        managed_path,
                        cookie_count: count,
                    }
                } else if let Some(StoredAccount {
                    auth:
                        StoredAuth::CookieText {
                            managed_path,
                            cookie_count,
                        },
                    ..
                }) = &existing
                    && managed_path.is_file()
                {
                    StoredAuth::CookieText {
                        managed_path: managed_path.clone(),
                        cookie_count: *cookie_count,
                    }
                } else {
                    bail!("cookie text is required");
                }
            }
            "pixiv_token" => {
                ensure!(
                    spec.supports_pixiv_token,
                    "{platform} does not support Pixiv refresh tokens"
                );
                let secret = input
                    .secret
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                if let Some(token) = secret {
                    ensure!(
                        token.len() >= 16
                            && token.len() <= 512
                            && !token.chars().any(|c| c.is_control() || c.is_whitespace()),
                        "invalid Pixiv refresh token"
                    );
                    let managed_path = cookies_dir.join(format!("{platform}.json"));
                    let body = serde_json::to_string_pretty(&serde_json::json!({
                        "extractor": {
                            "pixiv": {
                                "refresh-token": token
                            }
                        }
                    }))?;
                    write_private_file(&managed_path, &body)?;
                    StoredAuth::PixivToken { managed_path }
                } else if let Some(StoredAccount {
                    auth: StoredAuth::PixivToken { managed_path },
                    ..
                }) = &existing
                    && managed_path.is_file()
                {
                    StoredAuth::PixivToken {
                        managed_path: managed_path.clone(),
                    }
                } else {
                    bail!("Pixiv refresh token is required");
                }
            }
            "gallery_config" => {
                ensure!(
                    spec.supports_gallery_config,
                    "{platform} does not use gallery-dl config"
                );
                let raw = input
                    .file_path
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .context("gallery config path is required")?;
                let path = PathBuf::from(raw);
                ensure!(
                    path.is_absolute(),
                    "gallery_config must be an absolute path"
                );
                ensure!(
                    path.is_file(),
                    "gallery config file not found: {}",
                    path.display()
                );
                StoredAuth::GalleryConfig { path }
            }
            other => bail!("unsupported auth kind: {other}"),
        };

        let kept_avatar = existing
            .as_ref()
            .and_then(|prev| prev.avatar_path.clone())
            .filter(|p| p.is_file());

        // Clean up old managed secret file if the user switched auth modes.
        if let Some(prev) = existing {
            let old_managed = match prev.auth {
                StoredAuth::CookieText { managed_path, .. }
                | StoredAuth::PixivToken { managed_path } => Some(managed_path),
                _ => None,
            };
            let new_managed = match &auth {
                StoredAuth::CookieText { managed_path, .. }
                | StoredAuth::PixivToken { managed_path } => Some(managed_path.as_path()),
                _ => None,
            };
            if let Some(old) = old_managed
                && Some(old.as_path()) != new_managed
            {
                let _ = fs::remove_file(old);
            }
        }

        self.accounts.insert(
            platform.to_owned(),
            StoredAccount {
                label,
                handle,
                avatar_path: kept_avatar,
                auth,
                updated_epoch: now_epoch(),
            },
        );
        self.save_at(root)?;
        Ok(self.summary(platform).expect("validated platform"))
    }

    pub fn save_avatar(&mut self, platform: &str, bytes: &[u8]) -> Result<()> {
        self.save_avatar_at(&home()?, platform, bytes)
    }

    pub fn save_avatar_at(&mut self, root: &Path, platform: &str, bytes: &[u8]) -> Result<()> {
        let (ext, _) = detect_image_format(bytes).context("unsupported avatar image format")?;
        let entry = self
            .accounts
            .get_mut(platform)
            .with_context(|| format!("account not bound: {platform}"))?;
        let target = root.join("avatars").join(format!("{platform}.{ext}"));
        write_private_bytes(&target, bytes)?;
        if let Some(old) = entry.avatar_path.as_deref()
            && old != target
        {
            let _ = fs::remove_file(old);
        }
        entry.avatar_path = Some(target);
        entry.updated_epoch = now_epoch();
        self.save_at(root)?;
        Ok(())
    }

    pub fn update_identity(
        &mut self,
        platform: &str,
        label: Option<String>,
        handle: Option<String>,
    ) -> Result<AccountSummary> {
        self.update_identity_at(&home()?, platform, label, handle)
    }

    pub fn update_identity_at(
        &mut self,
        root: &Path,
        platform: &str,
        label: Option<String>,
        handle: Option<String>,
    ) -> Result<AccountSummary> {
        let entry = self
            .accounts
            .get_mut(platform)
            .with_context(|| format!("account not bound: {platform}"))?;
        if let Some(next_label) = validate_optional_text(label.as_deref(), 64, "label")
            .ok()
            .flatten()
        {
            entry.label = Some(next_label);
        }
        if let Some(next_handle) = validate_handle(handle.as_deref()).ok().flatten() {
            entry.handle = Some(next_handle);
        }
        entry.updated_epoch = now_epoch();
        self.save_at(root)?;
        Ok(self.summary(platform).expect("bound platform"))
    }

    pub fn unbind(&mut self, platform: &str) -> Result<AccountSummary> {
        self.unbind_at(&home()?, platform)
    }

    pub fn unbind_at(&mut self, root: &Path, platform: &str) -> Result<AccountSummary> {
        ensure!(
            platform_spec(platform).is_some(),
            "unsupported platform: {platform}"
        );
        if let Some(removed) = self.accounts.remove(platform) {
            match removed.auth {
                StoredAuth::CookieText { managed_path, .. }
                | StoredAuth::PixivToken { managed_path } => {
                    let _ = fs::remove_file(managed_path);
                }
                _ => {}
            }
            if let Some(avatar) = removed.avatar_path {
                let _ = fs::remove_file(avatar);
            }
            self.save_at(root)?;
        }
        Ok(self.summary(platform).expect("validated platform"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_platform_from_urls() {
        assert_eq!(
            platform_for_url("https://www.youtube.com/playlist?list=WL"),
            Some("youtube")
        );
        assert_eq!(
            platform_for_url("https://space.bilibili.com/12345/favlist?fid=99"),
            Some("bilibili")
        );
        assert_eq!(
            platform_for_url("https://www.pixiv.net/bookmark.php"),
            Some("pixiv")
        );
        assert_eq!(
            platform_for_url("https://twitter.com/i/bookmarks"),
            Some("x")
        );
        assert_eq!(platform_for_url("https://example.org/file.zip"), None);
    }

    #[test]
    fn converts_raw_cookie_header_and_netscape_text() -> Result<()> {
        let (content, count) = normalize_netscape_cookies(
            "Cookie: SESSDATA=abc123; bili_jct=xyz789",
            &[".bilibili.com"],
        )?;
        assert_eq!(count, 2);
        assert!(content.starts_with("# Netscape HTTP Cookie File\n"));
        assert!(content.contains(".bilibili.com\tTRUE\t/\tTRUE\t0\tSESSDATA\tabc123\n"));
        assert!(content.contains(".bilibili.com\tTRUE\t/\tTRUE\t0\tbili_jct\txyz789\n"));

        let netscape = "# Netscape HTTP Cookie File\n.youtube.com\tTRUE\t/\tTRUE\t0\tSID\tval\n";
        let (kept, n) = normalize_netscape_cookies(netscape, &[".youtube.com"])?;
        assert_eq!(n, 1);
        assert!(kept.contains("\tSID\tval\n"));

        assert!(normalize_netscape_cookies("not_a_cookie", &[".youtube.com"]).is_err());
        assert!(normalize_netscape_cookies("bad\tname=1", &[".youtube.com"]).is_err());
        Ok(())
    }

    #[test]
    fn binds_redacts_preserves_secret_on_label_edit_and_cleans_up_on_unbind() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut store = AccountStore::load_at(dir.path())?;

        let bound = store.bind_at(
            dir.path(),
            "bilibili",
            BindAccountInput {
                kind: "cookie_text".into(),
                browser: None,
                profile: None,
                file_path: None,
                secret: Some("SESSDATA=secret_val; DedeUserID=42".into()),
                label: Some("Main".into()),
                handle: Some("42".into()),
            },
        )?;
        assert!(bound.bound);
        assert_eq!(bound.auth_kind, Some("cookie_text"));
        assert_eq!(bound.cookie_count, Some(2));
        // Redacted summary must not contain raw secret
        let json_summary = serde_json::to_string(&bound)?;
        assert!(!json_summary.contains("secret_val"));

        let cookie_file = dir.path().join("cookies").join("bilibili.txt");
        assert!(cookie_file.is_file());
        assert_eq!(
            extract_cookie_header(&cookie_file)?,
            "SESSDATA=secret_val; DedeUserID=42"
        );

        // Re-binding label/handle without re-pasting secret preserves existing managed file
        let updated = store.bind_at(
            dir.path(),
            "bilibili",
            BindAccountInput {
                kind: "cookie_text".into(),
                browser: None,
                profile: None,
                file_path: None,
                secret: None,
                label: Some("Renamed".into()),
                handle: Some("42".into()),
            },
        )?;
        assert_eq!(updated.label.as_deref(), Some("Renamed"));
        assert_eq!(updated.cookie_count, Some(2));

        // Save verified avatar and verify cleanup on unbind
        let png_stub = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0];
        assert!(
            store
                .save_avatar_at(dir.path(), "bilibili", b"not-an-image")
                .is_err()
        );
        store.save_avatar_at(dir.path(), "bilibili", &png_stub)?;
        let avatar_file = dir.path().join("avatars").join("bilibili.png");
        assert!(avatar_file.is_file());
        assert!(store.summary("bilibili").unwrap().has_avatar);

        // Reload from disk and resolve auth for URL
        let reloaded = AccountStore::load_at(dir.path())?;
        let auth = reloaded
            .auth_for_url("https://www.bilibili.com/video/BV1xx411c7mD")
            .expect("auth resolved");
        assert_eq!(auth.cookies_file.as_deref(), Some(cookie_file.as_path()));

        // Unbind removes managed cookie file and cached avatar
        let mut reloaded = reloaded;
        let unbound = reloaded.unbind_at(dir.path(), "bilibili")?;
        assert!(!unbound.bound);
        assert!(!unbound.has_avatar);
        assert!(!cookie_file.exists());
        assert!(!avatar_file.exists());
        Ok(())
    }

    #[test]
    fn writes_private_pixiv_config_and_rejects_bad_browser_profiles() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut store = AccountStore::default();
        let pixiv = store.bind_at(
            dir.path(),
            "pixiv",
            BindAccountInput {
                kind: "pixiv_token".into(),
                browser: None,
                profile: None,
                file_path: None,
                secret: Some("abcdefghijklmnopqrstuvwxyz123456".into()),
                label: Some("Pixiv Main".into()),
                handle: None,
            },
        )?;
        assert_eq!(pixiv.auth_kind, Some("pixiv_token"));
        let cfg = dir.path().join("cookies").join("pixiv.json");
        assert!(cfg.is_file());
        let parsed: serde_json::Value = serde_json::from_str(&fs::read_to_string(&cfg)?)?;
        assert_eq!(
            parsed["extractor"]["pixiv"]["refresh-token"],
            "abcdefghijklmnopqrstuvwxyz123456"
        );

        assert!(
            store
                .bind_at(
                    dir.path(),
                    "youtube",
                    BindAccountInput {
                        kind: "browser".into(),
                        browser: Some("edge".into()),
                        profile: Some("--inject".into()),
                        file_path: None,
                        secret: None,
                        label: None,
                        handle: None,
                    }
                )
                .is_err()
        );
        Ok(())
    }
}
