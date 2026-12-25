use super::Workspace;
use crate::pack::estimate_tokens;
use crate::project::{FileEntry, Project, TriState};
use crate::sort::compare_names;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeRow {
    pub root_index: usize,
    pub depth: usize,
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub is_root: bool,
    pub expanded: bool,
    pub expandable: bool,
    pub check: TriState,
    pub tokens: u64,
    pub size: u64,
    pub ignored: bool,
    pub binary: bool,
    pub secret: bool,
    pub large: bool,
    pub error: Option<String>,
}

#[derive(Default)]
struct Branch {
    children: HashMap<String, Branch>,
    file: Option<FileLeaf>,
}

#[derive(Clone, Copy)]
struct FileLeaf {
    size: u64,
    check: TriState,
    ignored: bool,
    binary: bool,
    secret: bool,
    large: bool,
}

#[derive(Clone, Copy, Default)]
struct FolderCounts {
    total: usize,
    selected: usize,
}

impl FolderCounts {
    fn add(&mut self, selected: bool) {
        self.total += 1;
        if selected {
            self.selected += 1;
        }
    }

    fn state(self) -> TriState {
        if self.total == 0 || self.selected == 0 {
            TriState::Unchecked
        } else if self.selected == self.total {
            TriState::Checked
        } else {
            TriState::Indeterminate
        }
    }
}

impl Workspace {
    pub fn rows(&self, filter: &str) -> Vec<TreeRow> {
        let mut rows = Vec::new();
        for (root_index, root) in self.roots.iter().enumerate() {
            let matching: Vec<(&FileEntry, bool)> = root
                .files
                .iter()
                .filter(|entry| {
                    entry.visible(root.show_ignored)
                        && Project::matches_filter(&root.label, &entry.rel_path, filter)
                })
                .map(|entry| (entry, root.entry_selected(entry)))
                .collect();
            if !filter.trim().is_empty() && matching.is_empty() && root.error.is_none() {
                continue;
            }
            let mut counts: HashMap<&str, FolderCounts> = HashMap::new();
            for (entry, selected) in &matching {
                if !entry.selectable() {
                    continue;
                }
                counts.entry("").or_default().add(*selected);
                let mut start = 0usize;
                while let Some(rel) = entry.rel_path[start..].find('/') {
                    let slash = start + rel;
                    counts
                        .entry(&entry.rel_path[..slash])
                        .or_default()
                        .add(*selected);
                    start = slash + 1;
                }
            }
            let root_size: u64 = matching.iter().map(|(entry, _)| entry.size).sum();
            let root_expandable = !matching.is_empty();
            let root_state = counts.get("").copied().unwrap_or_default().state();
            rows.push(TreeRow {
                root_index,
                depth: 0,
                name: root.label.clone(),
                path: String::new(),
                is_dir: true,
                is_root: true,
                expanded: true,
                expandable: root_expandable,
                check: root_state,
                tokens: estimate_tokens(root_size),
                size: root_size,
                ignored: false,
                binary: false,
                secret: false,
                large: false,
                error: root.error.clone(),
            });
            if root.error.is_some() {
                continue;
            }
            let mut tree: HashMap<String, Branch> = HashMap::new();
            for (entry, selected) in matching {
                let leaf = FileLeaf {
                    size: entry.size,
                    check: if selected {
                        TriState::Checked
                    } else {
                        TriState::Unchecked
                    },
                    ignored: entry.ignored,
                    binary: entry.binary,
                    secret: entry.secret,
                    large: entry.large,
                };
                insert_branch(&mut tree, &entry.rel_path, leaf);
            }
            render_branches(&tree, root_index, 1, "", &counts, &mut rows);
        }
        rows
    }
}

fn insert_branch(tree: &mut HashMap<String, Branch>, rel_path: &str, leaf: FileLeaf) {
    let parts: Vec<&str> = rel_path.split('/').filter(|p| !p.is_empty()).collect();
    insert_parts(tree, &parts, leaf);
}

fn insert_parts(tree: &mut HashMap<String, Branch>, parts: &[&str], leaf: FileLeaf) {
    let Some((first, rest)) = parts.split_first() else {
        return;
    };
    let branch = tree.entry((*first).to_string()).or_default();
    if rest.is_empty() {
        branch.file = Some(leaf);
    } else {
        insert_parts(&mut branch.children, rest, leaf);
    }
}

fn render_branches(
    tree: &HashMap<String, Branch>,
    root_index: usize,
    depth: usize,
    parent: &str,
    counts: &HashMap<&str, FolderCounts>,
    rows: &mut Vec<TreeRow>,
) {
    let mut names: Vec<&String> = tree.keys().collect();
    names.sort_by(|a, b| compare_names(a, b));
    for name in &names {
        let branch = &tree[*name];
        if branch.children.is_empty() {
            continue;
        }
        let rel = if parent.is_empty() {
            name.to_string()
        } else {
            format!("{parent}/{name}")
        };
        let size = branch_size(branch);
        rows.push(TreeRow {
            root_index,
            depth,
            name: (*name).clone(),
            path: rel.clone(),
            is_dir: true,
            is_root: false,
            expanded: true,
            expandable: true,
            check: counts
                .get(rel.as_str())
                .copied()
                .unwrap_or_default()
                .state(),
            tokens: estimate_tokens(size),
            size,
            ignored: false,
            binary: false,
            secret: false,
            large: false,
            error: None,
        });
        render_branches(&branch.children, root_index, depth + 1, &rel, counts, rows);
    }
    for name in names {
        let branch = &tree[name];
        let Some(leaf) = branch.file else {
            continue;
        };
        let rel = if parent.is_empty() {
            (*name).clone()
        } else {
            format!("{parent}/{name}")
        };
        rows.push(TreeRow {
            root_index,
            depth,
            name: (*name).clone(),
            path: rel,
            is_dir: false,
            is_root: false,
            expanded: false,
            expandable: false,
            check: leaf.check,
            tokens: estimate_tokens(leaf.size),
            size: leaf.size,
            ignored: leaf.ignored,
            binary: leaf.binary,
            secret: leaf.secret,
            large: leaf.large,
            error: None,
        });
    }
}

fn branch_size(branch: &Branch) -> u64 {
    let own = branch.file.map(|leaf| leaf.size).unwrap_or(0);
    own + branch.children.values().map(branch_size).sum::<u64>()
}
