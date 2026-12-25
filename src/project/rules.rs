use super::{FileEntry, has_secret_content};
use crate::source::Source;
use anyhow::Result;
use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use std::collections::BTreeSet;

pub(super) fn compute_files(
    source: &Source,
    excluded: &[String],
    max_bytes: u64,
) -> Result<Vec<FileEntry>> {
    let listed = source.list(excluded)?;
    let ignore_paths: Vec<String> = listed
        .iter()
        .filter(|(path, _)| path.rsplit('/').next() == Some(".gitignore"))
        .map(|(path, _)| path.clone())
        .collect();
    let mut rules: Vec<(String, Gitignore)> = Vec::new();
    if !ignore_paths.is_empty() {
        let read = source.read(&ignore_paths)?;
        let mut contents: Vec<(String, Vec<u8>)> = read.files;
        contents.sort_by(|a, b| {
            let ad = a.0.matches('/').count();
            let bd = b.0.matches('/').count();
            ad.cmp(&bd).then_with(|| a.0.cmp(&b.0))
        });
        for (path, bytes) in contents {
            let base = match path.rsplit_once('/') {
                Some((dir, _)) => dir.to_string(),
                None => String::new(),
            };
            let text = String::from_utf8_lossy(&bytes);
            let mut builder = GitignoreBuilder::new(".");
            for (i, line) in text.lines().enumerate() {
                let line = if i == 0 {
                    line.trim_start_matches('\u{feff}')
                } else {
                    line
                };
                let _ = builder.add_line(None, line);
            }
            if let Ok(gi) = builder.build() {
                rules.push((base, gi));
            }
        }
    }
    let candidates: Vec<String> = listed
        .iter()
        .filter(|(path, size)| !is_secret(path) && !is_binary(path) && *size <= max_bytes)
        .map(|(path, _)| path.clone())
        .collect();
    let mut content_secrets = BTreeSet::new();
    if !candidates.is_empty()
        && let Ok(read) = source.read(&candidates)
    {
        for (path, bytes) in read.files {
            if bytes.contains(&0) {
                continue;
            }
            if let Ok(text) = std::str::from_utf8(&bytes)
                && has_secret_content(text)
            {
                content_secrets.insert(path);
            }
        }
    }
    let mut files = Vec::with_capacity(listed.len());
    for (rel_path, size) in listed {
        let ignored = is_ignored(&rules, &rel_path);
        let binary = is_binary(&rel_path);
        let content_secret = content_secrets.contains(&rel_path);
        let secret = is_secret(&rel_path) || content_secret;
        let large = size > max_bytes;
        files.push(FileEntry {
            rel_path,
            size,
            ignored,
            binary,
            secret,
            content_secret,
            large,
        });
    }
    files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    Ok(files)
}

fn is_ignored(rules: &[(String, Gitignore)], path: &str) -> bool {
    let mut ignored = false;
    for (base, gi) in rules {
        let rel = if base.is_empty() {
            Some(path)
        } else {
            path.strip_prefix(&format!("{base}/"))
        };
        let Some(rel) = rel else { continue };
        if rel.is_empty() {
            continue;
        }
        match gi.matched_path_or_any_parents(rel, false) {
            Match::Ignore(_) => ignored = true,
            Match::Whitelist(_) => ignored = false,
            Match::None => {}
        }
    }
    ignored
}

pub fn is_secret(path: &str) -> bool {
    let lower = path.to_lowercase();
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    if name == ".env" {
        return true;
    }
    if name.starts_with(".env.") && name != ".env.example" {
        return true;
    }
    if [
        ".npmrc",
        ".netrc",
        ".git-credentials",
        ".pgpass",
        ".s3cfg",
        ".htpasswd",
        ".envrc",
        ".pypirc",
        ".dockercfg",
        "credentials",
        "credentials.json",
    ]
    .contains(&name)
    {
        return true;
    }
    if [
        ".aws/credentials",
        ".aws/config",
        ".kube/config",
        ".docker/config.json",
        ".config/gcloud/application_default_credentials.json",
    ]
    .iter()
    .any(|suffix| lower == *suffix || lower.ends_with(&format!("/{suffix}")))
    {
        return true;
    }
    if name.starts_with("service-account") && name.ends_with(".json") {
        return true;
    }
    if name.starts_with("id_rsa") || name.starts_with("id_ed25519") {
        return true;
    }
    if (name.starts_with("id_ecdsa") || name.starts_with("id_dsa")) && !name.ends_with(".pub") {
        return true;
    }
    const SUFFIXES: &[&str] = &[
        ".pem",
        ".key",
        ".pfx",
        ".p12",
        ".p8",
        ".jks",
        ".keystore",
        ".ppk",
        ".asc",
        ".gpg",
        ".tfstate",
        ".tfvars",
        ".tfvars.json",
        ".kdbx",
    ];
    SUFFIXES.iter().any(|suffix| name.ends_with(suffix)) || name.contains(".tfstate.")
}

pub fn is_binary(path: &str) -> bool {
    let Some(name) = path.rsplit('/').next() else {
        return false;
    };
    let Some((_, ext)) = name.rsplit_once('.') else {
        return false;
    };
    matches!(
        ext.to_lowercase().as_str(),
        "exe"
            | "dll"
            | "so"
            | "dylib"
            | "bin"
            | "o"
            | "a"
            | "obj"
            | "lib"
            | "class"
            | "jar"
            | "wasm"
            | "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "bmp"
            | "webp"
            | "ico"
            | "pdf"
            | "zip"
            | "gz"
            | "tgz"
            | "bz2"
            | "xz"
            | "7z"
            | "rar"
            | "tar"
            | "mp3"
            | "wav"
            | "ogg"
            | "mp4"
            | "mov"
            | "avi"
            | "mkv"
            | "woff"
            | "woff2"
            | "ttf"
            | "otf"
            | "db"
            | "sqlite"
            | "sqlite3"
    )
}
