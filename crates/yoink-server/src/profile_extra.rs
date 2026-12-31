use crate::profile::{DESKTOP_UA, ResolvedProfile, https_url, non_empty};
use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::collections::BTreeMap;
use yoink_download::Downloader;

fn parse_reddit_me(data: &Value) -> Option<ResolvedProfile> {
    let user = data.get("data").filter(|v| v.is_object()).unwrap_or(data);
    let name = non_empty(&user["name"])?;
    let label = non_empty(&user["subreddit"]["title"]).unwrap_or_else(|| name.clone());
    let avatar = non_empty(&user["icon_img"])
        .or_else(|| non_empty(&user["snoovatar_img"]))
        .map(|u| u.replace("&amp;", "&"));
    Some(ResolvedProfile {
        label: Some(label),
        handle: Some(name),
        avatar_url: https_url(avatar),
        avatar_referer: Some("https://www.reddit.com/"),
        folders: Vec::new(),
    })
}

fn parse_soundcloud_me(data: &Value) -> Option<ResolvedProfile> {
    let handle = non_empty(&data["permalink"]).or_else(|| non_empty(&data["username"]))?;
    let label = non_empty(&data["username"]).or_else(|| Some(handle.clone()));
    let avatar = non_empty(&data["avatar_url"]).map(|u| u.replace("-large.", "-t200x200."));
    Some(ResolvedProfile {
        label,
        handle: Some(handle),
        avatar_url: https_url(avatar),
        avatar_referer: Some("https://soundcloud.com/"),
        folders: Vec::new(),
    })
}

fn parse_bandcamp_summary(data: &Value) -> Option<ResolvedProfile> {
    let summary = data
        .get("collection_summary")
        .filter(|v| v.is_object())
        .unwrap_or(data);
    let handle = non_empty(&summary["username"])?;
    let label = non_empty(&summary["name"]).or_else(|| Some(handle.clone()));
    let avatar = summary["image_id"]
        .as_u64()
        .or_else(|| summary["photo_id"].as_u64())
        .map(|id| format!("https://f4.bcbits.com/img/{id:010}_42.jpg"));
    Some(ResolvedProfile {
        label,
        handle: Some(handle),
        avatar_url: avatar,
        avatar_referer: Some("https://bandcamp.com/"),
        folders: Vec::new(),
    })
}

fn parse_twitch_user(data: &Value) -> Option<ResolvedProfile> {
    let user = data
        .pointer("/data/currentUser")
        .or_else(|| data.get("user"))
        .filter(|v| v.is_object())
        .unwrap_or(data);
    let handle = non_empty(&user["login"])?;
    let label = non_empty(&user["displayName"])
        .or_else(|| non_empty(&user["display_name"]))
        .or_else(|| Some(handle.clone()));
    let avatar =
        non_empty(&user["profileImageURL"]).or_else(|| non_empty(&user["profile_image_url"]));
    Some(ResolvedProfile {
        label,
        handle: Some(handle),
        avatar_url: https_url(avatar),
        avatar_referer: Some("https://www.twitch.tv/"),
        folders: Vec::new(),
    })
}

fn parse_niconico_me(data: &Value) -> Option<ResolvedProfile> {
    let user = data.pointer("/data/user").unwrap_or(&data["data"]);
    let handle = user["id"]
        .as_u64()
        .map(|n| n.to_string())
        .or_else(|| non_empty(&user["id"]))?;
    let label = non_empty(&user["nickname"]).or_else(|| Some(handle.clone()));
    let avatar = non_empty(&user["icons"]["large"]).or_else(|| non_empty(&user["icons"]["small"]));
    Some(ResolvedProfile {
        label,
        handle: Some(handle),
        avatar_url: https_url(avatar),
        avatar_referer: Some("https://www.nicovideo.jp/"),
        folders: Vec::new(),
    })
}

fn parse_bluesky_profile(data: &Value) -> Option<ResolvedProfile> {
    let handle = non_empty(&data["handle"])?;
    let label = non_empty(&data["displayName"]).or_else(|| Some(handle.clone()));
    let avatar = non_empty(&data["avatar"]);
    Some(ResolvedProfile {
        label,
        handle: Some(handle),
        avatar_url: https_url(avatar),
        avatar_referer: Some("https://bsky.app/"),
        folders: Vec::new(),
    })
}

