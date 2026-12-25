use crate::pack::Format;
use crate::project::Selection;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "default_excluded")]
    pub excluded_dirs: Vec<String>,
    #[serde(default = "default_max_kb")]
    pub max_file_kb: u64,
    #[serde(default = "default_token_budget")]
    pub token_budget: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            excluded_dirs: default_excluded(),
            max_file_kb: default_max_kb(),
            token_budget: default_token_budget(),
        }
    }
}

impl Settings {
    pub fn max_file_bytes(&self) -> u64 {
        self.max_file_kb.saturating_mul(1024)
    }
}

fn default_excluded() -> Vec<String> {
    [".git", "node_modules", "target", ".venv", "__pycache__"]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

fn default_max_kb() -> u64 {
    256
}

fn default_token_budget() -> u64 {
    100_000
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedRoot {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distro: Option<String>,
    pub label: String,
    #[serde(default)]
    pub selection: Selection,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedWorkspace {
    #[serde(default)]
    pub roots: Vec<SavedRoot>,
    #[serde(default)]
    pub task: String,
    #[serde(default)]
    pub format: Format,
}

impl Default for SavedWorkspace {
    fn default() -> Self {
        Self {
            roots: Vec::new(),
            task: String::new(),
            format: Format::Markdown,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub recent: Vec<String>,
    #[serde(default)]
    pub workspace: SavedWorkspace,
    #[serde(default)]
    pub presets: BTreeMap<String, SavedWorkspace>,
}

impl Config {
    pub fn path() -> Result<PathBuf> {
        let dir = dirs::config_dir().context("cannot determine config directory")?;
        Ok(dir.join("ctxpack").join("config.json"))
    }

    pub fn load() -> Result<Self> {
        let path = Self::path()?;
        Self::load_from(&path)
    }

    pub fn load_from(path: &Path) -> Result<Self> {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(err) => return Err(err).with_context(|| format!("cannot read {}", path.display())),
        };
        match serde_json::from_slice::<Config>(&bytes) {
            Ok(config) => Ok(config),
            Err(_) => {
                let mut backup = path.as_os_str().to_os_string();
                backup.push(".bak");
                let backup = PathBuf::from(backup);
                let _ = std::fs::remove_file(&backup);
                let _ = std::fs::rename(path, &backup);
                Ok(Self::default())
            }
        }
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path()?;
        self.save_to(&path)
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("cannot create {}", parent.display()))?;
        }
        let mut tmp = path.as_os_str().to_os_string();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        let data = serde_json::to_vec_pretty(self).context("cannot serialize config")?;
        std::fs::write(&tmp, &data).with_context(|| format!("cannot write {}", tmp.display()))?;
        std::fs::rename(&tmp, path)
            .with_context(|| format!("cannot replace {}", path.display()))?;
        Ok(())
    }

    pub fn add_recent(&mut self, folder: String) {
        if folder.trim().is_empty() {
            return;
        }
        self.recent.retain(|item| item != &folder);
        self.recent.insert(0, folder);
        self.recent.truncate(10);
    }

    pub fn save_preset(&mut self, name: &str, workspace: SavedWorkspace) {
        if !name.trim().is_empty() {
            self.presets.insert(name.to_string(), workspace);
        }
    }

    pub fn delete_preset(&mut self, name: &str) {
        self.presets.remove(name);
    }
}

pub fn config_path_or_error() -> Result<PathBuf> {
    let path = Config::path()?;
    if path.as_os_str().is_empty() {
        bail!("empty config path");
    }
    Ok(path)
}
