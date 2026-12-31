use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::fs;
use yoink_engine::queue::home;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct UiPreferences {
    pub language: String,
    pub mode: String,
    pub brand: String,
    pub radius: String,
    pub font: String,
    pub scale: u16,
    pub notifications: bool,
    #[serde(rename = "nativeTitlebar")]
    pub native_titlebar: bool,
    #[serde(rename = "askSavePath")]
    pub ask_save_path: bool,
    #[serde(rename = "watchClipboard")]
    pub watch_clipboard: bool,
}

impl Default for UiPreferences {
    fn default() -> Self {
        Self {
            language: "system".into(),
            mode: "dark".into(),
            brand: "#1ed760".into(),
            radius: "pill".into(),
            font: "default".into(),
            scale: 100,
            notifications: false,
            native_titlebar: false,
            ask_save_path: false,
            watch_clipboard: false,
        }
    }
}

impl UiPreferences {
    pub fn load() -> Result<Self> {
        let path = home()?.join("preferences.json");
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        serde_json::from_str(&fs::read_to_string(&path)?)
            .with_context(|| format!("invalid {}", path.display()))
    }

    pub(crate) fn validate(&self) -> Result<()> {
        ensure!(
            matches!(self.language.as_str(), "system" | "zh-CN" | "en"),
            "invalid language"
        );
        ensure!(
            matches!(self.mode.as_str(), "system" | "dark" | "light"),
            "invalid mode"
        );
        ensure!(
            self.brand.len() == 7
                && self.brand.starts_with('#')
                && self.brand[1..].bytes().all(|b| b.is_ascii_hexdigit()),
            "invalid brand color"
        );
        ensure!(
            matches!(self.radius.as_str(), "pill" | "rounded" | "compact"),
            "invalid radius"
        );
        ensure!(
            !self.font.trim().is_empty() && self.font.len() <= 120,
            "invalid font"
        );
        ensure!(matches!(self.scale, 90 | 100 | 110), "invalid font scale");
        Ok(())
    }

    pub(crate) fn save(&self) -> Result<()> {
        self.validate()?;
        let dir = home()?;
        fs::create_dir_all(&dir)?;
        let path = dir.join("preferences.json");
        let tmp = dir.join(format!("preferences.json.tmp.{}", std::process::id()));
        fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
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
    fn validates_theme_and_preference_fields() {
        let mut prefs = UiPreferences::default();
        assert!(prefs.validate().is_ok());

        prefs.mode = "system".into();
        assert!(prefs.validate().is_ok());

        prefs.mode = "sepia".into();
        assert!(prefs.validate().is_err());
        prefs.mode = "dark".into();

        prefs.brand = "green".into();
        assert!(prefs.validate().is_err());

        prefs = UiPreferences {
            scale: 125,
            ..UiPreferences::default()
        };
        assert!(prefs.validate().is_err());

        prefs = UiPreferences {
            language: "fr".into(),
            ..UiPreferences::default()
        };
        assert!(prefs.validate().is_err());

        prefs = UiPreferences {
            font: "   ".into(),
            ..UiPreferences::default()
        };
        assert!(prefs.validate().is_err());
    }
}
