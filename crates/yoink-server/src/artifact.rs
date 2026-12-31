use crate::{Api, error, internal};
use anyhow::{Context, Result, ensure};
use axum::{
    Json,
    extract::Path,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path as StdPath, PathBuf},
    process::{Command, Stdio},
};
use yoink_engine::{accounts::detect_image_format, queue::Queue};
use yoink_plugin::tools;

const IMAGE_EXTS: &[&str] = &["jpg", "jpeg", "png", "webp", "gif"];
const AUDIO_EXTS: &[&str] = &["mp3", "m4a", "flac", "ogg", "opus", "wav", "aac"];
const VIDEO_EXTS: &[&str] = &["mp4", "mkv", "webm", "mov", "m4v", "ts", "flv", "avi"];

fn launch_os_path(path: &StdPath, reveal: bool) -> Result<()> {
    ensure!(path.exists(), "downloaded file no longer exists on disk");
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("explorer.exe");
        if reveal {
            cmd.arg("/select,").arg(path);
        } else {
            cmd.arg(path);
        }
        cmd.spawn().context("failed to open Explorer")?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        let mut cmd = Command::new("open");
        if reveal {
            cmd.arg("-R");
        }
        cmd.arg(path).spawn().context("failed to launch open")?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let target = if reveal {
            path.parent().unwrap_or(path)
        } else {
            path
        };
        Command::new("xdg-open")
            .arg(target)
            .spawn()
            .context("failed to launch xdg-open")?;
        Ok(())
    }
}

fn thumbnails_dir() -> Result<PathBuf> {
    let root = env::var_os("YOINK_HOME")
        .map(PathBuf::from)
        .or_else(|| env::home_dir().map(|p| p.join(".yoink")))
        .context("set YOINK_HOME")?;
    ensure!(root.is_absolute(), "YOINK_HOME must be absolute");
    Ok(root.join("thumbnails"))
}

pub(crate) fn cleanup_thumbnail(id: i64) {
    if let Ok(dir) = thumbnails_dir() {
        for ext in ["jpg", "png", "webp", "gif"] {
            let _ = fs::remove_file(dir.join(format!("{id}.{ext}")));
        }
    }
}

