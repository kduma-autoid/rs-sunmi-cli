//! Credentials config file (`~/.config/sunmi/config.toml`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::cli::{GlobalArgs, PondArg};

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ConfigFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_profile: Option<String>,
    #[serde(default)]
    pub profiles: BTreeMap<String, Profile>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub app_id: String,
    pub app_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pond: Option<String>,
}

pub fn default_path() -> PathBuf {
    if let Some(x) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(x).join("sunmi").join("config.toml");
    }
    #[cfg(windows)]
    {
        if let Some(d) = dirs::config_dir() {
            return d.join("sunmi").join("config.toml");
        }
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".config")
        .join("sunmi")
        .join("config.toml")
}

pub fn path(global: &GlobalArgs) -> PathBuf {
    global.config.clone().unwrap_or_else(default_path)
}

impl ConfigFile {
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(s) => toml::from_str(&s)
                .with_context(|| format!("invalid config file {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("cannot read {}", path.display())),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("cannot create {}", dir.display()))?;
        }
        let text = toml::to_string_pretty(self)?;
        write_private(path, text.as_bytes())
            .with_context(|| format!("cannot write {}", path.display()))
    }
}

#[cfg(unix)]
fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    f.write_all(data)
}

#[cfg(not(unix))]
fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    std::fs::write(path, data)
}

/// Effective settings after merging flags/env with the selected profile.
#[derive(Debug, Clone)]
pub struct Settings {
    pub app_id: Option<String>,
    pub app_key: Option<String>,
    pub base_url: Option<String>,
    pub pond: Option<PondArg>,
}

pub fn resolve(global: &GlobalArgs) -> Result<Settings> {
    let path = path(global);
    let file = ConfigFile::load(&path)?;
    let profile_name = global.profile.clone().or(file.default_profile.clone());
    let profile = match &profile_name {
        Some(name) => match file.profiles.get(name) {
            Some(p) => Some(p.clone()),
            None if global.profile.is_some() => {
                bail!("profile `{name}` not found in {}", path.display())
            }
            None => None,
        },
        None => file.profiles.get("default").cloned(),
    };
    let pond = match profile.as_ref().and_then(|p| p.pond.as_deref()) {
        Some("public") => Some(PondArg::Public),
        Some("private") => Some(PondArg::Private),
        Some(other) => bail!("invalid pond `{other}` in profile (expected public|private)"),
        None => None,
    };
    Ok(Settings {
        app_id: global
            .app_id
            .clone()
            .filter(|s| !s.is_empty())
            .or_else(|| profile.as_ref().map(|p| p.app_id.clone())),
        app_key: global
            .app_key
            .clone()
            .filter(|s| !s.is_empty())
            .or_else(|| profile.as_ref().map(|p| p.app_key.clone())),
        base_url: global
            .base_url
            .clone()
            .filter(|s| !s.is_empty())
            .or_else(|| profile.as_ref().and_then(|p| p.base_url.clone())),
        pond,
    })
}
