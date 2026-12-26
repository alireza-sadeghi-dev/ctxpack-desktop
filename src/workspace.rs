mod tree;

use crate::config::{SavedRoot, SavedWorkspace, Settings};
use crate::pack::{Format, estimate_tokens};
use crate::project::{FileEntry, Project, Selection};
use crate::source::{ParsedPath, Source, SourceKind};
use anyhow::{Result, bail};
use std::collections::BTreeSet;
use std::path::Path;
pub use tree::TreeRow;

#[derive(Clone, Debug)]
pub struct Workspace {
    pub roots: Vec<Project>,
    pub task: String,
    pub format: Format,
    pub settings: Settings,
    pub filter: String,
}

impl Workspace {
    pub fn new(settings: Settings) -> Self {
        Self {
            roots: Vec::new(),
            task: String::new(),
            format: Format::Markdown,
            settings,
            filter: String::new(),
        }
    }

    pub fn add_root(&mut self, parsed: &ParsedPath) -> Result<usize> {
        self.add_root_with(parsed, None, Selection::default())
    }

    pub fn add_root_with(
        &mut self,
        parsed: &ParsedPath,
        stored_label: Option<String>,
        selection: Selection,
    ) -> Result<usize> {
        let (source, label) = self.prepare_root(parsed, stored_label)?;
        let project = Project::new(source, label, selection, &self.settings);
        self.roots.push(project);
        Ok(self.roots.len().saturating_sub(1))
    }

    pub fn add_root_deferred(
        &mut self,
        parsed: &ParsedPath,
        stored_label: Option<String>,
        selection: Selection,
    ) -> Result<usize> {
        let (source, label) = self.prepare_root(parsed, stored_label)?;
        let project = Project::new_unscanned(source, label, selection, &self.settings);
        self.roots.push(project);
        Ok(self.roots.len().saturating_sub(1))
    }

    pub fn add_restored_root(
        &mut self,
        parsed: &ParsedPath,
        stored_label: Option<String>,
        selection: Selection,
    ) -> Result<usize> {
        let index = self.add_root_with(parsed, stored_label, selection)?;
        if let Some(root) = self.roots.get_mut(index) {
            if root.error.is_some() {
                root.sanitize_selection = true;
            } else {
                root.sanitize_restored_selection();
                root.sanitize_selection = false;
            }
        }
        Ok(index)
    }

    pub fn add_restored_root_deferred(
        &mut self,
        parsed: &ParsedPath,
        stored_label: Option<String>,
        selection: Selection,
    ) -> Result<usize> {
        let index = self.add_root_deferred(parsed, stored_label, selection)?;
        if let Some(root) = self.roots.get_mut(index) {
            root.sanitize_selection = true;
        }
        Ok(index)
    }

    fn prepare_root(
        &self,
        parsed: &ParsedPath,
        stored_label: Option<String>,
    ) -> Result<(Source, String)> {
        let source = Source::from_parsed(parsed);
        for existing in &self.roots {
            if sources_overlap(&existing.source, &source) {
                bail!(
                    "folder overlaps existing root \"{}\" ({})",
                    existing.label,
                    existing.source.root
                );
            }
        }
        let label = match stored_label {
            Some(label) if !label.is_empty() => label,
            _ => {
                let (name, parent) = label_parts(&source);
                let existing: BTreeSet<String> =
                    self.roots.iter().map(|r| r.label.clone()).collect();
                unique_label(&name, &parent, &existing)
            }
        };
        Ok((source, label))
    }

    pub fn remove_root(&mut self, index: usize) -> Option<Project> {
        if index < self.roots.len() {
            Some(self.roots.remove(index))
        } else {
            None
        }
    }

    pub fn refresh_all(&mut self) {
        for root in &mut self.roots {
            root.excluded = self.settings.excluded_dirs.clone();
            root.max_file_bytes = self.settings.max_file_bytes();
        }
        let results: Vec<Result<Vec<FileEntry>, String>> = std::thread::scope(|scope| {
            let handles: Vec<_> = self
                .roots
                .iter()
                .map(|root| scope.spawn(|| root.compute_files().map_err(|e| format!("{e:#}"))))
                .collect();
            handles
                .into_iter()
                .map(|handle| {
                    handle
                        .join()
                        .unwrap_or_else(|_| Err("scan failed".to_string()))
                })
                .collect()
        });
        for (root, outcome) in self.roots.iter_mut().zip(results) {
            match outcome {
                Ok(files) => {
                    root.files = files;
                    root.error = None;
                    root.sanitize_after_scan();
                }
                Err(error) => {
                    root.files.clear();
                    root.error = Some(error);
                }
            }
        }
    }

    pub fn set_show_ignored(&mut self, show: bool) {
        for root in &mut self.roots {
            root.set_show_ignored(show);
        }
    }