fn parse_tumblr_user(data: &Value) -> Option<ResolvedProfile> {
    let user = data.pointer("/response/user")?;
    let handle = non_empty(&user["name"])?;
    let blog = user["blogs"].as_array().and_then(|arr| arr.first());
    let label = blog
        .and_then(|b| non_empty(&b["title"]))
        .or_else(|| Some(handle.clone()));
    let avatar = blog
        .and_then(|b| b["avatar"].as_array())
        .and_then(|arr| arr.first())
        .and_then(|a| non_empty(&a["url"]));
    Some(ResolvedProfile {
        label,
        handle: Some(handle),
        avatar_url: https_url(avatar),
        avatar_referer: Some("https://www.tumblr.com/"),
        folders: Vec::new(),
    })
}

fn parse_artstation_user(data: &Value) -> Option<ResolvedProfile> {
    let handle = non_empty(&data["username"])?;
    let label = non_empty(&data["full_name"]).or_else(|| Some(handle.clone()));
    let avatar = non_empty(&data["large_avatar_url"])
        .or_else(|| non_empty(&data["medium_avatar_url"]))
        .or_else(|| non_empty(&data["small_square_url"]));
    Some(ResolvedProfile {
        label,
        handle: Some(handle),
        avatar_url: https_url(avatar),
        avatar_referer: Some("https://www.artstation.com/"),
        folders: Vec::new(),
    })
}

fn parse_danbooru_profile(data: &Value) -> Option<ResolvedProfile> {
    let handle = non_empty(&data["name"])?;
    Some(ResolvedProfile {
        label: Some(handle.clone()),
        handle: Some(handle),
        avatar_url: None,
        avatar_referer: None,
        folders: Vec::new(),
    })
}

fn extract_json_str(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let pos = text.find(&needle)?;
    let rest = &text[pos + needle.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    let quoted = after.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = quoted.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(esc) = chars.next() {
                match esc {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'n' => out.push('\n'),
                    _ => out.push(esc),
                }
            }
        } else if c == '"' {
            return (!out.trim().is_empty()).then_some(out.trim().to_owned());
        } else {
            out.push(c);
        }
    }
    None
}

async fn fetch_reddit(cookie_header: &str, client: &Downloader) -> Result<ResolvedProfile> {
    let headers = [
        ("Accept", "application/json"),
        ("Referer", "https://www.reddit.com/"),
        ("Cookie", cookie_header),
        ("User-Agent", DESKTOP_UA),
    ];
    let bytes = client
        .request_bytes("GET", "https://www.reddit.com/api/me.json", &headers, None)
        .await
        .context("Reddit cookies appear expired or not logged in")?;
    let data: Value = serde_json::from_slice(&bytes)?;
    parse_reddit_me(&data).context("Reddit account not logged in")
}

async fn fetch_soundcloud(
    cookie_header: &str,
    cookies: &BTreeMap<String, String>,
    client: &Downloader,
) -> Result<ResolvedProfile> {
    let token = cookies
        .get("oauth_token")
        .map(String::as_str)
        .filter(|s| !s.is_empty())
        .context("SoundCloud cookies are missing oauth_token")?;
    let auth = format!("OAuth {token}");
    let headers = [
        ("Authorization", auth.as_str()),
        ("Accept", "application/json"),
        ("Referer", "https://soundcloud.com/"),
        ("Cookie", cookie_header),
        ("User-Agent", DESKTOP_UA),
    ];
    let bytes = client
        .request_bytes("GET", "https://api-v2.soundcloud.com/me", &headers, None)
        .await
        .context("SoundCloud cookies appear expired or not logged in")?;
    let data: Value = serde_json::from_slice(&bytes)?;
    parse_soundcloud_me(&data).context("SoundCloud profile unavailable")
}

async fn fetch_bandcamp(cookie_header: &str, client: &Downloader) -> Result<ResolvedProfile> {
    let headers = [
        ("Accept", "application/json"),
        ("Referer", "https://bandcamp.com/"),
        ("Cookie", cookie_header),
        ("User-Agent", DESKTOP_UA),
    ];
    let bytes = client
        .request_bytes(
            "GET",
            "https://bandcamp.com/api/fan/2/collection_summary",
            &headers,
            None,
        )
        .await
        .context("Bandcamp cookies appear expired or not logged in")?;
    let data: Value = serde_json::from_slice(&bytes)?;
    parse_bandcamp_summary(&data).context("Bandcamp profile unavailable")
}

