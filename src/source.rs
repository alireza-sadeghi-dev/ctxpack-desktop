mod local;
mod ops;
mod path;

use anyhow::{Context, Result};
use local::list_local;
pub use path::{Distro, ParsedPath, list_distros, parse_path, parse_path_with_home};
use std::path::Path;
use std::process::Command;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceKind {
    Local,
    Wsl { distro: String },
}

#[derive(Clone, Debug)]
pub struct Source {
    pub kind: SourceKind,
    pub root: String,
    pub prefix: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadResult {
    pub files: Vec<(String, Vec<u8>)>,
    pub missing: Vec<String>,
    pub error: Option<String>,
}

impl Source {
    pub fn local(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref();
        let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        Self {
            kind: SourceKind::Local,
            root: canonical.to_string_lossy().into_owned(),
            prefix: Vec::new(),
        }
    }

    pub fn wsl(distro: &str, root: &str) -> Self {
        let root = path::normalize_posix(root);
        let prefix = vec![
            "wsl.exe".to_string(),
            "-d".to_string(),
            distro.to_string(),
            "--cd".to_string(),
            root.clone(),
            "--exec".to_string(),
        ];
        Self {
            kind: SourceKind::Wsl {
                distro: distro.to_string(),
            },
            root,
            prefix,
        }
    }

    pub fn wsl_with_prefix(distro: &str, root: &str, prefix: Vec<String>) -> Self {
        Self {
            kind: SourceKind::Wsl {
                distro: distro.to_string(),
            },
            root: root.to_string(),
            prefix,
        }
    }

    pub fn from_parsed(parsed: &ParsedPath) -> Self {
        match parsed {
            ParsedPath::Local(path) => Self::local(path),
            ParsedPath::Wsl { distro, path } => Self::wsl(distro, path),
        }
    }

    pub fn local_root(&self) -> Option<&str> {
        match self.kind {
            SourceKind::Local => Some(&self.root),
            SourceKind::Wsl { .. } => None,
        }
    }

    pub fn display_path(&self) -> String {
        match &self.kind {
            SourceKind::Local => self.root.clone(),
            SourceKind::Wsl { distro } => {
                let tail = self.root.trim_start_matches('/').replace('/', "\\");
                if tail.is_empty() {
                    format!("\\\\wsl.localhost\\{distro}")
                } else {
                    format!("\\\\wsl.localhost\\{distro}\\{tail}")
                }
            }
        }
    }

    pub fn run_capture(&self, program: &str, args: &[String]) -> Result<std::process::Output> {
        self.command(program)
            .args(args)
            .output()
            .with_context(|| format!("failed to run {program}"))
    }

    fn command(&self, program: &str) -> Command {
        let mut cmd = if let Some(first) = self.prefix.first() {
            let mut c = Command::new(first);
            c.args(&self.prefix[1..]);
            c.arg(program);
            c
        } else {
            let mut c = Command::new(program);
            c.current_dir(&self.root);
            c
        };
        apply_windows(&mut cmd);
        cmd
    }

    pub fn list(&self, excluded: &[String]) -> Result<Vec<(String, u64)>> {
        match self.kind {
            SourceKind::Local => list_local(Path::new(&self.root), excluded),
            SourceKind::Wsl { .. } => self.list_wsl(excluded),
        }
    }

    pub fn read(&self, paths: &[String]) -> Result<ReadResult> {
        match self.kind {
            SourceKind::Local => self.read_local(paths),
            SourceKind::Wsl { .. } => self.read_wsl(paths),
        }
    }
}

pub fn parse_cli_path(input: &str) -> Result<ParsedPath> {
    #[cfg(windows)]
    {
        let trimmed = input.trim();
        if (trimmed.starts_with('/') || trimmed == "~" || trimmed.starts_with("~/"))
            && let Ok(distros) = list_distros()
        {
            let selected = distros
                .iter()
                .find(|d| d.default)
                .or_else(|| distros.first())
                .map(|d| d.name.clone());
            if let Some(distro) = selected {
                return parse_path(trimmed, Some(&distro));
            }
        }
    }
    parse_path(input, None)
}

pub fn parse_gui_path(input: &str, selected_distro: Option<&str>) -> Result<ParsedPath> {
    #[cfg(windows)]
    {
        let trimmed = input.trim();
        if let Some(distro) = selected_distro
            && (trimmed.starts_with('/') || trimmed == "~" || trimmed.starts_with("~/"))
        {
            return parse_path(trimmed, Some(distro));
        }
    }
    let _ = selected_distro;
    parse_cli_path(input)
}

pub fn platform_distros() -> Result<Vec<Distro>> {
    #[cfg(windows)]
    {
        list_distros()
    }
    #[cfg(not(windows))]
    {
        Ok(Vec::new())
    }
}

pub(super) fn apply_windows(cmd: &mut Command) {
    let _ = cmd;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
        cmd.env("WSL_UTF8", "1");
    }
}
