use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

pub fn home() -> Result<PathBuf> {
    let path = std::env::var_os("YOINK_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|p| p.join(".yoink")))
        .context("set YOINK_HOME")?;
    ensure!(path.is_absolute(), "YOINK_HOME must be absolute");
    Ok(path)
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub directory: PathBuf,
    pub concurrency: usize,
    pub retries: u8,
    pub quality: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_cookies: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gallery_config: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_limit_kbps: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_template: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            directory: ".".into(),
            concurrency: 1,
            retries: 2,
            quality: "best".into(),
            proxy: None,
            video_cookies: None,
            gallery_config: None,
            rate_limit_kbps: None,
            output_template: None,
            port: None,
        }
    }
}

impl Config {
    pub fn load() -> Result<Self> {
        let path = home()?.join("config.toml");
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        let mut cfg: Self = toml::from_str(&fs::read_to_string(&path)?)
            .with_context(|| format!("invalid {}", path.display()))?;
        cfg.normalize();
        Ok(cfg)
    }

    pub fn normalize(&mut self) {
        self.proxy = self
            .proxy
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        self.video_cookies = self
            .video_cookies
            .as_ref()
            .filter(|p| !p.to_string_lossy().trim().is_empty())
            .cloned();
        self.gallery_config = self
            .gallery_config
            .as_ref()
            .filter(|p| !p.to_string_lossy().trim().is_empty())
            .cloned();
        self.rate_limit_kbps = self.rate_limit_kbps.filter(|&v| v > 0);
        self.output_template = self
            .output_template
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        self.port = self.port.filter(|&p| p > 0);
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.directory.as_os_str().is_empty(),
            "directory cannot be empty"
        );
        ensure!(
            (1..=32).contains(&self.concurrency),
            "concurrency must be 1-32"
        );
        ensure!(self.retries <= 20, "retries must be 0-20");
        let valid_quality = matches!(self.quality.as_str(), "best" | "original")
            || self
                .quality
                .strip_suffix('p')
                .and_then(|v| v.parse::<u16>().ok())
                .is_some_and(|v| v > 0);
        ensure!(
            valid_quality,
            "quality must be best, original, or a height such as 1080p"
        );
        if let Some(raw) = &self.proxy {
            let parsed = url::Url::parse(raw).context("invalid proxy URL")?;
            ensure!(
                matches!(parsed.scheme(), "http" | "https" | "socks5" | "socks5h")
                    && parsed.host_str().is_some(),
                "proxy must use http, https, socks5, or socks5h with a host"
            );
        }
        if let Some(path) = &self.video_cookies {
            ensure!(
                path.is_absolute(),
                "video_cookies must be an absolute file path"
            );
        }
        if let Some(path) = &self.gallery_config {
            ensure!(
                path.is_absolute(),
                "gallery_config must be an absolute file path"
            );
        }
        if let Some(limit) = self.rate_limit_kbps {
            ensure!(
                (1..=1_048_576).contains(&limit),
                "rate_limit_kbps must be 1-1048576"
            );
        }
        if let Some(template) = &self.output_template {
            ensure!(
                template.len() <= 120
                    && !template.starts_with(['/', '\\'])
                    && !template.contains(':')
                    && !template.chars().any(|c| c.is_control())
                    && !template.split(['/', '\\']).any(|seg| seg == ".."),
                "output_template must be a safe relative template without '..'"
            );
        }
        Ok(())
    }

    pub fn validate_existing_files(&self) -> Result<()> {
        self.validate()?;
        if let Some(path) = &self.video_cookies {
            ensure!(
                path.is_file(),
                "video_cookies file not found: {}",
                path.display()
            );
        }
        if let Some(path) = &self.gallery_config {
            ensure!(
                path.is_file(),
                "gallery_config file not found: {}",
                path.display()
            );
        }
        Ok(())
    }

    pub fn save(&self) -> Result<()> {
        let mut normalized = self.clone();
        normalized.normalize();
        normalized.validate()?;
        let dir = home()?;
        fs::create_dir_all(&dir)?;
        let path = dir.join("config.toml");
        let tmp = dir.join(format!("config.toml.tmp.{}", std::process::id()));
        fs::write(&tmp, toml::to_string_pretty(&normalized)?)?;
        fs::rename(&tmp, &path).inspect_err(|_| {
            let _ = fs::remove_file(&tmp);
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_proxy_schemes_and_limits() {
        let mut cfg = Config {
            proxy: Some("socks5h://127.0.0.1:1080".into()),
            rate_limit_kbps: Some(4096),
            output_template: Some("{platform}/{author}/{title}.{ext}".into()),
            ..Config::default()
        };
        assert!(cfg.validate().is_ok());

        cfg.proxy = Some("ftp://127.0.0.1:21".into());
        assert!(cfg.validate().is_err());

        cfg.proxy = None;
        cfg.rate_limit_kbps = Some(2_000_000);
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn rejects_unsafe_output_templates_and_relative_auth_paths() {
        for bad in [
            "../escape.mp4",
            "/abs/path.mp4",
            "C:\\Windows\\bad.mp4",
            "sub\\..\\bad.mp4",
        ] {
            let cfg = Config {
                output_template: Some(bad.into()),
                ..Config::default()
            };
            assert!(cfg.validate().is_err(), "expected rejection for {bad}");
        }

        let cfg = Config {
            video_cookies: Some(PathBuf::from("relative/cookies.txt")),
            ..Config::default()
        };
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn normalize_clears_blank_optional_fields() {
        let mut cfg = Config {
            proxy: Some("   ".into()),
            video_cookies: Some(PathBuf::from("  ")),
            gallery_config: Some(PathBuf::from("")),
            rate_limit_kbps: Some(0),
            output_template: Some(" \t ".into()),
            port: Some(0),
            ..Config::default()
        };
        cfg.normalize();
        assert!(cfg.proxy.is_none());
        assert!(cfg.video_cookies.is_none());
        assert!(cfg.gallery_config.is_none());
        assert!(cfg.rate_limit_kbps.is_none());
        assert!(cfg.output_template.is_none());
        assert!(cfg.port.is_none());
    }
}