pub(crate) fn clear_thumbnails() {
    if let Ok(dir) = thumbnails_dir()
        && let Ok(entries) = fs::read_dir(&dir)
    {
        for entry in entries.flatten() {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn ext_lower(path: &StdPath) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

fn run_ffmpeg_thumb(ffmpeg: &StdPath, args: &[&str], src: &StdPath, dst: &StdPath) -> bool {
    let mut cmd = Command::new(ffmpeg);
    cmd.args(["-y", "-v", "error"])
        .args(args)
        .arg("-i")
        .arg(src)
        .args([
            "-an",
            "-frames:v",
            "1",
            "-vf",
            "scale='min(192,iw)':-2",
            "-q:v",
            "4",
        ])
        .arg(dst)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.status().is_ok_and(|s| s.success())
        && fs::metadata(dst).is_ok_and(|m| m.len() > 0 && m.len() <= 2 * 1024 * 1024)
}

fn generate_thumbnail(id: i64, paths: &[PathBuf]) -> Option<(Vec<u8>, &'static str)> {
    let dir = thumbnails_dir().ok()?;
    for ext in ["jpg", "png", "webp", "gif"] {
        let cached = dir.join(format!("{id}.{ext}"));
        if let Ok(bytes) = fs::read(&cached)
            && let Some((_, mime)) = detect_image_format(&bytes)
        {
            return Some((bytes, mime));
        }
    }

    let existing: Vec<&PathBuf> = paths.iter().filter(|p| p.is_file()).collect();
    if existing.is_empty() {
        return None;
    }

    let ffmpeg = tools::find("ffmpeg");
    let _ = fs::create_dir_all(&dir);
    let tmp = dir.join(format!("{id}.{}.tmp.jpg", std::process::id()));
    let final_jpg = dir.join(format!("{id}.jpg"));

    // 1. Prefer direct image files (especially explicit cover images)
    let image_pick = existing
        .iter()
        .find(|p| {
            IMAGE_EXTS.contains(&ext_lower(p).as_str())
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.to_ascii_lowercase().contains("cover"))
        })
        .or_else(|| {
            existing
                .iter()
                .find(|p| IMAGE_EXTS.contains(&ext_lower(p).as_str()))
        });
    if let Some(img_path) = image_pick {
        if let Some(ff) = ffmpeg.as_deref()
            && fs::metadata(img_path).is_ok_and(|m| m.len() > 128 * 1024)
            && run_ffmpeg_thumb(ff, &[], img_path, &tmp)
            && let Ok(bytes) = fs::read(&tmp)
            && let Some((_, mime)) = detect_image_format(&bytes)
        {
            let _ = fs::rename(&tmp, &final_jpg);
            return Some((bytes, mime));
        }
        let _ = fs::remove_file(&tmp);
        if fs::metadata(img_path).is_ok_and(|m| m.len() <= 2 * 1024 * 1024)
            && let Ok(bytes) = fs::read(img_path)
            && let Some((ext, mime)) = detect_image_format(&bytes)
        {
            let _ = fs::write(dir.join(format!("{id}.{ext}")), &bytes);
            return Some((bytes, mime));
        }
    }

    let ff = ffmpeg.as_deref()?;

    // 2. Audio files with embedded album cover (ID3 attached pic / MP4 covr)
    if let Some(audio_path) = existing
        .iter()
        .find(|p| AUDIO_EXTS.contains(&ext_lower(p).as_str()))
    {
        if run_ffmpeg_thumb(ff, &[], audio_path, &tmp)
            && let Ok(bytes) = fs::read(&tmp)
            && let Some((_, mime)) = detect_image_format(&bytes)
        {
            let _ = fs::rename(&tmp, &final_jpg);
            return Some((bytes, mime));
        }
        let _ = fs::remove_file(&tmp);
    }

    // 3. Video files: grab representative frame at 1s (fallback to 0s for very short clips)
    if let Some(video_path) = existing
        .iter()
        .find(|p| VIDEO_EXTS.contains(&ext_lower(p).as_str()))
    {
        let ok = run_ffmpeg_thumb(ff, &["-ss", "00:00:01"], video_path, &tmp)
            || run_ffmpeg_thumb(ff, &["-ss", "0"], video_path, &tmp);
        if ok
            && let Ok(bytes) = fs::read(&tmp)
            && let Some((_, mime)) = detect_image_format(&bytes)
        {
            let _ = fs::rename(&tmp, &final_jpg);
            return Some((bytes, mime));
        }
        let _ = fs::remove_file(&tmp);
    }

    None
}

pub(crate) async fn task_thumbnail(
    Path(id): Path<i64>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    let q = Queue::open().map_err(internal)?;
    let paths = q.artifact_paths(id).map_err(internal)?;
    if paths.is_empty() {
        return Err(error(StatusCode::NOT_FOUND, "thumbnail not available"));
    }
    let thumb = tokio::task::spawn_blocking(move || generate_thumbnail(id, &paths))
        .await
        .map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "thumbnail failed"))?;
    let Some((bytes, mime)) = thumb else {
        return Err(error(StatusCode::NOT_FOUND, "thumbnail not available"));
    };
    Ok((
        [
            ("content-type", mime),
            ("cache-control", "private, max-age=3600"),
            ("x-content-type-options", "nosniff"),
        ],
        bytes,
    )
        .into_response())
}

pub(crate) async fn open_task_artifact(Path(id): Path<i64>, reveal: bool) -> Api {
    let q = Queue::open().map_err(internal)?;
    let Some(path) = q.artifact_path(id).map_err(internal)? else {
        return Err(error(
            StatusCode::NOT_FOUND,
            "completed artifact not found for task",
        ));
    };
    let path_str = path.display().to_string();
    tokio::task::spawn_blocking(move || launch_os_path(&path, reveal))
        .await
        .map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "open action failed"))?
        .map_err(|e| error(StatusCode::NOT_FOUND, &e.to_string()))?;
    Ok(Json(
        json!({"id": id, "path": path_str, "revealed": reveal}),
    ))
}
