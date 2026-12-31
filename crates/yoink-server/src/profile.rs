use crate::accounts_api::RemoteFolder;
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    process::Stdio,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::process::Command;
use yoink_download::Downloader;
use yoink_engine::accounts::{
    AccountStore, StoredAuth, extract_cookie_header, extract_cookie_map, platform_spec,
    read_pixiv_refresh_token,
};
use yoink_plugin::tools;

pub(crate) const DESKTOP_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const X_WEB_BEARER: &str = "Bearer AAAAAAAAAAAAAAAAAAAAANRILgAAAAAAnNwIzUejRCOuH5E6I8xnZz4puTs%3D1Zv7ttfk8LF81IUq16cHjhLTvJu4FA33AGWWjCpTnA";
const PIXIV_CLIENT_ID: &str = "MOBrBDS8blbauoSck0ZfDbtuzpyT";
const PIXIV_CLIENT_SECRET: &str = "lsACyCD94FhDUtGTXi3QzcFE2uU1hqtDaKeqrdwj";
const PIXIV_HASH_SECRET: &str = "28c1fdd170a5204386cb1313c7077b34f83e4aaf4aa829ce78c231e05b0bae2c";
const IG_WEB_APP_ID: &str = "936619743392459";

#[derive(Debug, Clone, Default)]
pub(crate) struct ResolvedProfile {
    pub label: Option<String>,
    pub handle: Option<String>,
    pub avatar_url: Option<String>,
    pub avatar_referer: Option<&'static str>,
    pub folders: Vec<RemoteFolder>,
}

pub(crate) fn non_empty(v: &Value) -> Option<String> {
    v.as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

pub(crate) fn https_url(raw: Option<String>) -> Option<String> {
    let url = raw?;
    if url.starts_with("https://") {
        Some(url)
    } else if let Some(rest) = url.strip_prefix("http://") {
        Some(format!("https://{rest}"))
    } else if url.starts_with("//") {
        Some(format!("https:{url}"))
    } else {
        None
    }
}

/// Minimal RFC 3174 SHA-1 for YouTube SAPISIDHASH authorization header.
fn sha1_hex(input: &[u8]) -> String {
    let mut h0: u32 = 0x6745_2301;
    let mut h1: u32 = 0xEFCD_AB89;
    let mut h2: u32 = 0x98BA_DCFE;
    let mut h3: u32 = 0x1032_5476;
    let mut h4: u32 = 0xC3D2_E1F0;

    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut msg = input.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A82_7999),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }
    format!("{h0:08x}{h1:08x}{h2:08x}{h3:08x}{h4:08x}")
}

/// Minimal RFC 1321 MD5 for Pixiv App API X-Client-Hash header.
fn md5_hex(input: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];

    let mut a0: u32 = 0x6745_2301;
    let mut b0: u32 = 0xEFCD_AB89;
    let mut c0: u32 = 0x98BA_DCFE;
    let mut d0: u32 = 0x1032_5476;

    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut msg = input.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    for chunk in msg.as_chunks::<64>().0 {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(S[i]));
            a = temp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = String::with_capacity(32);
    for word in [a0, b0, c0, d0] {
        for byte in word.to_le_bytes() {
            out.push_str(&format!("{byte:02x}"));
        }
    }
    out
}

fn utc_iso8601_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Howard Hinnant civil-from-days algorithm (UTC, zero external crate needed).
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let sec = rem % 60;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{min:02}:{sec:02}+00:00")
}

fn form_encode(pairs: &[(&str, &str)]) -> String {
    let mut out = String::new();
    for (idx, &(k, v)) in pairs.iter().enumerate() {
        if idx > 0 {
            out.push('&');
        }
        for (part_idx, part) in [k, v].iter().enumerate() {
            if part_idx == 1 {
                out.push('=');
            }
            for b in part.bytes() {
                if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                    out.push(b as char);
                } else {
                    out.push_str(&format!("%{b:02X}"));
                }
            }
        }
    }
    out
}

