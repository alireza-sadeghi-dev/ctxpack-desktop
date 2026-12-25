use super::path::{normalize_tar_path, parse_z_paths};
use super::{ReadResult, Source, SourceKind};
use anyhow::{Context, Result, anyhow, bail};
use std::io::{Read, Write};
use std::path::Path;
use std::process::Stdio;

impl Source {
    pub(super) fn list_wsl(&self, excluded: &[String]) -> Result<Vec<(String, u64)>> {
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

    pub(super) fn read_local(&self, paths: &[String]) -> Result<ReadResult> {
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

    pub(super) fn read_wsl(&self, paths: &[String]) -> Result<ReadResult> {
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

    fn git_command(&self) -> std::process::Command {
        const GIT_ARGS: &[&str] = &[
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.untrackedCache=false",
            "--no-optional-locks",
        ];
        const DANGEROUS_ENV: &[&str] = &[
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_INDEX_FILE",
            "GIT_OBJECT_DIRECTORY",
            "GIT_ALTERNATE_OBJECT_DIRECTORIES",
            "GIT_CONFIG",
            "GIT_CONFIG_PARAMETERS",
            "GIT_CONFIG_COUNT",
            "GIT_CONFIG_SYSTEM",
            "GIT_EXTERNAL_DIFF",
            "GIT_DIFF_OPTS",
            "GIT_SSH",
            "GIT_SSH_COMMAND",
            "GIT_ASKPASS",
            "SSH_ASKPASS",
            "GIT_PAGER",
            "PAGER",
            "GIT_EDITOR",
            "GIT_SEQUENCE_EDITOR",
            "GIT_EXEC_PATH",
            "GIT_NAMESPACE",
        ];
        match self.kind {
            SourceKind::Wsl { .. } => {
                let mut cmd = self.command("env");
                for key in DANGEROUS_ENV {
                    cmd.args(["-u", key]);
                }
                cmd.args([
                    "GIT_CONFIG_NOSYSTEM=1",
                    "GIT_CONFIG_GLOBAL=/dev/null",
                    "GIT_ATTR_NOSYSTEM=1",
                    "GIT_TERMINAL_PROMPT=0",
                    "git",
                ])
                .args(GIT_ARGS);
                cmd
            }
            SourceKind::Local => {
                let mut cmd = self.command("git");
                cmd.args(GIT_ARGS)
                    .env("GIT_CONFIG_NOSYSTEM", "1")
                    .env("GIT_CONFIG_GLOBAL", null_device())
                    .env("GIT_ATTR_NOSYSTEM", "1")
                    .env("GIT_TERMINAL_PROMPT", "0");
                for key in DANGEROUS_ENV {
                    cmd.env_remove(key);
                }
                cmd
            }
        }
    }

    pub fn git_changed(&self) -> Result<Vec<String>> {
        let check = self
            .git_command()
            .args(["rev-parse", "--is-inside-work-tree"])
            .output()
            .context("failed to run git")?;
        if !check.status.success() {
            bail!("{} is not a git repository", self.root);
        }
        let mut changed = Vec::new();
        let head = self
            .git_command()
            .args(["rev-parse", "--verify", "HEAD"])
            .output()
            .context("failed to run git")?;
        if head.status.success() {
            let diff = self
                .git_command()
                .args([
                    "diff",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--name-only",
                    "--relative",
                    "-z",
                    "HEAD",
                ])
                .output()
                .context("failed to run git diff")?;
            if !diff.status.success() {
                let err = String::from_utf8_lossy(&diff.stderr);
                bail!("git diff failed: {}", err.trim());
            }
            parse_z_paths(&diff.stdout, &mut changed);
        }
        let untracked = self
            .git_command()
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

fn null_device() -> &'static str {
    if std::path::MAIN_SEPARATOR == '\\' {
        "NUL"
    } else {
        "/dev/null"
    }
}
