use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};

pub(super) fn list_local(root: &Path, excluded: &[String]) -> Result<Vec<(String, u64)>> {
    if !root.is_dir() {
        bail!("root is not accessible: {}", root.display());
    }
    let mut out = Vec::new();
    let mut stack: Vec<(PathBuf, String)> = vec![(root.to_path_buf(), String::new())];
    while let Some((dir, rel_dir)) = stack.pop() {
        let entries =
            std::fs::read_dir(&dir).with_context(|| format!("cannot read {}", dir.display()))?;
        for entry in entries {
            let entry = entry?;
            let file_type = entry.file_type()?;
            if file_type.is_symlink() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let rel = if rel_dir.is_empty() {
                name.clone()
            } else {
                format!("{rel_dir}/{name}")
            };
            if file_type.is_dir() {
                if excluded.iter().any(|e| e == &name) {
                    continue;
                }
                stack.push((entry.path(), rel));
            } else if file_type.is_file() {
                let size = entry.metadata()?.len();
                out.push((rel, size));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}