async fn extract_browser_cookies(
    browser: &str,
    profile: Option<&str>,
    domains: &[&str],
) -> Option<(String, BTreeMap<String, String>)> {
    let yt_dlp = tools::find("yt-dlp")?;
    let python = yt_dlp
        .parent()?
        .join(format!("python{}", std::env::consts::EXE_SUFFIX));
    if !python.is_file() {
        return None;
    }
    let script = r#"
import json, sys
from yt_dlp.cookies import extract_cookies_from_browser
browser = sys.argv[1]
profile = sys.argv[2] or None
domains = [d.lower() for d in sys.argv[3:]]
jar = extract_cookies_from_browser(browser, profile)
out = {}
for c in jar:
    dom = (c.domain or "").lstrip(".").lower()
    if any(dom == d or dom.endswith("." + d) for d in domains):
        out[c.name] = c.value
print(json.dumps(out))
"#;
    let mut cmd = Command::new(python);
    cmd.kill_on_drop(true)
        .env_remove("YOINK_TOKEN")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .args(["-I", "-c", script, browser, profile.unwrap_or("")])
        .args(domains);
    let output = tokio::time::timeout(Duration::from_secs(10), cmd.output())
        .await
        .ok()?
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let map: BTreeMap<String, String> = serde_json::from_slice(&output.stdout).ok()?;
    if map.is_empty() {
        return None;
    }
    let header = map
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("; ");
    Some((header, map))
}

async fn resolve_cookies(
    platform: &str,
    store: &AccountStore,
) -> Result<Option<(String, BTreeMap<String, String>)>> {
    if let Some(path) = store.cookies_file_for(platform) {
        let header = extract_cookie_header(path)?;
        let map = extract_cookie_map(path)?;
        return Ok(Some((header, map)));
    }
    if let Some(StoredAuth::Browser { browser, profile }) =
        store.accounts.get(platform).map(|a| &a.auth)
        && let Some(spec) = platform_spec(platform)
    {
        return Ok(extract_browser_cookies(browser, profile.as_deref(), spec.domains).await);
    }
    Ok(None)
}

pub(crate) fn parse_x_profile(data: &Value) -> Option<ResolvedProfile> {
    let handle = non_empty(&data["screen_name"])?;
    let label = non_empty(&data["name"]).or_else(|| Some(handle.clone()));
    let avatar_url = https_url(
        non_empty(&data["profile_image_url_https"])
            .or_else(|| non_empty(&data["profile_image_url"])),
    )
    .map(|u| u.replace("_normal.", "_200x200."));
    Some(ResolvedProfile {
        label,
        handle: Some(handle),
        avatar_url,
        avatar_referer: Some("https://x.com/"),
        folders: Vec::new(),
    })
}

