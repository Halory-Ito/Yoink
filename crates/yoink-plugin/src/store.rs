use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

pub(crate) const BUILTINS: [&str; 3] = ["http", "yt-dlp", "gallery-dl"];
const ALLOWED_CAPABILITIES: [&str; 4] = ["inspect", "download", "account", "collection"];

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PluginPreset {
    pub id: String,
    pub label: String,
    pub url: String,
    #[serde(default)]
    pub requires_handle: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub kind: &'static str,
    pub source: &'static str,
    pub domains: Vec<String>,
    pub cookie_domains: Vec<String>,
    pub capabilities: Vec<String>,
    pub presets: Vec<PluginPreset>,
    pub priority: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dir: Option<PathBuf>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Plugin {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    pub command: PathBuf,
    #[serde(default)]
    pub args: Vec<String>,
    pub domains: Vec<String>,
    #[serde(default)]
    pub cookie_domains: Vec<String>,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub presets: Vec<PluginPreset>,
    #[serde(default)]
    pub priority: i32,
    #[serde(skip)]
    pub dir: PathBuf,
    #[serde(skip)]
    pub source: &'static str,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RegisteredStore {
    #[serde(default)]
    pub plugins: Vec<RegisteredEntry>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RegisteredEntry {
    pub id: String,
    pub dir: PathBuf,
}

impl Plugin {
    pub(crate) fn info(&self) -> PluginInfo {
        let cookie_domains = if self.cookie_domains.is_empty() {
            self.domains.iter().map(|d| format!(".{d}")).collect()
        } else {
            self.cookie_domains.clone()
        };
        let capabilities = if self.capabilities.is_empty() {
            vec!["inspect".into(), "download".into()]
        } else {
            self.capabilities.clone()
        };
        PluginInfo {
            id: self.id.clone(),
            name: self.name.clone().unwrap_or_else(|| self.id.clone()),
            kind: "external",
            source: self.source,
            domains: self.domains.clone(),
            cookie_domains,
            capabilities,
            presets: self.presets.clone(),
            priority: self.priority,
            dir: Some(self.dir.clone()),
        }
    }

    pub(crate) fn supports(&self, capability: &str) -> bool {
        if self.capabilities.is_empty() {
            matches!(capability, "inspect" | "download")
        } else {
            self.capabilities.iter().any(|c| c == capability)
        }
    }
}

fn validate_id(id: &str) -> Result<()> {
    ensure!(
        !id.is_empty()
            && id.len() <= 64
            && !BUILTINS.contains(&id)
            && id.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric())
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')),
        "invalid or reserved plugin id: {id}"
    );
    Ok(())
}

fn validate_domain(domain: &str) -> Result<()> {
    ensure!(
        !domain.is_empty()
            && domain.len() <= 253
            && !domain.starts_with('.')
            && !domain.ends_with('.')
            && !domain.contains("..")
            && domain.split('.').all(|label| {
                !label.is_empty()
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            }),
        "invalid lowercase ASCII domain: {domain}"
    );
    Ok(())
}

fn home() -> Result<PathBuf> {
    let path = env::var_os("YOINK_HOME")
        .map(PathBuf::from)
        .or_else(|| env::home_dir().map(|p| p.join(".yoink")))
        .context("set YOINK_HOME")?;
    ensure!(path.is_absolute(), "YOINK_HOME must be absolute");
    Ok(path)
}

pub(crate) fn registry_file() -> Result<PathBuf> {
    Ok(home()?.join("plugins.toml"))
}

pub(crate) fn read_store(path: &Path) -> Result<RegisteredStore> {
    if !path.try_exists()? {
        return Ok(RegisteredStore::default());
    }
    toml::from_str(&fs::read_to_string(path)?)
        .with_context(|| format!("invalid {}", path.display()))
}

fn write_store(path: &Path, store: &RegisteredStore) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let body = toml::to_string_pretty(store)?;
    let tmp = path.with_extension(format!("toml.tmp.{}", std::process::id()));
    fs::write(&tmp, body)?;
    fs::rename(&tmp, path).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })?;
    Ok(())
}

fn resolve_command(raw: &Path, plugin_id: &str) -> Result<PathBuf> {
    if raw.is_absolute() {
        return Ok(raw.to_path_buf());
    }
    match raw.to_str() {
        Some("python" | "python3") => crate::tools::find_python().with_context(|| {
            format!(
                "{plugin_id} requires Python 3 (run `yoink deps install` or install Python on PATH)"
            )
        }),
        Some("node") => crate::tools::find("node")
            .with_context(|| format!("{plugin_id} requires Node.js on PATH or YOINK_NODE")),
        _ => anyhow::bail!(
            "{plugin_id} requires an absolute executable path (or runtime shorthand: python, python3, node)"
        ),
    }
}