    pub fn set_filter(&mut self, filter: impl Into<String>) {
        self.filter = filter.into();
    }

    pub fn selected_size(&self) -> u64 {
        self.roots.iter().map(|r| r.selected_size()).sum()
    }

    pub fn token_estimate(&self) -> u64 {
        estimate_tokens(self.selected_size())
    }

    pub fn to_saved(&self) -> SavedWorkspace {
        self.to_saved_with(true)
    }

    pub fn to_saved_preserving_selection(&self) -> SavedWorkspace {
        self.to_saved_with(false)
    }

    fn to_saved_with(&self, sanitize: bool) -> SavedWorkspace {
        let roots = self
            .roots
            .iter()
            .map(|root| {
                let (path, distro) = match &root.source.kind {
                    SourceKind::Local => (root.source.root.clone(), None),
                    SourceKind::Wsl { distro } => (root.source.root.clone(), Some(distro.clone())),
                };
                let mut selection = root.selection.clone();
                if sanitize {
                    selection.files.retain(|path| {
                        root.files
                            .iter()
                            .find(|entry| entry.rel_path == *path)
                            .is_some_and(|entry| {
                                entry.selectable() && !entry.secret && !entry.ignored
                            })
                    });
                }
                SavedRoot {
                    path,
                    distro,
                    label: root.label.clone(),
                    selection,
                }
            })
            .collect();
        SavedWorkspace {
            roots,
            task: self.task.clone(),
            format: self.format,
        }
    }

    pub fn from_saved(saved: &SavedWorkspace, settings: Settings) -> Self {
        Self::from_saved_checked(saved, settings).0
    }

    pub fn from_saved_checked(saved: &SavedWorkspace, settings: Settings) -> (Self, Vec<String>) {
        let mut workspace = Self::new(settings);
        workspace.task = saved.task.clone();
        workspace.format = saved.format;
        let mut stripped = Vec::new();
        for root in &saved.roots {
            let parsed = match &root.distro {
                Some(distro) => ParsedPath::Wsl {
                    distro: distro.clone(),
                    path: root.path.clone(),
                },
                None => ParsedPath::Local(root.path.clone()),
            };
            if let Ok(index) =
                workspace.add_root_with(&parsed, Some(root.label.clone()), root.selection.clone())
                && let Some(restored) = workspace.roots.get_mut(index)
            {
                if restored.error.is_some() {
                    restored.sanitize_selection = true;
                } else {
                    for path in restored.sanitize_restored_selection() {
                        stripped.push(format!("{}/{}", root.label, path));
                    }
                }
            }
        }
        (workspace, stripped)
    }
}

fn label_parts(source: &Source) -> (String, String) {
    match &source.kind {
        SourceKind::Local => {
            let path = Path::new(&source.root);
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("root")
                .to_string();
            let parent = path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            (name, parent)
        }
        SourceKind::Wsl { .. } => {
            let trimmed = source.root.trim_end_matches('/');
            let parts: Vec<&str> = trimmed.split('/').filter(|part| !part.is_empty()).collect();
            let name = parts.last().copied().unwrap_or("root").to_string();
            let parent = if parts.len() >= 2 {
                parts
                    .get(parts.len() - 2)
                    .copied()
                    .unwrap_or("")
                    .to_string()
            } else {
                String::new()
            };
            (name, parent)
        }
    }
}

fn unique_label(name: &str, parent: &str, existing: &BTreeSet<String>) -> String {
    let base = if name.is_empty() {
        "root".to_string()
    } else {
        name.to_string()
    };
    if !existing.contains(&base) {
        return base;
    }
    let parent_base = if parent.is_empty() {
        base
    } else {
        format!("{parent}-{base}")
    };
    if !existing.contains(&parent_base) {
        return parent_base;
    }
    let mut index = 2u32;
    loop {
        let candidate = format!("{parent_base}-{index}");
        if !existing.contains(&candidate) {
            return candidate;
        }
        index = index.saturating_add(1);
    }
}

fn path_components(path: &str) -> Vec<String> {
    path.replace('\\', "/")
        .split('/')
        .filter(|part| !part.is_empty())
        .map(|part| part.to_string())
        .collect()
}

fn components_overlap(a: &[String], b: &[String]) -> bool {
    let shorter = a.len().min(b.len());
    a.iter().take(shorter).eq(b.iter().take(shorter))
}

fn sources_overlap(a: &Source, b: &Source) -> bool {
    match (&a.kind, &b.kind) {
        (SourceKind::Local, SourceKind::Local) => {
            let ac = path_components(&a.root);
            let bc = path_components(&b.root);
            components_overlap(&ac, &bc)
        }
        (SourceKind::Wsl { distro: da }, SourceKind::Wsl { distro: db }) => {
            da == db && components_overlap(&path_components(&a.root), &path_components(&b.root))
        }
        _ => false,
    }
}