fn find_json_object_by_key<'a>(v: &'a Value, target: &str) -> Option<&'a Value> {
    match v {
        Value::Object(map) => {
            if let Some(found) = map.get(target) {
                return Some(found);
            }
            for val in map.values() {
                if let Some(found) = find_json_object_by_key(val, target) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr
            .iter()
            .find_map(|item| find_json_object_by_key(item, target)),
        _ => None,
    }
}

pub(crate) fn parse_youtube_account_menu(data: &Value) -> Option<ResolvedProfile> {
    let header = find_json_object_by_key(data, "activeAccountHeaderRenderer")?;
    let label = non_empty(&header["accountName"]["simpleText"]).or_else(|| {
        header["accountName"]["runs"]
            .as_array()?
            .first()
            .and_then(|r| non_empty(&r["text"]))
    });
    let handle = non_empty(&header["channelHandle"]["simpleText"])
        .or_else(|| {
            header["channelHandle"]["runs"]
                .as_array()?
                .first()
                .and_then(|r| non_empty(&r["text"]))
        })
        .map(|h| h.trim_start_matches('@').to_owned())
        .filter(|s| !s.is_empty());
    let avatar_url = https_url(
        header["accountPhoto"]["thumbnails"]
            .as_array()
            .and_then(|arr| arr.last())
            .and_then(|t| non_empty(&t["url"])),
    );
    if label.is_none() && handle.is_none() && avatar_url.is_none() {
        return None;
    }
    Some(ResolvedProfile {
        label,
        handle,
        avatar_url,
        avatar_referer: Some("https://www.youtube.com/"),
        folders: Vec::new(),
    })
}

pub(crate) fn parse_pixiv_oauth_user(data: &Value) -> Option<ResolvedProfile> {
    let user = &data["response"]["user"];
    if !user.is_object() {
        return None;
    }
    let label = non_empty(&user["name"]);
    let handle = non_empty(&user["id"])
        .or_else(|| user["id"].as_u64().map(|n| n.to_string()))
        .or_else(|| non_empty(&user["account"]));
    let avatar_url = https_url(
        non_empty(&user["profile_image_urls"]["px_170x170"])
            .or_else(|| non_empty(&user["profile_image_urls"]["px_50x50"])),
    );
    Some(ResolvedProfile {
        label,
        handle,
        avatar_url,
        avatar_referer: Some("https://app-api.pixiv.net/"),
        folders: Vec::new(),
    })
}

pub(crate) fn parse_pixiv_web_user(data: &Value) -> Option<ResolvedProfile> {
    let body = &data["body"];
    if !body.is_object() {
        return None;
    }
    let label = non_empty(&body["name"]);
    let handle =
        non_empty(&body["userId"]).or_else(|| body["userId"].as_u64().map(|n| n.to_string()));
    let avatar_url = https_url(non_empty(&body["imageBig"]).or_else(|| non_empty(&body["image"])));
    if label.is_none() && handle.is_none() {
        return None;
    }
    Some(ResolvedProfile {
        label,
        handle,
        avatar_url,
        avatar_referer: Some("https://www.pixiv.net/"),
        folders: Vec::new(),
    })
}

pub(crate) fn parse_instagram_profile(data: &Value) -> Option<ResolvedProfile> {
    let user = if data["user"].is_object() {
        &data["user"]
    } else if data["form_data"].is_object() {
        &data["form_data"]
    } else {
        data
    };
    let handle = non_empty(&user["username"])?;
    let label = non_empty(&user["full_name"])
        .or_else(|| non_empty(&user["first_name"]))
        .or_else(|| Some(handle.clone()));
    let avatar_url = https_url(
        non_empty(&user["hd_profile_pic_url_info"]["url"])
            .or_else(|| non_empty(&user["profile_pic_url_hd"]))
            .or_else(|| non_empty(&user["profile_pic_url"])),
    );
    Some(ResolvedProfile {
        label,
        handle: Some(handle),
        avatar_url,
        avatar_referer: Some("https://www.instagram.com/"),
        folders: Vec::new(),
    })
}

pub(crate) fn parse_pinterest_profile(data: &Value) -> Option<ResolvedProfile> {
    let user = &data["resource_response"]["data"];
    if !user.is_object() {
        return None;
    }
    let handle = non_empty(&user["username"])?;
    let label = non_empty(&user["full_name"])
        .or_else(|| non_empty(&user["first_name"]))
        .or_else(|| Some(handle.clone()));
    let avatar_url = https_url(
        non_empty(&user["image_large_url"])
            .or_else(|| non_empty(&user["image_medium_url"]))
            .or_else(|| non_empty(&user["profile_image"])),
    );
    Some(ResolvedProfile {
        label,
        handle: Some(handle),
        avatar_url,
        avatar_referer: Some("https://www.pinterest.com/"),
        folders: Vec::new(),
    })
}

pub(crate) fn parse_tiktok_profile(data: &Value) -> Option<ResolvedProfile> {
    let info = &data["data"];
    if !info.is_object() {
        return None;
    }
    let handle = non_empty(&info["username"]);
    let label = non_empty(&info["screen_name"]).or_else(|| handle.clone());
    let avatar_url = https_url(non_empty(&info["avatar_url"]));
    if label.is_none() && handle.is_none() {
        return None;
    }
    Some(ResolvedProfile {
        label,
        handle,
        avatar_url,
        avatar_referer: Some("https://www.tiktok.com/"),
        folders: Vec::new(),
    })
}

fn extract_json_string_field(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":\"");
    let start = text.find(&needle)? + needle.len();
    let rest = &text[start..];
    let mut end = 0;
    let mut escaped = false;
    for (idx, ch) in rest.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '"' {
            end = idx;
            break;
        }
    }
    if end == 0 {
        return None;
    }
    serde_json::from_str::<String>(&format!("\"{}\"", &rest[..end])).ok()
}

