use crate::tools;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::process::Stdio;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, BufReader},
    process::{Child, Command},
};
use yoink_core::{DownloadRequest, YoinkEvent};

const PROGRESS_PREFIX: &str = "YOINK_PROGRESS ";

fn yt_dlp_template(raw: &str) -> String {
    raw.replace("{platform}", "%(extractor)s")
        .replace("{author}", "%(uploader|unknown)s")
        .replace("{title}", "%(title)s")
        .replace("{id}", "%(id)s")
        .replace("{date}", "%(upload_date|unknown)s")
        .replace("{ext}", "%(ext)s")
}

fn browser_cookie_spec(auth: &yoink_core::PlatformAuth) -> Option<String> {
    let browser = auth.browser.as_deref()?.trim();
    if browser.is_empty() {
        return None;
    }
    match auth
        .browser_profile
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(profile) => Some(format!("{browser}:{profile}")),
        None => Some(browser.to_owned()),
    }
}

pub(crate) fn apply_yt_dlp_auth(cmd: &mut Command, req: &DownloadRequest) {
    if let Some(auth) = &req.platform_auth {
        if let Some(path) = auth.cookies_file.as_deref() {
            cmd.arg("--cookies").arg(path);
            return;
        }
        if let Some(spec) = browser_cookie_spec(auth) {
            cmd.arg("--cookies-from-browser").arg(spec);
            return;
        }
    }
    if let Some(path) = req.video_cookies.as_deref() {
        cmd.arg("--cookies").arg(path);
    } else if let Some(path) = std::env::var_os("YOINK_VIDEO_COOKIES") {
        cmd.arg("--cookies").arg(path);
    }
}

pub(crate) fn apply_gallery_dl_auth(cmd: &mut Command, req: &DownloadRequest) {
    let mut has_config = false;
    if let Some(auth) = &req.platform_auth {
        if let Some(path) = auth.gallery_config.as_deref() {
            cmd.arg("--config").arg(path);
            has_config = true;
        }
        if let Some(path) = auth.cookies_file.as_deref() {
            cmd.arg("--cookies").arg(path);
        } else if let Some(spec) = browser_cookie_spec(auth) {
            cmd.arg("--cookies-from-browser").arg(spec);
        }
    }
    if !has_config {
        if let Some(path) = req.gallery_config.as_deref() {
            cmd.arg("--config").arg(path);
        } else if let Some(path) = std::env::var_os("YOINK_GALLERY_CONFIG") {
            cmd.arg("--config").arg(path);
        }
    }
}

fn video(cmd: &mut Command, req: &DownloadRequest, info: bool, quality: &str) -> Result<()> {
    cmd.args([
        "--ignore-config",
        "--no-plugin-dirs",
        "--no-playlist",
        "--no-overwrites",
        "--encoding",
        "utf-8",
        "--retries",
        &req.retries.to_string(),
    ]);
    if let Some(ffmpeg) = tools::find("ffmpeg") {
        cmd.arg("--ffmpeg-location").arg(ffmpeg);
    }
    if let Some(proxy) = req
        .proxy
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        cmd.arg("--proxy").arg(proxy);
    }
    apply_yt_dlp_auth(cmd, req);
    if let Some(limit) = req.rate_limit.filter(|&v| v > 0) {
        cmd.arg("--limit-rate").arg(limit.to_string());
    }
    if tools::find("node").is_some() {
        cmd.args(["--js-runtimes", "node"]);
    }
    if req.audio_only {
        cmd.args(["-x", "--audio-format", "mp3", "--audio-quality", "0"]);
    } else if !matches!(quality, "original" | "best") {
        let height = quality
            .strip_suffix('p')
            .and_then(|v| v.parse::<u16>().ok())
            .filter(|v| *v > 0)
            .context("expected best, original or a height such as 1080p")?;
        cmd.arg("-f")
            .arg(format!("bv[height<={height}]+ba/b[height<={height}]"));
    }
    if info {
        cmd.args(["--no-progress", "--simulate", "--dump-single-json"]);
    } else {
        cmd.args([
            "--no-simulate",
            "--newline",
            "--progress",
            "--progress-template",
            "download:YOINK_PROGRESS %(progress.downloaded_bytes)s %(progress.total_bytes)s %(progress.total_bytes_estimate)s",
            "--print",
            "after_move:%(filepath)j",
            "-P",
        ])
        .arg(std::path::absolute(&req.directory)?);
        if let Some(template) = req
            .output_template
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            cmd.arg("-o").arg(yt_dlp_template(template));
        }
        if req.subtitles {
            cmd.args([
                "--write-subs",
                "--write-auto-subs",
                "--sub-langs",
                "zh.*,en.*",
                "--convert-subs",
                "srt",
            ]);
        }
        if req.thumbnail {
            cmd.arg("--write-thumbnail");
        }
    }
    Ok(())
}