async fn fetch_twitch(
    cookie_header: &str,
    cookies: &BTreeMap<String, String>,
    client: &Downloader,
) -> Result<ResolvedProfile> {
    let token = cookies
        .get("auth-token")
        .map(String::as_str)
        .filter(|s| !s.is_empty())
        .context("Twitch cookies are missing auth-token")?;
    let auth = format!("OAuth {token}");
    let headers = [
        ("Authorization", auth.as_str()),
        ("Client-Id", "kimne78kx3ncx6brgo4mv6wki5h1ko"),
        ("Content-Type", "application/json"),
        ("Referer", "https://www.twitch.tv/"),
        ("Cookie", cookie_header),
        ("User-Agent", DESKTOP_UA),
    ];
    let body = br#"{"query":"query{currentUser{login displayName profileImageURL(width:150)}}"}"#;
    let bytes = client
        .request_bytes("POST", "https://gql.twitch.tv/gql", &headers, Some(body))
        .await
        .context("Twitch cookies appear expired or not logged in")?;
    let data: Value = serde_json::from_slice(&bytes)?;
    parse_twitch_user(&data).context("Twitch profile unavailable")
}

async fn fetch_niconico(cookie_header: &str, client: &Downloader) -> Result<ResolvedProfile> {
    let headers = [
        ("Accept", "application/json"),
        ("X-Frontend-Id", "6"),
        ("X-Frontend-Version", "0"),
        ("Referer", "https://www.nicovideo.jp/"),
        ("Cookie", cookie_header),
        ("User-Agent", DESKTOP_UA),
    ];
    let bytes = client
        .request_bytes(
            "GET",
            "https://nvapi.nicovideo.jp/v1/users/me",
            &headers,
            None,
        )
        .await
        .context("Niconico cookies appear expired or not logged in")?;
    let data: Value = serde_json::from_slice(&bytes)?;
    parse_niconico_me(&data).context("Niconico profile unavailable")
}

async fn fetch_bluesky(
    stored_handle: Option<&str>,
    client: &Downloader,
) -> Result<ResolvedProfile> {
    let handle = stored_handle
        .map(str::trim)
        .filter(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
        })
        .context("enter your Bluesky handle (e.g. alice.bsky.social) in More Options to verify")?;
    let url = format!("https://public.api.bsky.app/xrpc/app.bsky.actor.getProfile?actor={handle}");
    let headers = [("Accept", "application/json"), ("User-Agent", DESKTOP_UA)];
    let bytes = client
        .request_bytes("GET", &url, &headers, None)
        .await
        .context("Bluesky profile lookup failed")?;
    let data: Value = serde_json::from_slice(&bytes)?;
    parse_bluesky_profile(&data).context("Bluesky profile unavailable")
}

async fn fetch_tumblr(cookie_header: &str, client: &Downloader) -> Result<ResolvedProfile> {
    let headers = [
        ("Accept", "application/json"),
        ("Referer", "https://www.tumblr.com/"),
        ("Cookie", cookie_header),
        ("User-Agent", DESKTOP_UA),
    ];
    let bytes = client
        .request_bytes(
            "GET",
            "https://www.tumblr.com/api/v2/user/info",
            &headers,
            None,
        )
        .await
        .context("Tumblr cookies appear expired or not logged in")?;
    let data: Value = serde_json::from_slice(&bytes)?;
    parse_tumblr_user(&data).context("Tumblr profile unavailable")
}

async fn fetch_artstation(
    cookie_header: &str,
    stored_handle: Option<&str>,
    client: &Downloader,
) -> Result<ResolvedProfile> {
    let headers = [
        ("Accept", "application/json"),
        ("Referer", "https://www.artstation.com/"),
        ("Cookie", cookie_header),
        ("User-Agent", DESKTOP_UA),
    ];
    if let Some(handle) = stored_handle.map(str::trim).filter(|s| !s.is_empty()) {
        let bytes = client
            .request_bytes(
                "GET",
                &format!("https://www.artstation.com/users/{handle}.json"),
                &headers,
                None,
            )
            .await
            .context("ArtStation user lookup failed")?;
        let data: Value = serde_json::from_slice(&bytes)?;
        if let Some(profile) = parse_artstation_user(&data) {
            return Ok(profile);
        }
    }
    let html_bytes = client
        .request_bytes(
            "GET",
            "https://www.artstation.com/myartstation",
            &headers,
            None,
        )
        .await
        .context("ArtStation cookies appear expired or not logged in")?;
    let html = String::from_utf8_lossy(&html_bytes);
    let handle = extract_json_str(&html, "username").context("ArtStation profile unavailable")?;
    let label = extract_json_str(&html, "full_name").or_else(|| Some(handle.clone()));
    let avatar = extract_json_str(&html, "medium_avatar_url");
    Ok(ResolvedProfile {
        label,
        handle: Some(handle),
        avatar_url: https_url(avatar),
        avatar_referer: Some("https://www.artstation.com/"),
        folders: Vec::new(),
    })
}

