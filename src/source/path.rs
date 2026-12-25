use super::apply_windows;
use anyhow::{Context, Result, bail};
use std::process::Command;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParsedPath {
    Local(String),
    Wsl { distro: String, path: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Distro {
    pub name: String,
    pub default: bool,
}

pub(super) fn normalize_posix(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    for part in normalized.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", parts.join("/"))
    }
}

fn parse_unc(input: &str) -> Option<(String, String)> {
    let norm = input.replace('/', "\\");
    let rest = norm
        .strip_prefix("\\\\?\\UNC\\")
        .or_else(|| norm.strip_prefix("\\\\"))?;
    let mut parts = rest.split('\\');
    let host = parts.next()?;
    let host_lower = host.to_ascii_lowercase();
    if host_lower != "wsl.localhost" && host_lower != "wsl$" {
        return None;
    }
    let distro = parts.next()?;
    if distro.is_empty() {
        return None;
    }
    let tail: Vec<&str> = parts.filter(|p| !p.is_empty()).collect();
    let path = if tail.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", tail.join("/"))
    };
    Some((distro.to_string(), path))
}

fn expand_tilde(input: &str, home: &str) -> String {
    let home = home.trim_end_matches('/');
    let rest = input.strip_prefix('~').unwrap_or(input);
    if rest.is_empty() {
        if home.is_empty() {
            "/".to_string()
        } else {
            normalize_posix(home)
        }
    } else if let Some(tail) = rest.strip_prefix('/') {
        normalize_posix(&format!("{home}/{tail}"))
    } else {
        normalize_posix(input)
    }
}

fn wsl_home(distro: &str) -> Result<String> {
    let mut cmd = Command::new("wsl.exe");
    cmd.args(["-d", distro, "--exec", "printenv", "HOME"]);
    apply_windows(&mut cmd);
    let output = cmd.output().context("failed to run wsl.exe")?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        bail!("cannot resolve home in {distro}: {}", err.trim());
    }
    let home = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if home.is_empty() {
        bail!("empty HOME in {distro}");
    }
    Ok(home)
}

pub fn parse_path(input: &str, selected_distro: Option<&str>) -> Result<ParsedPath> {
    parse_path_with_home(input, selected_distro, None)
}

pub fn parse_path_with_home(
    input: &str,
    selected_distro: Option<&str>,
    home: Option<&str>,
) -> Result<ParsedPath> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        bail!("empty path");
    }
    if let Some((distro, path)) = parse_unc(trimmed) {
        return Ok(ParsedPath::Wsl {
            distro,
            path: normalize_posix(&path),
        });
    }
    if let Some(distro) = selected_distro {
        if trimmed == "~" || trimmed.starts_with("~/") {
            let home = match home {
                Some(h) => h.to_string(),
                None => wsl_home(distro)?,
            };
            return Ok(ParsedPath::Wsl {
                distro: distro.to_string(),
                path: expand_tilde(trimmed, &home),
            });
        }
        if trimmed.starts_with('/') {
            return Ok(ParsedPath::Wsl {
                distro: distro.to_string(),
                path: normalize_posix(trimmed),
            });
        }
    }
    Ok(ParsedPath::Local(trimmed.to_string()))
}

pub fn list_distros() -> Result<Vec<Distro>> {
    let mut cmd = Command::new("wsl.exe");
    cmd.args(["-l", "-v"]);
    apply_windows(&mut cmd);
    let output = cmd.output().context("failed to run wsl.exe -l -v")?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        bail!("wsl.exe -l -v failed: {}", err.trim());
    }
    let text = decode_wsl_output(&output.stdout);
    let mut distros = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let upper = trimmed.to_ascii_uppercase();
        if upper.starts_with("NAME") && upper.contains("STATE") {
            continue;
        }
        let (default, rest) = match trimmed.strip_prefix('*') {
            Some(r) => (true, r.trim()),
            None => (false, trimmed),
        };
        if let Some(name) = rest.split_whitespace().next()
            && !name.is_empty()
        {
            distros.push(Distro {
                name: name.to_string(),
                default,
            });
        }
    }
    Ok(distros)
}

fn decode_wsl_output(bytes: &[u8]) -> String {
    let zeros = bytes.iter().filter(|&&b| b == 0).count();
    if !bytes.is_empty() && zeros * 4 > bytes.len() {
        let (chunks, _) = bytes.as_chunks::<2>();
        let units: Vec<u16> = chunks
            .iter()
            .map(|chunk| u16::from_le_bytes(*chunk))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

pub(super) fn normalize_tar_path(path: &str) -> String {
    let mut p = path;
    while let Some(rest) = p.strip_prefix("./") {
        p = rest;
    }
    p.trim_start_matches('/').to_string()
}

pub(super) fn parse_z_paths(bytes: &[u8], out: &mut Vec<String>) {
    for raw in bytes.split(|&b| b == 0).filter(|s| !s.is_empty()) {
        let path = normalize_tar_path(&String::from_utf8_lossy(raw));
        if !path.is_empty() {
            out.push(path);
        }
    }
}
