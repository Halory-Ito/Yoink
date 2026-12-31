use serde::Serialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Default, Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct PlatformAuth {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser_profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cookies_file: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gallery_config: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct DownloadRequest {
    pub url: String,
    pub directory: PathBuf,
    pub sha256: Option<String>,
    pub retries: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_cookies: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gallery_config: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform_auth: Option<PlatformAuth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_limit: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_template: Option<String>,
    #[serde(default)]
    pub audio_only: bool,
    #[serde(default)]
    pub subtitles: bool,
    #[serde(default)]
    pub thumbnail: bool,
}

#[derive(Debug, Serialize)]
pub struct Resource {
    pub filename: String,
    pub size: Option<u64>,
    pub content_type: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct DownloadPlan {
    pub resource: Resource,
    pub destination: PathBuf,
    pub format: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Artifact {
    pub path: PathBuf,
    pub bytes: u64,
    pub sha256: String,
}

pub enum YoinkEvent {
    Running,
    Started(Option<u64>),
    Progress(u64),
    Retrying(u8),
}