async fn fetch_deviantart(cookie_header: &str, client: &Downloader) -> Result<ResolvedProfile> {
    let headers = [
        ("Referer", "https://www.deviantart.com/"),
        ("Cookie", cookie_header),
        ("User-Agent", DESKTOP_UA),
    ];
    let bytes = client
        .request_bytes("GET", "https://www.deviantart.com/", &headers, None)
        .await
        .context("DeviantArt cookies appear expired or not logged in")?;
    let html = String::from_utf8_lossy(&bytes);
    let handle = extract_json_str(&html, "username").context("DeviantArt account not logged in")?;
    let avatar = extract_json_str(&html, "usericon");
    Ok(ResolvedProfile {
        label: Some(handle.clone()),
        handle: Some(handle),
        avatar_url: https_url(avatar),
        avatar_referer: Some("https://www.deviantart.com/"),
        folders: Vec::new(),
    })
}

async fn fetch_flickr(cookie_header: &str, client: &Downloader) -> Result<ResolvedProfile> {
    let headers = [
        ("Referer", "https://www.flickr.com/"),
        ("Cookie", cookie_header),
        ("User-Agent", DESKTOP_UA),
    ];
    let bytes = client
        .request_bytes("GET", "https://www.flickr.com/me", &headers, None)
        .await
        .context("Flickr cookies appear expired or not logged in")?;
    let html = String::from_utf8_lossy(&bytes);
    let handle = extract_json_str(&html, "pathAlias")
        .or_else(|| extract_json_str(&html, "username"))
        .context("Flickr account not logged in")?;
    let label = extract_json_str(&html, "username").or_else(|| Some(handle.clone()));
    let avatar = extract_json_str(&html, "buddyicon");
    Ok(ResolvedProfile {
        label,
        handle: Some(handle),
        avatar_url: https_url(avatar),
        avatar_referer: Some("https://www.flickr.com/"),
        folders: Vec::new(),
    })
}

async fn fetch_danbooru(cookie_header: &str, client: &Downloader) -> Result<ResolvedProfile> {
    let headers = [
        ("Accept", "application/json"),
        ("Referer", "https://danbooru.donmai.us/"),
        ("Cookie", cookie_header),
        ("User-Agent", DESKTOP_UA),
    ];
    let bytes = client
        .request_bytes(
            "GET",
            "https://danbooru.donmai.us/profile.json",
            &headers,
            None,
        )
        .await
        .context("Danbooru cookies appear expired or not logged in")?;
    let data: Value = serde_json::from_slice(&bytes)?;
    parse_danbooru_profile(&data).context("Danbooru profile unavailable")
}

async fn fetch_booru_cookie(
    platform: &str,
    url: &str,
    cookie_header: &str,
    cookies: &BTreeMap<String, String>,
    client: &Downloader,
) -> Result<ResolvedProfile> {
    let headers = [
        ("Referer", url),
        ("Cookie", cookie_header),
        ("User-Agent", DESKTOP_UA),
    ];
    let bytes = client
        .request_bytes("GET", url, &headers, None)
        .await
        .with_context(|| format!("{platform} cookies appear expired or not logged in"))?;
    let html = String::from_utf8_lossy(&bytes);
    let handle = cookies
        .get("user_id")
        .or_else(|| cookies.get("login"))
        .cloned()
        .filter(|s| !s.is_empty());
    if let Some(h) = handle {
        return Ok(ResolvedProfile {
            label: Some(h.clone()),
            handle: Some(h),
            avatar_url: None,
            avatar_referer: None,
            folders: Vec::new(),
        });
    }
    if html.contains("Logout") || html.contains("Sign Out") || html.contains("My Account") {
        return Ok(ResolvedProfile::default());
    }
    bail!("{platform} cookies appear expired or not logged in")
}

