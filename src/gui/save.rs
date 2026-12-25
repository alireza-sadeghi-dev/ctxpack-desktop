use ctxpack::pack::pack_workspace;
use ctxpack::workspace::Workspace;
use std::path::Path;

pub(super) struct SaveOutcome {
    pub path: String,
    pub file_count: usize,
    pub issues: Vec<String>,
}

pub(super) fn save_workspace_to(workspace: &Workspace, path: &Path) -> Result<SaveOutcome, String> {
    let file_count: usize = workspace
        .roots
        .iter()
        .map(|root| root.selected_paths().len())
        .sum();
    let packed = pack_workspace(workspace, workspace.format);
    std::fs::write(path, packed.text.as_bytes())
        .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    Ok(SaveOutcome {
        path: path.display().to_string(),
        file_count,
        issues: packed.issues,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctxpack::config::Settings;
    use ctxpack::source::ParsedPath;
    use std::fs;

    #[test]
    fn save_writes_fresh_pack_and_reports_issues() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("alpha");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("main.rs"), "old\n").unwrap();
        fs::write(root.join("note.txt"), "ok\n").unwrap();
        let mut workspace = Workspace::new(Settings::default());
        workspace
            .add_root(&ParsedPath::Local(root.to_string_lossy().into_owned()))
            .unwrap();
        workspace.roots[0].select_folder("");
        fs::write(root.join("main.rs"), "fresh\n").unwrap();
        fs::write(root.join("note.txt"), [0, 255, 0]).unwrap();
        let output = tmp.path().join("out.md");
        let outcome = save_workspace_to(&workspace, &output).unwrap();
        assert_eq!(outcome.file_count, 2);
        assert!(
            outcome
                .issues
                .iter()
                .any(|issue| issue.contains("note.txt"))
        );
        let saved = fs::read_to_string(&output).unwrap();
        assert!(saved.contains("fresh"));
        assert!(!saved.contains("old"));
        assert!(!saved.contains("note.txt"));
        assert_eq!(outcome.path, output.display().to_string());
    }

    #[test]
    fn save_reports_write_errors() {
        let workspace = Workspace::new(Settings::default());
        let missing = Path::new("/nonexistent-dir-ctxpack/out.md");
        let error = save_workspace_to(&workspace, missing).err().unwrap();
        assert!(error.starts_with("cannot write"));
    }
}