pub(crate) fn load_manifest(path: &Path, source: &'static str) -> Result<Plugin> {
    let mut p: Plugin = toml::from_str(&fs::read_to_string(path)?)
        .with_context(|| format!("invalid {}", path.display()))?;
    validate_id(&p.id)?;
    ensure!(
        !p.domains.is_empty(),
        "{} must declare at least one domain",
        p.id
    );
    for domain in &p.domains {
        validate_domain(domain).with_context(|| format!("in plugin {}", p.id))?;
    }
    for domain in &p.cookie_domains {
        let bare = domain.strip_prefix('.').unwrap_or(domain);
        validate_domain(bare).with_context(|| format!("cookie_domain in plugin {}", p.id))?;
    }
    for cap in &p.capabilities {
        ensure!(
            ALLOWED_CAPABILITIES.contains(&cap.as_str()),
            "{} declared unknown capability: {cap}",
            p.id
        );
    }
    for preset in &p.presets {
        ensure!(
            !preset.id.trim().is_empty()
                && !preset.label.trim().is_empty()
                && (preset.url.starts_with("https://") || preset.url.starts_with("http://")),
            "{} declared invalid preset '{}'",
            p.id,
            preset.id
        );
    }
    p.command = resolve_command(&p.command, &p.id)?;
    p.dir = path
        .parent()
        .context("missing plugin directory")?
        .to_owned();
    p.source = source;
    Ok(p)
}

pub(crate) fn read_dir(dir: &Path, source: &'static str) -> Result<Vec<Plugin>> {
    ensure!(dir.is_absolute(), "plugin directory must be absolute");
    let mut plugins: Vec<Plugin> = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path().join("plugin.toml");
        if !path.is_file() {
            continue;
        }
        let p = load_manifest(&path, source)?;
        ensure!(
            !plugins.iter().any(|x| x.id == p.id),
            "duplicate or reserved plugin id: {}",
            p.id
        );
        plugins.push(p);
    }
    Ok(plugins)
}

/// Register a local plugin directory or manifest path in `<YOINK_HOME>/plugins.toml`.
/// Never executes install scripts or the plugin binary.
pub fn install(path: &Path) -> Result<PluginInfo> {
    let abs = std::path::absolute(path)?;
    let dir = if abs.file_name().and_then(|n| n.to_str()) == Some("plugin.toml") && abs.is_file() {
        abs.parent().context("invalid plugin.toml path")?.to_owned()
    } else {
        abs
    };
    ensure!(
        dir.is_dir(),
        "plugin directory not found: {}",
        dir.display()
    );
    let manifest = dir.join("plugin.toml");
    ensure!(
        manifest.is_file(),
        "missing plugin.toml in {}",
        dir.display()
    );
    let plugin = load_manifest(&manifest, "registered")?;
    ensure!(
        plugin.command.is_file(),
        "{} command does not exist: {}",
        plugin.id,
        plugin.command.display()
    );
    let store_path = registry_file()?;
    let mut store = read_store(&store_path)?;
    ensure!(
        !store.plugins.iter().any(|e| e.id == plugin.id),
        "plugin '{}' is already installed; remove it first",
        plugin.id
    );
    if let Some(env_dir) = env::var_os("YOINK_PLUGIN_DIR") {
        let env_plugins = read_dir(Path::new(&env_dir), "env")?;
        ensure!(
            !env_plugins.iter().any(|p| p.id == plugin.id),
            "plugin '{}' conflicts with YOINK_PLUGIN_DIR",
            plugin.id
        );
    }
    store.plugins.push(RegisteredEntry {
        id: plugin.id.clone(),
        dir,
    });
    write_store(&store_path, &store)?;
    Ok(plugin.info())
}

/// Unregister a local plugin by ID without deleting any files on disk.
pub fn remove(id: &str) -> Result<PathBuf> {
    ensure!(
        !BUILTINS.contains(&id),
        "cannot remove built-in plugin: {id}"
    );
    let store_path = registry_file()?;
    let mut store = read_store(&store_path)?;
    let index = store
        .plugins
        .iter()
        .position(|e| e.id == id)
        .with_context(|| format!("plugin not installed: {id}"))?;
    let removed = store.plugins.remove(index);
    write_store(&store_path, &store)?;
    Ok(removed.dir)
}