pub(crate) fn parse_vimeo_html(html: &str) -> Option<ResolvedProfile> {
    let idx = html.find("\"display_name\"")?;
    let window = &html[idx.saturating_sub(200)..(idx + 1200).min(html.len())];
    let label = extract_json_string_field(window, "display_name")?;
    let handle = extract_json_string_field(window, "uri")
        .or_else(|| extract_json_string_field(window, "url"))
        .and_then(|u| {
            u.trim_end_matches('/')
                .rsplit('/')
                .next()
                .map(str::to_owned)
        })
        .filter(|s| !s.is_empty());
    let avatar_url = https_url(
        extract_json_string_field(window, "portrait")
            .or_else(|| extract_json_string_field(window, "avatar"))
            .or_else(|| extract_json_string_field(window, "link")),
    )
    .filter(|u| u.contains("vimeocdn") || u.contains("portrait"));
    Some(ResolvedProfile {
        label: Some(label),
        handle,
        avatar_url,
        avatar_referer: Some("https://vimeo.com/"),
        folders: Vec::new(),
    })
}

async fn fetch_bilibili(cookie_header: &str, client: &Downloader) -> Result<ResolvedProfile> {
    let nav_raw = client
        .get_text(
            "https://api.bilibili.com/x/web-interface/nav",
            Some(cookie_header),
            Some("https://www.bilibili.com/"),
        )
        .await?;
    let nav: Value = serde_json::from_str(&nav_raw)?;
    ensure!(
        nav["code"].as_i64() == Some(0) && nav["data"]["isLogin"].as_bool() == Some(true),
        "Bilibili cookies appear expired or not logged in"
    );
    let label = non_empty(&nav["data"]["uname"]);
    let handle = nav["data"]["mid"].as_u64().map(|n| n.to_string());
    let avatar_url = https_url(non_empty(&nav["data"]["face"]));

    let mut folders = Vec::new();
    if let Some(uid) = handle.as_deref()
        && let Ok(fav_raw) = client
            .get_text(
                &format!("https://api.bilibili.com/x/v3/fav/folder/created/list-all?up_mid={uid}"),
                Some(cookie_header),
                Some("https://space.bilibili.com/"),
            )
            .await
        && let Ok(fav_json) = serde_json::from_str::<Value>(&fav_raw)
        && let Some(list) = fav_json["data"]["list"].as_array()
    {
        for item in list {
            let Some(fid) = item["id"].as_u64() else {
                continue;
            };
            let title = item["title"].as_str().unwrap_or("Favorites").to_owned();
            let count = item["media_count"].as_u64().unwrap_or(0);
            folders.push(RemoteFolder {
                id: fid.to_string(),
                title,
                count,
                url: format!("https://www.bilibili.com/medialist/detail/ml{fid}"),
            });
        }
    }

    Ok(ResolvedProfile {
        label,
        handle,
        avatar_url,
        avatar_referer: Some("https://www.bilibili.com/"),
        folders,
    })
}

async fn fetch_x(
    cookie_header: &str,
    cookies: &BTreeMap<String, String>,
    client: &Downloader,
) -> Result<ResolvedProfile> {
    let ct0 = cookies
        .get("ct0")
        .map(String::as_str)
        .filter(|s| !s.is_empty())
        .context("X cookies are missing 'ct0' token")?;
    let headers = [
        ("Authorization", X_WEB_BEARER),
        ("x-twitter-auth-type", "OAuth2Session"),
        ("x-csrf-token", ct0),
        ("x-twitter-active-user", "yes"),
        ("Referer", "https://x.com/"),
        ("Cookie", cookie_header),
        ("User-Agent", DESKTOP_UA),
    ];
    let mut last_err = None;
    for endpoint in [
        "https://api.x.com/1.1/account/verify_credentials.json?skip_status=true",
        "https://x.com/i/api/1.1/account/verify_credentials.json?skip_status=true",
        "https://api.twitter.com/1.1/account/verify_credentials.json?skip_status=true",
    ] {
        match client.request_bytes("GET", endpoint, &headers, None).await {
            Ok(bytes) => {
                let data: Value = serde_json::from_slice(&bytes)?;
                if let Some(profile) = parse_x_profile(&data) {
                    return Ok(profile);
                }
            }
            Err(e) => last_err = Some(e),
        }
    }
    // Fallback: extract embedded user metadata from x.com/home initial state
    if let Ok(bytes) = client
        .request_bytes(
            "GET",
            "https://x.com/home",
            &[("Cookie", cookie_header), ("User-Agent", DESKTOP_UA)],
            None,
        )
        .await
    {
        let html = String::from_utf8_lossy(&bytes);
        if let Some(idx) = html.find("\"screen_name\":\"") {
            let window = &html[idx.saturating_sub(400)..(idx + 1200).min(html.len())];
            if let Some(handle) = extract_json_string_field(window, "screen_name") {
                let label =
                    extract_json_string_field(window, "name").or_else(|| Some(handle.clone()));
                let avatar_url =
                    https_url(extract_json_string_field(window, "profile_image_url_https"))
                        .map(|u| u.replace("_normal.", "_200x200."));
                return Ok(ResolvedProfile {
                    label,
                    handle: Some(handle),
                    avatar_url,
                    avatar_referer: Some("https://x.com/"),
                    folders: Vec::new(),
                });
            }
        }
    }
    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("X cookies appear expired or not logged in")))
}

