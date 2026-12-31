use anyhow::{Context, Result, ensure};
use std::{
    env,
    path::{Path, PathBuf},
};
use tokio::process::Command;

pub const TOOLS: [&str; 3] = ["yt-dlp", "gallery-dl", "ffmpeg"];

fn home() -> Option<PathBuf> {
    env::var_os("YOINK_HOME")
        .map(PathBuf::from)
        .or_else(|| env::home_dir().map(|p| p.join(".yoink")))
}
fn bin(root: &Path) -> PathBuf {
    root.join(if cfg!(windows) { "Scripts" } else { "bin" })
}
fn exe(name: &str) -> String {
    format!("{name}{}", env::consts::EXE_SUFFIX)
}

pub(crate) fn find_managed(name: &str) -> Option<PathBuf> {
    let dir = home().map(|p| bin(&p.join("tools")))?;
    let path = dir.join(exe(name));
    path.is_file().then_some(path)
}

pub fn find(name: &str) -> Option<PathBuf> {
    let key = format!("YOINK_{}", name.replace('-', "_").to_ascii_uppercase());
    if let Some(path) = env::var_os(key) {
        return Some(PathBuf::from(path)).filter(|p| p.is_file());
    }
    let managed = home().map(|p| bin(&p.join("tools")));
    managed
        .into_iter()
        .chain(env::split_paths(&env::var_os("PATH").unwrap_or_default()))
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(exe(name)))
        .find(|p| p.is_file())
}

pub(crate) fn find_python() -> Option<PathBuf> {
    if let Some(path) = env::var_os("YOINK_PYTHON") {
        let p = PathBuf::from(path);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(managed) = find_managed("python") {
        return Some(managed);
    }
    if cfg!(windows) {
        find("python").or_else(|| find("python3"))
    } else {
        find("python3").or_else(|| find("python"))
    }
}

async fn execute(cmd: &mut Command) -> Result<()> {
    let status = cmd
        .kill_on_drop(true)
        .status()
        .await
        .context("cannot start dependency installer (requires uv)")?;
    ensure!(status.success(), "installer exited with {status}");
    Ok(())
}

pub async fn install(names: &[String], upgrade: bool) -> Result<()> {
    ensure!(
        names.iter().all(|n| TOOLS.contains(&n.as_str())),
        "expected yt-dlp, gallery-dl or ffmpeg"
    );
    let root = home().context("set YOINK_HOME")?.join("tools");
    ensure!(root.is_absolute(), "YOINK_HOME must be absolute");
    let python = bin(&root).join(exe("python"));
    if !python.is_file() {
        execute(Command::new("uv").arg("venv").arg(&root)).await?;
    }
    let mut cmd = Command::new("uv");
    cmd.args(["pip", "install", "--python"]).arg(&python);
    if upgrade {
        cmd.arg("--upgrade");
    }
    let selected = |name: &str| names.is_empty() || names.iter().any(|n| n == name);
    for (name, pkg) in [
        ("yt-dlp", "yt-dlp[default]"),
        ("gallery-dl", "gallery-dl"),
        ("ffmpeg", "imageio-ffmpeg"),
    ] {
        if selected(name) {
            cmd.arg(pkg);
        }
    }
    execute(&mut cmd).await?;
    if selected("ffmpeg") {
        let out = Command::new(&python)
            .args([
                "-I",
                "-c",
                "import imageio_ffmpeg; print(imageio_ffmpeg.get_ffmpeg_exe())",
            ])
            .env_remove("IMAGEIO_FFMPEG_EXE")
            .output()
            .await?;
        ensure!(
            out.status.success(),
            "FFmpeg binary unavailable for this platform"
        );
        let src = PathBuf::from(std::str::from_utf8(&out.stdout)?.trim());
        ensure!(
            src.is_absolute() && src.starts_with(&root),
            "no bundled FFmpeg available"
        );
        std::fs::copy(src, bin(&root).join(exe("ffmpeg")))?;
    }
    Ok(())
}
