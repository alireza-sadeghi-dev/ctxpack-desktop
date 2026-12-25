use super::FileEntry;
use crate::source::Source;
use anyhow::Result;
use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder};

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
    let mut files = Vec::with_capacity(listed.len());
    for (rel_path, size) in listed {
        let ignored = is_ignored(&rules, &rel_path);
        let binary = is_binary(&rel_path);
        let secret = is_secret(&rel_path);
        let large = size > max_bytes;
        files.push(FileEntry {
            rel_path,
            size,
            ignored,
            binary,
            secret,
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
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    if name == ".env" {
        return true;
    }
    if name.starts_with(".env.") && name != ".env.example" {
        return true;
    }
    name.ends_with(".pem")
        || name.ends_with(".key")
        || name.ends_with(".pfx")
        || name.starts_with("id_rsa")
        || name.starts_with("id_ed25519")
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
