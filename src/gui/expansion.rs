use ctxpack::workspace::{TreeRow, Workspace};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Expansion {
    expanded: BTreeSet<(usize, String)>,
}

impl Expansion {
    pub(super) fn add_roots(&mut self, count: usize) {
        for index in 0..count {
            self.expanded.insert((index, String::new()));
        }
    }

    pub(super) fn add_root(&mut self, index: usize) {
        self.expanded.insert((index, String::new()));
    }

    pub(super) fn clear(&mut self) {
        self.expanded.clear();
    }

    pub(super) fn remove_root(&mut self, index: usize) {
        let old = std::mem::take(&mut self.expanded);
        for (root_index, path) in old {
            if root_index == index {
                continue;
            }
            let mapped = if root_index > index {
                root_index - 1
            } else {
                root_index
            };
            self.expanded.insert((mapped, path));
        }
    }

    pub(super) fn expand(&mut self, root_index: usize, path: &str) {
        self.expanded.insert((root_index, path.to_string()));
    }

    pub(super) fn collapse(&mut self, root_index: usize, path: &str) {
        self.expanded.remove(&(root_index, path.to_string()));
    }

    pub(super) fn toggle(&mut self, root_index: usize, path: &str) {
        let key = (root_index, path.to_string());
        if !self.expanded.remove(&key) {
            self.expanded.insert(key);
        }
    }

    fn is_expanded(&self, root_index: usize, path: &str) -> bool {
        self.expanded.contains(&(root_index, path.to_string()))
    }

    fn is_hidden(&self, row: &TreeRow) -> bool {
        if row.is_root {
            return false;
        }
        if !self.is_expanded(row.root_index, "") {
            return true;
        }
        let mut start = 0usize;
        while let Some(pos) = row.path[start..].find('/') {
            let prefix = &row.path[..start + pos];
            if !self.is_expanded(row.root_index, prefix) {
                return true;
            }
            start += pos + 1;
        }
        false
    }

    pub(super) fn visible_rows(&self, workspace: &Workspace) -> Vec<TreeRow> {
        let filtering = !workspace.filter.trim().is_empty();
        workspace
            .rows(&workspace.filter)
            .into_iter()
            .filter(|row| filtering || !self.is_hidden(row))
            .collect()
    }

    pub(super) fn row_expanded(&self, row: &TreeRow, filtering: bool) -> bool {
        row.is_dir && (filtering || self.is_expanded(row.root_index, &row.path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctxpack::config::Settings;
    use ctxpack::source::ParsedPath;
    use std::fs;
    use tempfile::tempdir;

    fn sample_workspace() -> (tempfile::TempDir, Workspace) {
        let tmp = tempdir().unwrap();
        let root = tmp.path();
        for (rel, content) in [
            ("src/sub/deep.rs", "deep"),
            ("src/lib.rs", "lib"),
            ("top.rs", "top"),
        ] {
            let path = root.join(rel);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).unwrap();
            }
            fs::write(path, content).unwrap();
        }
        let mut workspace = Workspace::new(Settings::default());
        workspace
            .add_root(&ParsedPath::Local(root.to_string_lossy().into_owned()))
            .unwrap();
        (tmp, workspace)
    }

    fn visible(expansion: &Expansion, workspace: &Workspace) -> Vec<String> {
        expansion
            .visible_rows(workspace)
            .into_iter()
            .filter(|row| !row.is_root)
            .map(|row| row.path)
            .collect()
    }

    #[test]
    fn roots_start_open_with_subfolders_collapsed_and_toggle_one_level() {
        let (_tmp, workspace) = sample_workspace();
        let mut expansion = Expansion::default();
        expansion.add_roots(workspace.roots.len());
        assert_eq!(visible(&expansion, &workspace), vec!["src", "top.rs"]);

        expansion.toggle(0, "src");
        assert_eq!(
            visible(&expansion, &workspace),
            vec!["src", "src/sub", "src/lib.rs", "top.rs"]
        );

        expansion.toggle(0, "src/sub");
        assert_eq!(
            visible(&expansion, &workspace),
            vec!["src", "src/sub", "src/sub/deep.rs", "src/lib.rs", "top.rs",]
        );

        expansion.toggle(0, "src");
        assert_eq!(visible(&expansion, &workspace), vec!["src", "top.rs"]);
        expansion.toggle(0, "src");
        assert_eq!(
            visible(&expansion, &workspace),
            vec!["src", "src/sub", "src/sub/deep.rs", "src/lib.rs", "top.rs",]
        );

        expansion.collapse(0, "src/sub");
        assert_eq!(
            visible(&expansion, &workspace),
            vec!["src", "src/sub", "src/lib.rs", "top.rs"]
        );
        expansion.expand(0, "src/sub");
        assert!(
            visible(&expansion, &workspace)
                .iter()
                .any(|path| path == "src/sub/deep.rs")
        );
    }

    #[test]
    fn filter_shows_matches_and_clearing_restores_expansion() {
        let (_tmp, mut workspace) = sample_workspace();
        let mut expansion = Expansion::default();
        expansion.add_roots(workspace.roots.len());
        assert_eq!(visible(&expansion, &workspace), vec!["src", "top.rs"]);

        workspace.set_filter("deep");
        assert_eq!(
            visible(&expansion, &workspace),
            vec!["src", "src/sub", "src/sub/deep.rs"]
        );
        workspace.set_filter("");
        assert_eq!(visible(&expansion, &workspace), vec!["src", "top.rs"]);

        expansion.expand(0, "src");
        expansion.expand(0, "src/sub");
        workspace.set_filter("deep");
        workspace.set_filter("");
        assert!(
            visible(&expansion, &workspace)
                .iter()
                .any(|path| path == "src/sub/deep.rs")
        );
    }

    #[test]
    fn removing_a_root_shifts_expansion_state() {
        let mut expansion = Expansion::default();
        expansion.add_roots(2);
        expansion.expand(1, "src");
        expansion.expand(1, "src/sub");
        expansion.remove_root(0);
        assert!(expansion.is_expanded(0, "src"));
        assert!(expansion.is_expanded(0, "src/sub"));
        assert!(!expansion.is_expanded(1, "src"));
    }
}