pub(crate) async fn fetch_extra_profile(
    platform: &str,
    cookie_header: &str,
    cookies: &BTreeMap<String, String>,
    stored_handle: Option<&str>,
    client: &Downloader,
) -> Result<Option<ResolvedProfile>> {
    let profile = match platform {
        "reddit" => fetch_reddit(cookie_header, client).await?,
        "soundcloud" => fetch_soundcloud(cookie_header, cookies, client).await?,
        "bandcamp" => fetch_bandcamp(cookie_header, client).await?,
        "twitch" => fetch_twitch(cookie_header, cookies, client).await?,
        "niconico" => fetch_niconico(cookie_header, client).await?,
        "bluesky" => fetch_bluesky(stored_handle, client).await?,
        "tumblr" => fetch_tumblr(cookie_header, client).await?,
        "artstation" => fetch_artstation(cookie_header, stored_handle, client).await?,
        "deviantart" => fetch_deviantart(cookie_header, client).await?,
        "flickr" => fetch_flickr(cookie_header, client).await?,
        "danbooru" => fetch_danbooru(cookie_header, client).await?,
        "yandere" => {
            fetch_booru_cookie(
                "Yande.re",
                "https://yande.re/user/home",
                cookie_header,
                cookies,
                client,
            )
            .await?
        }
        "gelbooru" => {
            fetch_booru_cookie(
                "Gelbooru",
                "https://gelbooru.com/index.php?page=account&s=home",
                cookie_header,
                cookies,
                client,
            )
            .await?
        }
        _ => return Ok(None),
    };
    Ok(Some(profile))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_overseas_platform_profiles() {
        let r = parse_reddit_me(&json!({
            "data": {"name": "spez_demo", "icon_img": "https://styles.redditmedia.com/icon.png?a=1&amp;b=2"}
        }))
        .unwrap();
        assert_eq!(r.handle.as_deref(), Some("spez_demo"));
        assert_eq!(
            r.avatar_url.as_deref(),
            Some("https://styles.redditmedia.com/icon.png?a=1&b=2")
        );

        let sc = parse_soundcloud_me(&json!({
            "permalink": "dj-demo",
            "username": "DJ Demo",
            "avatar_url": "https://i1.sndcdn.com/avatars-1-large.jpg"
        }))
        .unwrap();
        assert_eq!(sc.handle.as_deref(), Some("dj-demo"));
        assert_eq!(
            sc.avatar_url.as_deref(),
            Some("https://i1.sndcdn.com/avatars-1-t200x200.jpg")
        );

        let bc = parse_bandcamp_summary(&json!({
            "collection_summary": {"username": "fan123", "name": "Fan Name", "image_id": 42}
        }))
        .unwrap();
        assert_eq!(bc.handle.as_deref(), Some("fan123"));
        assert_eq!(
            bc.avatar_url.as_deref(),
            Some("https://f4.bcbits.com/img/0000000042_42.jpg")
        );

        let tw = parse_twitch_user(&json!({
            "data": {"currentUser": {"login": "streamer", "displayName": "Streamer", "profileImageURL": "https://static-cdn.jtvnw.net/a.png"}}
        }))
        .unwrap();
        assert_eq!(tw.handle.as_deref(), Some("streamer"));

        let ni = parse_niconico_me(&json!({
            "data": {"user": {"id": 12345, "nickname": "NicoUser", "icons": {"large": "https://secure-dcdn.cdn.nimg.jp/a.jpg"}}}
        }))
        .unwrap();
        assert_eq!(ni.handle.as_deref(), Some("12345"));
        assert_eq!(ni.label.as_deref(), Some("NicoUser"));

        let bsky = parse_bluesky_profile(&json!({
            "handle": "alice.bsky.social",
            "displayName": "Alice",
            "avatar": "https://cdn.bsky.app/img/avatar.jpeg"
        }))
        .unwrap();
        assert_eq!(bsky.handle.as_deref(), Some("alice.bsky.social"));

        let art = parse_artstation_user(&json!({
            "username": "concept_art",
            "full_name": "Concept Artist",
            "large_avatar_url": "https://cdna.artstation.com/avatar.jpg"
        }))
        .unwrap();
        assert_eq!(art.handle.as_deref(), Some("concept_art"));

        let dan = parse_danbooru_profile(&json!({"name": "tagger"})).unwrap();
        assert_eq!(dan.handle.as_deref(), Some("tagger"));
    }
}