fn gallery(cmd: &mut Command, req: &DownloadRequest, info: bool, quality: &str) -> Result<()> {
    ensure!(
        matches!(quality, "original" | "best"),
        "gallery-dl only supports original quality"
    );
    cmd.args([
        "--config-ignore",
        "--no-colors",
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
    apply_gallery_dl_auth(cmd, req);
    if let Some(limit) = req.rate_limit.filter(|&v| v > 0) {
        cmd.arg("--limit-rate").arg(limit.to_string());
    }
    if info {
        cmd.args(["--print", "{filename}.{extension}"]);
    } else {
        cmd.args(["--Print", "after:{_path}", "--Print", "skip:{_path}", "-d"])
            .arg(std::path::absolute(&req.directory)?);
    }
    Ok(())
}

fn summary(data: Value) -> Value {
    let formats: Vec<_> = data["formats"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| {
            let bytes = if f["filesize"].is_number() {
                f["filesize"].clone()
            } else {
                f["filesize_approx"].clone()
            };
            json!({
                "id": f["format_id"],
                "ext": f["ext"],
                "width": f["width"],
                "height": f["height"],
                "fps": f["fps"],
                "tbr": f["tbr"],
                "bytes": bytes,
                "video": f["vcodec"],
                "audio": f["acodec"],
                "note": f["format_note"],
            })
        })
        .collect();
    let description = data["description"].as_str().map(|s| {
        let trimmed = s.trim();
        let mut out: String = trimmed.chars().take(240).collect();
        if trimmed.chars().count() > 240 {
            out.push('…');
        }
        out
    });
    json!({
        "title": data["title"],
        "author": data["uploader"],
        "channel": data["channel"],
        "extractor": data["extractor_key"],
        "duration": data["duration"],
        "upload_date": data["upload_date"],
        "view_count": data["view_count"],
        "webpage_url": data["webpage_url"],
        "description": description,
        "formats": formats,
        "selected": data["format_id"],
    })
}

fn parse_progress_line(line: &str) -> Option<(u64, Option<u64>)> {
    let rest = line.strip_prefix(PROGRESS_PREFIX)?;
    let mut parts = rest.split_whitespace();
    let downloaded = parts.next()?.parse::<u64>().ok()?;
    let total = parts
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .or_else(|| parts.next().and_then(|s| s.parse::<u64>().ok()));
    Some((downloaded, total))
}

async fn stream_lines(
    mut child: Child,
    id: &str,
    mut emit: impl FnMut(YoinkEvent),
) -> Result<Vec<String>> {
    const MAX: u64 = 16 * 1024 * 1024;
    let stdout = child.stdout.take().context("missing plugin stdout")?;
    let stderr = child.stderr.take();
    let read_out = async move {
        let mut reader = BufReader::new(stdout.take(MAX + 1));
        let mut total_read: u64 = 0;
        let mut last_total: Option<Option<u64>> = None;
        let mut items = Vec::new();
        let mut line = String::new();

        loop {
            line.clear();
            let n = reader.read_line(&mut line).await?;
            if n == 0 {
                break;
            }
            total_read += n as u64;
            ensure!(total_read <= MAX, "{id} output exceeded 16 MiB");
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if id == "yt-dlp" {
                if let Some((downloaded, total)) = parse_progress_line(trimmed) {
                    if last_total != Some(total) {
                        emit(YoinkEvent::Started(total));
                        last_total = Some(total);
                    }
                    emit(YoinkEvent::Progress(downloaded));
                    continue;
                }
                if trimmed.starts_with('"') {
                    items.push(serde_json::from_str::<String>(trimmed)?);
                }
            } else {
                items.push(trimmed.to_owned());
                if last_total.is_none() {
                    emit(YoinkEvent::Started(None));
                    last_total = Some(None);
                }
                emit(YoinkEvent::Progress(items.len() as u64));
            }
        }
        Ok::<Vec<String>, anyhow::Error>(items)
    };

    let (items_res, err_text) = tokio::join!(read_out, super::drain_stderr(stderr));
    let items = items_res?;
    let status = child.wait().await?;
    if !status.success() {
        if let Some(detail) = super::summarize_stderr(&err_text) {
            anyhow::bail!("{id}: {detail}");
        }
        anyhow::bail!("{id} exited with {status}");
    }
    Ok(items)
}

pub async fn run(
    id: &str,
    req: &DownloadRequest,
    info: bool,
    quality: &str,
    emit: impl FnMut(YoinkEvent),
) -> Result<Value> {
    ensure!(
        matches!(id, "yt-dlp" | "gallery-dl"),
        "unknown media adapter"
    );
    let path =
        tools::find(id).with_context(|| format!("{id} missing, run yoink deps install {id}"))?;
    let mut cmd = Command::new(path);
    cmd.kill_on_drop(true)
        .env_remove("YOINK_TOKEN")
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8");
    if id == "yt-dlp" {
        video(&mut cmd, req, info, quality)?;
    } else {
        gallery(&mut cmd, req, info, quality)?;
    }
    let child = cmd.arg("--").arg(&req.url).stdout(Stdio::piped()).spawn()?;
    if info {
        let out = super::read_reply(child, id).await?;
        if id == "yt-dlp" {
            return Ok(summary(serde_json::from_slice(&out)?));
        }
        let items: Vec<String> = std::str::from_utf8(&out)?
            .lines()
            .filter(|l| !l.is_empty())
            .map(str::to_owned)
            .collect();
        ensure!(!items.is_empty(), "{id} returned no files");
        return Ok(json!({"items": items, "format": "original"}));
    }

    let items = stream_lines(child, id, emit).await?;
    ensure!(!items.is_empty(), "{id} returned no files");
    Ok(json!({"files": items}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_yt_dlp_progress_lines() {
        assert_eq!(
            parse_progress_line("YOINK_PROGRESS 1024 4096 NA"),
            Some((1024, Some(4096)))
        );
        assert_eq!(
            parse_progress_line("YOINK_PROGRESS 512 NA 2048"),
            Some((512, Some(2048)))
        );
        assert_eq!(
            parse_progress_line("YOINK_PROGRESS 256 NA NA"),
            Some((256, None))
        );
        assert_eq!(parse_progress_line("\"C:\\\\video.mp4\""), None);
    }

    #[test]
    fn translates_output_template_placeholders() {
        assert_eq!(
            yt_dlp_template("{platform}/{author}/{date}_{title}.{ext}"),
            "%(extractor)s/%(uploader|unknown)s/%(upload_date|unknown)s_%(title)s.%(ext)s"
        );
    }
}