async fn fetch_youtube(
    cookie_header: &str,
    cookies: &BTreeMap<String, String>,
    client: &Downloader,
) -> Result<ResolvedProfile> {
    if let Some(sapisid) = cookies
        .get("SAPISID")
        .or_else(|| cookies.get("__Secure-3PAPISID"))
        .or_else(|| cookies.get("__Secure-1PAPISID"))
    {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let hash = sha1_hex(format!("{ts} {sapisid} https://www.youtube.com").as_bytes());
        let auth = format!("SAPISIDHASH {ts}_{hash}");
        let body = json!({
            "context": {
                "client": {
                    "clientName": "WEB",
                    "clientVersion": "2.20250101.00.00",
                    "hl": "en"
                }
            }
        })
        .to_string();
        let headers = [
            ("Authorization", auth.as_str()),
            ("Content-Type", "application/json"),
            ("Origin", "https://www.youtube.com"),
            ("X-Origin", "https://www.youtube.com"),
            ("Referer", "https://www.youtube.com/"),
            ("Cookie", cookie_header),
            ("User-Agent", DESKTOP_UA),
        ];
        if let Ok(bytes) = client
            .request_bytes(
                "POST",
                "https://www.youtube.com/youtubei/v1/account/account_menu?prettyPrint=false",
                &headers,
                Some(body.as_bytes()),
            )
            .await
            && let Ok(data) = serde_json::from_slice::<Value>(&bytes)
            && let Some(profile) = parse_youtube_account_menu(&data)
        {
            return Ok(profile);
        }
    }
    bail!("YouTube cookies appear expired or missing SAPISID")
}

async fn fetch_pixiv(
    store: &AccountStore,
    cookies: Option<&(String, BTreeMap<String, String>)>,
    client: &Downloader,
) -> Result<ResolvedProfile> {
    if let Some(cfg_path) = store.gallery_config_for("pixiv")
        && let Some(refresh_token) = read_pixiv_refresh_token(cfg_path)
    {
        let time = utc_iso8601_now();
        let hash = md5_hex(format!("{time}{PIXIV_HASH_SECRET}").as_bytes());
        let body = form_encode(&[
            ("client_id", PIXIV_CLIENT_ID),
            ("client_secret", PIXIV_CLIENT_SECRET),
            ("grant_type", "refresh_token"),
            ("refresh_token", &refresh_token),
            ("get_secure_url", "1"),
        ]);
        let headers = [
            ("Content-Type", "application/x-www-form-urlencoded"),
            ("App-OS", "ios"),
            ("App-OS-Version", "16.7.2"),
            ("App-Version", "7.19.1"),
            ("User-Agent", "PixivIOSApp/7.19.1 (iOS 16.7.2; iPhone12,8)"),
            ("Referer", "https://app-api.pixiv.net/"),
            ("X-Client-Time", time.as_str()),
            ("X-Client-Hash", hash.as_str()),
        ];
        let bytes = client
            .request_bytes(
                "POST",
                "https://oauth.secure.pixiv.net/auth/token",
                &headers,
                Some(body.as_bytes()),
            )
            .await
            .context("Pixiv OAuth refresh token verification failed")?;
        let data: Value = serde_json::from_slice(&bytes)?;
        return parse_pixiv_oauth_user(&data).context("invalid Pixiv OAuth user response");
    }

    if let Some((header, map)) = cookies
        && let Some(sess) = map.get("PHPSESSID")
        && let Some((uid, _)) = sess.split_once('_')
        && uid.bytes().all(|b| b.is_ascii_digit())
        && !uid.is_empty()
    {
        let raw = client
            .get_text(
                &format!("https://www.pixiv.net/ajax/user/{uid}"),
                Some(header),
                Some("https://www.pixiv.net/"),
            )
            .await?;
        let data: Value = serde_json::from_str(&raw)?;
        if data["error"].as_bool() == Some(false)
            && let Some(profile) = parse_pixiv_web_user(&data)
        {
            return Ok(profile);
        }
    }
    bail!("Pixiv credentials could not be verified (check refresh token or PHPSESSID)")
}

