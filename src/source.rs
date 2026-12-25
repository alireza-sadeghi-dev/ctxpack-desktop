mod local;
mod path;

use anyhow::{Context, Result, anyhow, bail};
use local::list_local;
pub use path::{Distro, ParsedPath, list_distros, parse_path, parse_path_with_home};
use path::{normalize_tar_path, parse_z_paths};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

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

    fn list_wsl(&self, excluded: &[String]) -> Result<Vec<(String, u64)>> {
        let mut args: Vec<String> = vec![".".into(), "-type".into(), "d".into()];
        if !excluded.is_empty() {
            args.push("(".into());
            for (i, name) in excluded.iter().enumerate() {
                if i > 0 {
                    args.push("-o".into());
                }
                args.push("-name".into());
                args.push(name.clone());
            }
            args.extend([")", "-prune", "-o"].iter().map(|s| s.to_string()));
        }
        args.extend(
            ["-type", "f", "-printf", "%s\t%P\\0"]
                .iter()
                .map(|s| s.to_string()),
        );
        let output = self
            .command("find")
            .args(&args)
            .output()
            .context("failed to run find")?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            bail!("find failed: {}", err.trim());
        }
        let mut out = Vec::new();
        for rec in output.stdout.split(|&b| b == 0).filter(|r| !r.is_empty()) {
            let mut parts = rec.splitn(2, |&b| b == b'\t');
            let size_part = parts
                .next()
                .ok_or_else(|| anyhow!("malformed find record"))?;
            let path_part = parts
                .next()
                .ok_or_else(|| anyhow!("malformed find record"))?;
            let size_text = std::str::from_utf8(size_part)?;
            let size = size_text.trim().parse::<u64>()?;
            let path = String::from_utf8_lossy(path_part).into_owned();
            if !path.is_empty() {
                out.push((path, size));
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(out)
    }

    pub fn read(&self, paths: &[String]) -> Result<ReadResult> {
        match self.kind {
            SourceKind::Local => self.read_local(paths),
            SourceKind::Wsl { .. } => self.read_wsl(paths),
        }
    }

    fn read_local(&self, paths: &[String]) -> Result<ReadResult> {
        let root = Path::new(&self.root);
        if !root.is_dir() {
            bail!("root is not accessible: {}", self.root);
        }
        let mut result = ReadResult::default();
        for rel in paths {
            match std::fs::read(root.join(rel)) {
                Ok(bytes) => result.files.push((rel.clone(), bytes)),
                Err(_) => result.missing.push(rel.clone()),
            }
        }
        Ok(result)
    }

    fn read_wsl(&self, paths: &[String]) -> Result<ReadResult> {
        let mut child = self
            .command("tar")
            .args(["-cf", "-", "--null", "-T", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("failed to run tar")?;
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| anyhow!("tar stdin unavailable"))?;
        let mut payload = Vec::new();
        for path in paths {
            payload.extend_from_slice(path.as_bytes());
            payload.push(0);
        }
        let writer = std::thread::spawn(move || {
            let _ = stdin.write_all(&payload);
        });
        let mut stderr = child
            .stderr
            .take()
            .ok_or_else(|| anyhow!("tar stderr unavailable"))?;
        let err_reader = std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = stderr.read_to_end(&mut buf);
            buf
        });
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| anyhow!("tar stdout unavailable"))?;
        let mut result = ReadResult::default();
        {
            let mut archive = tar::Archive::new(stdout);
            match archive.entries() {
                Ok(entries) => {
                    for item in entries {
                        let mut entry = match item {
                            Ok(entry) => entry,
                            Err(err) => {
                                result.error = Some(format!("tar: {err}"));
                                break;
                            }
                        };
                        let path = match entry.path() {
                            Ok(path) => normalize_tar_path(&path.to_string_lossy()),
                            Err(err) => {
                                result.error = Some(format!("tar path: {err}"));
                                continue;
                            }
                        };
                        if !entry.header().entry_type().is_file() {
                            continue;
                        }
                        let mut bytes = Vec::new();
                        match entry.read_to_end(&mut bytes) {
                            Ok(_) => result.files.push((path, bytes)),
                            Err(err) => {
                                result.error = Some(format!("tar read: {err}"));
                                break;
                            }
                        }
                    }
                }
                Err(err) => result.error = Some(format!("tar: {err}")),
            }
        }
        let status = child.wait().context("tar wait failed")?;
        let _ = writer.join();
        let err_bytes = err_reader.join().unwrap_or_default();
        if !status.success() {
            let msg = String::from_utf8_lossy(&err_bytes).trim().to_string();
            result.error = Some(if msg.is_empty() {
                format!("tar exited with {status}")
            } else {
                msg
            });
        }
        let got: std::collections::BTreeSet<&str> =
            result.files.iter().map(|(p, _)| p.as_str()).collect();
        for requested in paths {
            if !got.contains(requested.as_str()) {
                result.missing.push(requested.clone());
            }
        }
        Ok(result)
    }

    pub fn git_changed(&self) -> Result<Vec<String>> {
        let check = self
            .command("git")
            .args(["rev-parse", "--is-inside-work-tree"])
            .output()
            .context("failed to run git")?;
        if !check.status.success() {
            bail!("{} is not a git repository", self.root);
        }
        let mut changed = Vec::new();
        let head = self
            .command("git")
            .args(["rev-parse", "--verify", "HEAD"])
            .output()
            .context("failed to run git")?;
        if head.status.success() {
            let diff = self
                .command("git")
                .args(["diff", "--name-only", "--relative", "-z", "HEAD"])
                .output()
                .context("failed to run git diff")?;
            if !diff.status.success() {
                let err = String::from_utf8_lossy(&diff.stderr);
                bail!("git diff failed: {}", err.trim());
            }
            parse_z_paths(&diff.stdout, &mut changed);
        }
        let untracked = self
            .command("git")
            .args(["ls-files", "-o", "--exclude-standard", "-z"])
            .output()
            .context("failed to run git ls-files")?;
        if !untracked.status.success() {
            let err = String::from_utf8_lossy(&untracked.stderr);
            bail!("git ls-files failed: {}", err.trim());
        }
        parse_z_paths(&untracked.stdout, &mut changed);
        changed.sort();
        changed.dedup();
        Ok(changed)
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

pub(super) fn apply_windows(cmd: &mut Command) {
    let _ = cmd;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
        cmd.env("WSL_UTF8", "1");
    }
}
