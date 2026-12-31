use crate::{media, read_reply, tools};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use serde_json::Value;
use std::{collections::HashMap, process::Stdio, time::Duration};
use tokio::process::Command;
use yoink_core::DownloadRequest;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CollectionItem {
    pub id: String,
    pub title: String,
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_count: Option<usize>,
    pub media_type: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct CollectionListing {
    pub plugin: String,
    pub source_url: String,
    pub title: String,
    pub total: usize,
    pub truncated: bool,
    pub items: Vec<CollectionItem>,
}

fn non_empty_str(v: &Value) -> Option<String> {
    v.as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn resolve_yt_dlp_entry_url(entry: &Value, root: &Value) -> Option<String> {
    for key in ["webpage_url", "original_url", "url"] {
        if let Some(raw) = non_empty_str(&entry[key])
            && (raw.starts_with("http://") || raw.starts_with("https://"))
        {
            return Some(raw);
        }
    }
    let id = non_empty_str(&entry["id"]).or_else(|| non_empty_str(&entry["url"]))?;
    let ie = non_empty_str(&entry["ie_key"])
        .or_else(|| non_empty_str(&entry["extractor_key"]))
        .or_else(|| non_empty_str(&root["extractor_key"]))
        .unwrap_or_default()
        .to_ascii_lowercase();
    if ie.contains("youtube") {
        return Some(format!("https://www.youtube.com/watch?v={id}"));
    }
    if ie.contains("bilibili") {
        if id.starts_with("BV") || id.starts_with("bv") || id.starts_with("av") {
            return Some(format!("https://www.bilibili.com/video/{id}"));
        }
        return Some(format!("https://www.bilibili.com/video/av{id}"));
    }
    if ie.contains("vimeo") {
        return Some(format!("https://vimeo.com/{id}"));
    }
    if ie.contains("niconico") {
        return Some(format!("https://www.nicovideo.jp/watch/{id}"));
    }
    if ie.contains("twitch:vod") {
        let num = id.strip_prefix('v').unwrap_or(&id);
        return Some(format!("https://www.twitch.tv/videos/{num}"));
    }
    None
}

pub fn parse_yt_dlp_collection(
    data: &Value,
    source_url: &str,
    limit: usize,
) -> Result<CollectionListing> {
    let title = non_empty_str(&data["title"])
        .or_else(|| non_empty_str(&data["playlist_title"]))
        .unwrap_or_else(|| source_url.to_owned());

    let mut items = Vec::new();
    let mut seen = std::collections::HashSet::new();

    if let Some(entries) = data["entries"].as_array() {
        for (idx, entry) in entries.iter().enumerate() {
            if entry.is_null() {
                continue;
            }
            let Some(url) = resolve_yt_dlp_entry_url(entry, data) else {
                continue;
            };
            if !seen.insert(url.clone()) {
                continue;
            }
            let id = non_empty_str(&entry["id"]).unwrap_or_else(|| format!("item-{}", idx + 1));
            let item_title = non_empty_str(&entry["title"]).unwrap_or_else(|| url.clone());
            let author = non_empty_str(&entry["uploader"])
                .or_else(|| non_empty_str(&entry["channel"]))
                .or_else(|| non_empty_str(&data["uploader"]));
            let duration = entry["duration"].as_f64().filter(|d| *d > 0.0);
            items.push(CollectionItem {
                id,
                title: item_title,
                url,
                author,
                duration,
                item_count: None,
                media_type: "video",
            });
            if items.len() >= limit {
                break;
            }
        }
        let reported = data["playlist_count"]
            .as_u64()
            .map(|n| n as usize)
            .unwrap_or(entries.len());
        let total = reported.max(items.len());
        let truncated = total > items.len() || entries.len() >= limit;
        return Ok(CollectionListing {
            plugin: "yt-dlp".into(),
            source_url: source_url.to_owned(),
            title,
            total,
            truncated,
            items,
        });
    }

    // Single video URL fallback
    if let Some(url) = resolve_yt_dlp_entry_url(data, data).or_else(|| Some(source_url.to_owned()))
    {
        let id = non_empty_str(&data["id"]).unwrap_or_else(|| "item-1".into());
        let author = non_empty_str(&data["uploader"]).or_else(|| non_empty_str(&data["channel"]));
        let duration = data["duration"].as_f64().filter(|d| *d > 0.0);
        items.push(CollectionItem {
            id,
            title: title.clone(),
            url,
            author,
            duration,
            item_count: None,
            media_type: "video",
        });
    }

    Ok(CollectionListing {
        plugin: "yt-dlp".into(),
        source_url: source_url.to_owned(),
        title,
        total: items.len(),
        truncated: false,
        items,
    })
}

fn value_id(v: &Value) -> Option<String> {
    if let Some(s) = non_empty_str(v) {
        return Some(s);
    }
    v.as_i64()
        .map(|n| n.to_string())
        .or_else(|| v.as_u64().map(|n| n.to_string()))
}

fn gallery_post_info(
    meta: &Value,
    media_url: Option<&str>,
) -> Option<(String, String, String, Option<String>)> {
    let category = non_empty_str(&meta["category"]).unwrap_or_default();
    match category.as_str() {
        "pixiv" => {
            let id = value_id(&meta["id"])?;
            let url = format!("https://www.pixiv.net/artworks/{id}");
            let title = non_empty_str(&meta["title"]).unwrap_or_else(|| format!("Pixiv #{id}"));
            let author = non_empty_str(&meta["user"]["name"])
                .or_else(|| non_empty_str(&meta["user"]["account"]));
            Some((format!("pixiv:{id}"), url, title, author))
        }
        "twitter" => {
            let id = value_id(&meta["tweet_id"]).or_else(|| value_id(&meta["id"]))?;
            let author = non_empty_str(&meta["author"]["name"])
                .or_else(|| non_empty_str(&meta["user"]["name"]));
            let handle = author.as_deref().unwrap_or("i");
            let url = format!("https://x.com/{handle}/status/{id}");
            let raw_content = non_empty_str(&meta["content"]);
            let title = raw_content
                .map(|text| {
                    let first = text.lines().next().unwrap_or(&text).trim();
                    let mut short: String = first.chars().take(80).collect();
                    if first.chars().count() > 80 {
                        short.push('…');
                    }
                    short
                })
                .unwrap_or_else(|| format!("Post #{id}"));
            Some((format!("x:{id}"), url, title, author))
        }
        "instagram" => {
            let shortcode = non_empty_str(&meta["post_shortcode"])
                .or_else(|| non_empty_str(&meta["shortcode"]))
                .or_else(|| value_id(&meta["post_id"]))?;
            let url = format!("https://www.instagram.com/p/{shortcode}/");
            let author = non_empty_str(&meta["username"]);
            let title = non_empty_str(&meta["description"])
                .map(|s| s.lines().next().unwrap_or(&s).chars().take(80).collect())
                .unwrap_or_else(|| format!("Instagram {shortcode}"));
            Some((format!("ig:{shortcode}"), url, title, author))
        }
        "pinterest" => {
            let id = value_id(&meta["id"])?;
            let url = format!("https://www.pinterest.com/pin/{id}/");
            let author = non_empty_str(&meta["pinner"]["username"])
                .or_else(|| non_empty_str(&meta["board"]["name"]));
            let title = non_empty_str(&meta["title"])
                .or_else(|| non_empty_str(&meta["description"]))
                .map(|s| s.lines().next().unwrap_or(&s).chars().take(80).collect())
                .unwrap_or_else(|| format!("Pin #{id}"));
            Some((format!("pin:{id}"), url, title, author))
        }
        "bluesky" => {
            let id = value_id(&meta["post_id"]).or_else(|| value_id(&meta["cid"]))?;
            let handle = non_empty_str(&meta["author"]["handle"])
                .or_else(|| non_empty_str(&meta["user"]["handle"]))?;
            let url = format!("https://bsky.app/profile/{handle}/post/{id}");
            let title = non_empty_str(&meta["text"])
                .map(|s| s.lines().next().unwrap_or(&s).chars().take(80).collect())
                .unwrap_or_else(|| format!("Bluesky {id}"));
            let author = non_empty_str(&meta["author"]["displayName"]).or(Some(handle));
            Some((format!("bsky:{id}"), url, title, author))
        }
        "tumblr" => {
            let id = value_id(&meta["id"])?;
            let url = non_empty_str(&meta["post_url"])
                .or_else(|| {
                    non_empty_str(&meta["blog_name"])
                        .map(|b| format!("https://{b}.tumblr.com/post/{id}"))
                })
                .or_else(|| media_url.map(str::to_owned))?;
            let title = non_empty_str(&meta["summary"])
                .map(|s| s.lines().next().unwrap_or(&s).chars().take(80).collect())
                .unwrap_or_else(|| format!("Tumblr #{id}"));
            let author = non_empty_str(&meta["blog_name"]);
            Some((format!("tumblr:{id}"), url, title, author))
        }
        "artstation" => {
            let hash_id = non_empty_str(&meta["hash_id"]).or_else(|| value_id(&meta["id"]))?;
            let url = non_empty_str(&meta["permalink"])
                .unwrap_or_else(|| format!("https://www.artstation.com/artwork/{hash_id}"));
            let title =
                non_empty_str(&meta["title"]).unwrap_or_else(|| format!("Artwork {hash_id}"));
            let author = non_empty_str(&meta["user"]["full_name"])
                .or_else(|| non_empty_str(&meta["user"]["username"]));
            Some((format!("artstation:{hash_id}"), url, title, author))
        }
        "deviantart" => {
            let id = value_id(&meta["index"]).or_else(|| value_id(&meta["id"]))?;
            let url = non_empty_str(&meta["url"]).or_else(|| media_url.map(str::to_owned))?;
            let title = non_empty_str(&meta["title"]).unwrap_or_else(|| format!("Deviation #{id}"));
            let author = non_empty_str(&meta["author"]["username"])
                .or_else(|| non_empty_str(&meta["username"]));
            Some((format!("da:{id}"), url, title, author))
        }
        "flickr" => {
            let id = value_id(&meta["id"])?;
            let owner = non_empty_str(&meta["owner"]["path_alias"])
                .or_else(|| non_empty_str(&meta["owner"]["nsid"]))
                .or_else(|| non_empty_str(&meta["user"]["path_alias"]));
            let url = owner
                .as_deref()
                .map(|o| format!("https://www.flickr.com/photos/{o}/{id}/"))
                .or_else(|| media_url.map(str::to_owned))?;
            let title = non_empty_str(&meta["title"]).unwrap_or_else(|| format!("Flickr #{id}"));
            let author = non_empty_str(&meta["owner"]["username"]).or(owner);
            Some((format!("flickr:{id}"), url, title, author))
        }
        "danbooru" => {
            let id = value_id(&meta["id"])?;
            let url = format!("https://danbooru.donmai.us/posts/{id}");
            let artist = non_empty_str(&meta["tag_string_artist"]);
            let title = non_empty_str(&meta["tag_string_character"])
                .map(|s| format!("#{id} · {s}"))
                .unwrap_or_else(|| format!("Danbooru #{id}"));
            Some((format!("danbooru:{id}"), url, title, artist))
        }
        "yandere" => {
            let id = value_id(&meta["id"])?;
            let url = format!("https://yande.re/post/show/{id}");
            let author = non_empty_str(&meta["author"]);
            let title = format!("Yande.re #{id}");
            Some((format!("yandere:{id}"), url, title, author))
        }
        "gelbooru" => {
            let id = value_id(&meta["id"])?;
            let url = format!("https://gelbooru.com/index.php?page=post&s=view&id={id}");
            let title = format!("Gelbooru #{id}");
            Some((format!("gelbooru:{id}"), url, title, None))
        }
        _ => {
            let url = non_empty_str(&meta["post_url"])
                .or_else(|| non_empty_str(&meta["webpage_url"]))
                .or_else(|| media_url.map(str::to_owned))?;
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return None;
            }
            let title = non_empty_str(&meta["title"])
                .or_else(|| non_empty_str(&meta["filename"]))
                .unwrap_or_else(|| url.clone());
            let author = non_empty_str(&meta["uploader"]).or_else(|| non_empty_str(&meta["user"]));
            Some((format!("gen:{url}"), url, title, author))
        }
    }
}

pub fn parse_gallery_dl_collection(
    data: &Value,
    source_url: &str,
    limit: usize,
) -> Result<CollectionListing> {
    let records = data
        .as_array()
        .context("expected JSON array from gallery-dl")?;

    let mut collection_title: Option<String> = None;
    let mut items: Vec<CollectionItem> = Vec::new();
    let mut index_by_key: HashMap<String, usize> = HashMap::new();
    let mut truncated = false;

    for row in records {
        let Some(arr) = row.as_array() else { continue };
        let Some(tag) = arr.first().and_then(Value::as_i64) else {
            continue;
        };
        match tag {
            2 => {
                if let Some(meta) = arr.get(1)
                    && collection_title.is_none()
                {
                    collection_title = non_empty_str(&meta["board"]["name"])
                        .or_else(|| non_empty_str(&meta["subcategory"]))
                        .or_else(|| non_empty_str(&meta["user"]["name"]))
                        .or_else(|| non_empty_str(&meta["username"]));
                }
            }
            3 | 6 => {
                let media_url = arr.get(1).and_then(Value::as_str);
                let meta = arr.get(2).unwrap_or(&Value::Null);
                let Some((key, url, title, author)) = gallery_post_info(meta, media_url) else {
                    continue;
                };
                if let Some(&existing_idx) = index_by_key.get(&key) {
                    if let Some(count) = items[existing_idx].item_count.as_mut() {
                        *count += 1;
                    }
                    continue;
                }
                if items.len() >= limit {
                    truncated = true;
                    break;
                }
                let idx = items.len();
                index_by_key.insert(key.clone(), idx);
                items.push(CollectionItem {
                    id: key,
                    title,
                    url,
                    author,
                    duration: None,
                    item_count: Some(1),
                    media_type: "gallery",
                });
            }
            _ => {}
        }
    }

    Ok(CollectionListing {
        plugin: "gallery-dl".into(),
        source_url: source_url.to_owned(),
        title: collection_title.unwrap_or_else(|| source_url.to_owned()),
        total: items.len(),
        truncated,
        items,
    })
}

pub async fn fetch(
    plugin_id: &str,
    req: &DownloadRequest,
    limit: usize,
) -> Result<CollectionListing> {
    let limit = limit.clamp(1, 200);
    ensure!(
        matches!(plugin_id, "yt-dlp" | "gallery-dl"),
        "collection listing requires yt-dlp or gallery-dl"
    );
    let path = tools::find(plugin_id)
        .with_context(|| format!("{plugin_id} missing, run yoink deps install {plugin_id}"))?;

    let mut cmd = Command::new(path);
    cmd.kill_on_drop(true)
        .env_remove("YOINK_TOKEN")
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8");

    if plugin_id == "yt-dlp" {
        cmd.args([
            "--ignore-config",
            "--no-plugin-dirs",
            "--flat-playlist",
            "--no-progress",
            "--dump-single-json",
            "--encoding",
            "utf-8",
            "--playlist-end",
            &limit.to_string(),
            "--retries",
            &req.retries.to_string(),
        ]);
        if let Some(proxy) = req
            .proxy
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            cmd.arg("--proxy").arg(proxy);
        }
        media::apply_yt_dlp_auth(&mut cmd, req);
        if tools::find("node").is_some() {
            cmd.args(["--js-runtimes", "node"]);
        }
    } else {
        let max_files = limit.saturating_mul(10).min(1000);
        cmd.args([
            "--config-ignore",
            "--no-colors",
            "--simulate",
            "--dump-json",
            "--post-range",
            &format!("1-{limit}"),
            "--range",
            &format!("1-{max_files}"),
            "-R",
            &req.retries.to_string(),
        ]);
        if let Some(proxy) = req
            .proxy
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            cmd.arg("--proxy").arg(proxy);
        }
        media::apply_gallery_dl_auth(&mut cmd, req);
    }

    let child = cmd.arg("--").arg(&req.url).stdout(Stdio::piped()).spawn()?;
    let out = tokio::time::timeout(Duration::from_secs(120), read_reply(child, plugin_id))
        .await
        .context("collection fetch timed out")??;
    let data: Value = serde_json::from_slice(&out)?;

    if plugin_id == "yt-dlp" {
        parse_yt_dlp_collection(&data, &req.url, limit)
    } else {
        parse_gallery_dl_collection(&data, &req.url, limit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_yt_dlp_flat_playlist_and_builds_canonical_urls() -> Result<()> {
        let sample = json!({
            "title": "Watch Later",
            "extractor_key": "YoutubeTab",
            "playlist_count": 42,
            "entries": [
                {"id": "dQw4w9WgXcQ", "title": "First Video", "uploader": "Rick", "duration": 212.0, "ie_key": "Youtube"},
                {"id": "BV1xx411c7mD", "title": "Bili Video", "uploader": "UP", "ie_key": "BiliBili"},
                {"id": "deleted", "title": "[Deleted video]"}
            ]
        });
        let listing =
            parse_yt_dlp_collection(&sample, "https://www.youtube.com/playlist?list=WL", 50)?;
        assert_eq!(listing.title, "Watch Later");
        assert_eq!(listing.total, 42);
        assert!(listing.truncated);
        assert_eq!(listing.items.len(), 3);
        assert_eq!(
            listing.items[0].url,
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
        );
        assert_eq!(
            listing.items[1].url,
            "https://www.bilibili.com/video/BV1xx411c7mD"
        );
        Ok(())
    }

    #[test]
    fn parses_and_deduplicates_gallery_dl_pixiv_and_twitter_posts() -> Result<()> {
        let sample = json!([
            [2, {"category": "pixiv", "subcategory": "favorite"}],
            [3, "https://i.pximg.net/img-original/1_p0.png", {"category": "pixiv", "id": 123456, "title": "Sunset", "user": {"name": "Alice"}}],
            [3, "https://i.pximg.net/img-original/1_p1.png", {"category": "pixiv", "id": 123456, "title": "Sunset", "user": {"name": "Alice"}}],
            [3, "https://pbs.twimg.com/media/a.jpg", {"category": "twitter", "tweet_id": 999888, "content": "Hello X\nLine 2", "author": {"name": "bob"}}],
            [3, "https://pbs.twimg.com/media/b.jpg", {"category": "twitter", "tweet_id": 999888, "content": "Hello X\nLine 2", "author": {"name": "bob"}}]
        ]);
        let listing =
            parse_gallery_dl_collection(&sample, "https://www.pixiv.net/bookmark.php", 20)?;
        assert_eq!(listing.items.len(), 2);
        assert_eq!(
            listing.items[0].url,
            "https://www.pixiv.net/artworks/123456"
        );
        assert_eq!(listing.items[0].item_count, Some(2));
        assert_eq!(listing.items[0].author.as_deref(), Some("Alice"));
        assert_eq!(listing.items[1].url, "https://x.com/bob/status/999888");
        assert_eq!(listing.items[1].title, "Hello X");
        assert_eq!(listing.items[1].item_count, Some(2));
        Ok(())
    }
}