async fn fetch_instagram(
    cookie_header: &str,
    cookies: &BTreeMap<String, String>,
    client: &Downloader,
) -> Result<ResolvedProfile> {
    let csrf = cookies.get("csrftoken").map(String::as_str).unwrap_or("");
    let headers = [
        ("X-IG-App-ID", IG_WEB_APP_ID),
        ("X-CSRFToken", csrf),
        ("X-Requested-With", "XMLHttpRequest"),
        ("Referer", "https://www.instagram.com/"),
        ("Cookie", cookie_header),
        ("User-Agent", DESKTOP_UA),
    ];
    if let Some(uid) = cookies
        .get("ds_user_id")
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        && let Ok(bytes) = client
            .request_bytes(
                "GET",
                &format!("https://www.instagram.com/api/v1/users/{uid}/info/"),
                &headers,
                None,
            )
            .await
        && let Ok(data) = serde_json::from_slice::<Value>(&bytes)
        && let Some(profile) = parse_instagram_profile(&data)
    {
        return Ok(profile);
    }
    let bytes = client
        .request_bytes(
            "GET",
            "https://www.instagram.com/api/v1/accounts/edit/web_form_data/",
            &headers,
            None,
        )
        .await
        .context("Instagram cookies appear expired or not logged in")?;
    let data: Value = serde_json::from_slice(&bytes)?;
    parse_instagram_profile(&data).context("Instagram profile unavailable")
}

async fn fetch_pinterest(
    cookie_header: &str,
    cookies: &BTreeMap<String, String>,
    client: &Downloader,
) -> Result<ResolvedProfile> {
    let csrf = cookies.get("csrftoken").map(String::as_str).unwrap_or("");
    let headers = [
        ("Accept", "application/json, text/javascript, */*; q=0.01"),
        ("X-Requested-With", "XMLHttpRequest"),
        ("X-CSRFToken", csrf),
        ("Referer", "https://www.pinterest.com/"),
        ("Cookie", cookie_header),
        ("User-Agent", DESKTOP_UA),
    ];
    let bytes = client
        .request_bytes(
            "GET",
            "https://www.pinterest.com/resource/UserSettingsResource/get/?source_url=%2Fsettings%2F&data=%7B%22options%22%3A%7B%7D%7D",
            &headers,
            None,
        )
        .await
        .context("Pinterest cookies appear expired or not logged in")?;
    let data: Value = serde_json::from_slice(&bytes)?;
    parse_pinterest_profile(&data).context("Pinterest profile unavailable")
}

async fn fetch_tiktok(cookie_header: &str, client: &Downloader) -> Result<ResolvedProfile> {
    let headers = [
        ("Referer", "https://www.tiktok.com/"),
        ("Cookie", cookie_header),
        ("User-Agent", DESKTOP_UA),
    ];
    let bytes = client
        .request_bytes(
            "GET",
            "https://www.tiktok.com/passport/web/account/info/",
            &headers,
            None,
        )
        .await
        .context("TikTok cookies appear expired or not logged in")?;
    let data: Value = serde_json::from_slice(&bytes)?;
    ensure!(
        data["message"].as_str() == Some("success"),
        "TikTok cookies appear expired or not logged in"
    );
    parse_tiktok_profile(&data).context("TikTok profile unavailable")
}

async fn fetch_vimeo(cookie_header: &str, client: &Downloader) -> Result<ResolvedProfile> {
    let headers = [
        ("Referer", "https://vimeo.com/"),
        ("Cookie", cookie_header),
        ("User-Agent", DESKTOP_UA),
    ];
    let bytes = client
        .request_bytes("GET", "https://vimeo.com/home", &headers, None)
        .await
        .context("Vimeo cookies appear expired or not logged in")?;
    let html = String::from_utf8_lossy(&bytes);
    parse_vimeo_html(&html).context("Vimeo profile unavailable")
}

pub(crate) async fn fetch_profile(
    platform: &str,
    store: &AccountStore,
    client: &Downloader,
) -> Result<Option<ResolvedProfile>> {
    let cookies = resolve_cookies(platform, store).await?;

    if platform == "pixiv" {
        if store.gallery_config_for("pixiv").is_none() && cookies.is_none() {
            return Ok(None);
        }
        return fetch_pixiv(store, cookies.as_ref(), client).await.map(Some);
    }

    let Some((header, map)) = cookies else {
        return Ok(None);
    };

    let stored_handle = store
        .accounts
        .get(platform)
        .and_then(|a| a.handle.as_deref());
    let profile = match platform {
        "bilibili" => fetch_bilibili(&header, client).await?,
        "x" => fetch_x(&header, &map, client).await?,
        "youtube" => fetch_youtube(&header, &map, client).await?,
        "instagram" => fetch_instagram(&header, &map, client).await?,
        "pinterest" => fetch_pinterest(&header, &map, client).await?,
        "tiktok" => fetch_tiktok(&header, client).await?,
        "vimeo" => fetch_vimeo(&header, client).await?,
        other => {
            return crate::profile_extra::fetch_extra_profile(
                other,
                &header,
                &map,
                stored_handle,
                client,
            )
            .await;
        }
    };
    Ok(Some(profile))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha1_and_md5_match_standard_vectors() {
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            md5_hex(b"message digest"),
            "f96b697d7cb7938d525a2f31aaf161d0"
        );
    }

    #[test]
    fn parses_x_youtube_pixiv_instagram_pinterest_tiktok_profiles() {
        let x = parse_x_profile(&json!({
            "name": "Alice",
            "screen_name": "alice_dev",
            "profile_image_url_https": "https://pbs.twimg.com/profile_images/1/pic_normal.jpg"
        }))
        .unwrap();
        assert_eq!(x.label.as_deref(), Some("Alice"));
        assert_eq!(x.handle.as_deref(), Some("alice_dev"));
        assert_eq!(
            x.avatar_url.as_deref(),
            Some("https://pbs.twimg.com/profile_images/1/pic_200x200.jpg")
        );

        let yt = parse_youtube_account_menu(&json!({
            "actions": [{
                "openPopupAction": {
                    "popup": {
                        "multiPageMenuRenderer": {
                            "header": {
                                "activeAccountHeaderRenderer": {
                                    "accountName": {"simpleText": "Bob"},
                                    "channelHandle": {"simpleText": "@bobtube"},
                                    "accountPhoto": {"thumbnails": [{"url": "https://yt3.ggpht.com/s88.jpg"}]}
                                }
                            }
                        }
                    }
                }
            }]
        }))
        .unwrap();
        assert_eq!(yt.label.as_deref(), Some("Bob"));
        assert_eq!(yt.handle.as_deref(), Some("bobtube"));
        assert_eq!(
            yt.avatar_url.as_deref(),
            Some("https://yt3.ggpht.com/s88.jpg")
        );

        let pix = parse_pixiv_oauth_user(&json!({
            "response": {
                "user": {
                    "id": "998877",
                    "name": "Artist",
                    "profile_image_urls": {"px_170x170": "https://i.pximg.net/user-profile/img.jpg"}
                }
            }
        }))
        .unwrap();
        assert_eq!(pix.label.as_deref(), Some("Artist"));
        assert_eq!(pix.handle.as_deref(), Some("998877"));

        let ig = parse_instagram_profile(&json!({
            "user": {"username": "ig_user", "full_name": "IG Name", "profile_pic_url": "https://ig.cdn/a.jpg"}
        }))
        .unwrap();
        assert_eq!(ig.handle.as_deref(), Some("ig_user"));
        assert_eq!(ig.label.as_deref(), Some("IG Name"));

        let pin = parse_pinterest_profile(&json!({
            "resource_response": {"data": {"username": "pinner", "full_name": "Pin Name", "image_medium_url": "https://i.pinimg.com/a.jpg"}}
        }))
        .unwrap();
        assert_eq!(pin.handle.as_deref(), Some("pinner"));

        let tt = parse_tiktok_profile(&json!({
            "data": {"username": "tt_user", "screen_name": "TT Display", "avatar_url": "https://p16.tiktokcdn.com/a.jpg"}
        }))
        .unwrap();
        assert_eq!(tt.label.as_deref(), Some("TT Display"));
        assert_eq!(tt.handle.as_deref(), Some("tt_user"));
    }
}
