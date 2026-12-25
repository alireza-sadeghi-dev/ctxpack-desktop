mod rules;

use crate::config::Settings;
use crate::source::Source;
use anyhow::Result;
pub use rules::{is_binary, is_secret};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriState {
    Unchecked,
    Indeterminate,
    Checked,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selection {
    #[serde(default)]
    pub folders: BTreeSet<String>,
    #[serde(default)]
    pub files: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEntry {
    pub rel_path: String,
    pub size: u64,
    pub ignored: bool,
    pub binary: bool,
    pub secret: bool,
    pub large: bool,
}

impl FileEntry {
    pub fn selectable(&self) -> bool {
        !self.binary && !self.large
    }

    pub fn visible(&self, show_ignored: bool) -> bool {
        show_ignored || !self.ignored
    }
}

#[derive(Clone, Debug)]
pub struct Project {
    pub label: String,
    pub source: Source,
    pub selection: Selection,
    pub files: Vec<FileEntry>,
    pub error: Option<String>,
    pub show_ignored: bool,
    pub excluded: Vec<String>,
    pub max_file_bytes: u64,
}

impl Project {
    pub fn new(source: Source, label: String, selection: Selection, settings: &Settings) -> Self {
        let mut project = Self::new_unscanned(source, label, selection, settings);
        project.refresh(settings);
        project
    }

    pub fn new_unscanned(
        source: Source,
        label: String,
        selection: Selection,
        settings: &Settings,
    ) -> Self {
        Self {
            label,
            source,
            selection,
            files: Vec::new(),
            error: None,
            show_ignored: false,
            excluded: settings.excluded_dirs.clone(),
            max_file_bytes: settings.max_file_bytes(),
        }
    }

    pub fn refresh(&mut self, settings: &Settings) {
        self.excluded = settings.excluded_dirs.clone();
        self.max_file_bytes = settings.max_file_bytes();
        match self.compute_files() {
            Ok(files) => {
                self.files = files;
                self.error = None;
            }
            Err(err) => {
                self.files.clear();
                self.error = Some(format!("{err:#}"));
            }
        }
    }

    pub fn compute_files(&self) -> Result<Vec<FileEntry>> {
        rules::compute_files(&self.source, &self.excluded, self.max_file_bytes)
    }

    pub fn set_show_ignored(&mut self, show: bool) {
        self.show_ignored = show;
    }

    pub fn matches_filter(label: &str, rel_path: &str, filter: &str) -> bool {
        let haystack = format!("{label}/{rel_path}").to_lowercase();
        filter
            .split_whitespace()
            .all(|term| haystack.contains(&term.to_lowercase()))
    }

    pub fn entry_selected(&self, entry: &FileEntry) -> bool {
        if entry.secret || entry.ignored {
            self.selection.files.contains(&entry.rel_path)
        } else {
            self.selection.files.contains(&entry.rel_path)
                || self
                    .selection
                    .folders
                    .iter()
                    .any(|folder| path_under(&entry.rel_path, folder))
        }
    }

    pub fn is_file_selected(&self, rel_path: &str) -> bool {
        self.files
            .iter()
            .find(|e| e.rel_path == rel_path)
            .is_some_and(|entry| self.entry_selected(entry))
    }

    fn folder_covered(&self, dir: &str) -> bool {
        self.selection
            .folders
            .iter()
            .any(|folder| path_under(dir, folder))
    }

    fn matching_entries(&self, dir: &str, filter: &str) -> Vec<&FileEntry> {
        self.files
            .iter()
            .filter(|entry| {
                path_under(&entry.rel_path, dir)
                    && entry.selectable()
                    && entry.visible(self.show_ignored)
                    && Self::matches_filter(&self.label, &entry.rel_path, filter)
            })
            .collect()
    }

    pub fn folder_state(&self, dir: &str) -> TriState {
        self.folder_state_filtered(dir, "")
    }

    pub fn folder_state_filtered(&self, dir: &str, filter: &str) -> TriState {
        let entries = self.matching_entries(dir, filter);
        if entries.is_empty() {
            return TriState::Unchecked;
        }
        let selected = entries
            .iter()
            .filter(|entry| self.entry_selected(entry))
            .count();
        if selected == 0 {
            TriState::Unchecked
        } else if selected == entries.len() {
            TriState::Checked
        } else {
            TriState::Indeterminate
        }
    }

    pub fn select_file(&mut self, rel_path: &str, selected: bool) {
        if selected {
            if self
                .files
                .iter()
                .any(|e| e.rel_path == rel_path && e.selectable())
            {
                self.selection.files.insert(rel_path.to_string());
            }
        } else {
            self.clear_file(rel_path);
        }
    }

    fn clear_file(&mut self, rel_path: &str) {
        self.detach_covers(rel_path);
        self.selection.files.remove(rel_path);
    }

    fn detach_covers(&mut self, target: &str) {
        let removed: Vec<String> = self
            .selection
            .folders
            .iter()
            .filter(|folder| path_under(target, folder))
            .cloned()
            .collect();
        for folder in &removed {
            self.selection.folders.remove(folder);
        }
        if removed.is_empty() {
            return;
        }
        let preserve: Vec<String> = self
            .files
            .iter()
            .filter(|entry| {
                entry.selectable()
                    && !entry.secret
                    && !entry.ignored
                    && !path_under(&entry.rel_path, target)
                    && removed
                        .iter()
                        .any(|folder| path_under(&entry.rel_path, folder))
            })
            .map(|entry| entry.rel_path.clone())
            .collect();
        self.selection.files.extend(preserve);
    }

    pub fn select_folder(&mut self, dir: &str) {
        self.select_folder_filtered(dir, "")
    }

    pub fn select_folder_filtered(&mut self, dir: &str, filter: &str) {
        if !filter.trim().is_empty() {
            let paths: Vec<String> = self
                .matching_entries(dir, filter)
                .into_iter()
                .filter(|entry| !entry.secret && !entry.ignored)
                .map(|entry| entry.rel_path.clone())
                .collect();
            self.selection.files.extend(paths);
            return;
        }
        self.selection.folders.insert(dir.to_string());
        let keep: Vec<String> = self
            .selection
            .files
            .iter()
            .filter(|path| {
                !path_under(path, dir)
                    || self
                        .files
                        .iter()
                        .find(|e| &e.rel_path == *path)
                        .is_some_and(|e| e.secret || e.ignored)
            })
            .cloned()
            .collect();
        self.selection.files = keep.into_iter().collect();
    }

    pub fn clear_folder(&mut self, dir: &str) {
        self.detach_covers(dir);
        let folders: BTreeSet<String> = self
            .selection
            .folders
            .iter()
            .filter(|folder| !path_under(folder, dir))
            .cloned()
            .collect();
        self.selection.folders = folders;
        self.selection.files.retain(|path| !path_under(path, dir));
    }

    pub fn toggle_folder(&mut self, dir: &str) {
        self.toggle_folder_filtered(dir, "");
    }

    pub fn toggle_folder_filtered(&mut self, dir: &str, filter: &str) {
        let state = self.folder_state_filtered(dir, filter);
        let clear = state == TriState::Checked
            || (state == TriState::Indeterminate && self.folder_covered(dir));
        if clear {
            self.clear_folder(dir);
        } else {
            self.select_folder_filtered(dir, filter);
        }
    }

    pub fn all_visible(&mut self, filter: &str, select: bool) {
        if select {
            let paths: Vec<String> = self
                .files
                .iter()
                .filter(|entry| {
                    entry.selectable()
                        && !entry.secret
                        && entry.visible(self.show_ignored)
                        && Self::matches_filter(&self.label, &entry.rel_path, filter)
                })
                .map(|entry| entry.rel_path.clone())
                .collect();
            self.selection.files.extend(paths);
            return;
        }
        let clear: BTreeSet<String> = self
            .files
            .iter()
            .filter(|entry| {
                entry.selectable()
                    && entry.visible(self.show_ignored)
                    && Self::matches_filter(&self.label, &entry.rel_path, filter)
            })
            .map(|entry| entry.rel_path.clone())
            .collect();
        if clear.is_empty() {
            return;
        }
        let removed: Vec<String> = self
            .selection
            .folders
            .iter()
            .filter(|folder| clear.iter().any(|path| path_under(path, folder)))
            .cloned()
            .collect();
        for folder in &removed {
            self.selection.folders.remove(folder);
        }
        if !removed.is_empty() {
            let preserve: Vec<String> = self
                .files
                .iter()
                .filter(|entry| {
                    entry.selectable()
                        && !entry.secret
                        && !entry.ignored
                        && !clear.contains(&entry.rel_path)
                        && removed
                            .iter()
                            .any(|folder| path_under(&entry.rel_path, folder))
                })
                .map(|entry| entry.rel_path.clone())
                .collect();
            self.selection.files.extend(preserve);
        }
        self.selection.files.retain(|path| !clear.contains(path));
    }

    pub fn selected_paths(&self) -> Vec<String> {
        self.files
            .iter()
            .filter(|entry| entry.selectable() && self.entry_selected(entry))
            .map(|entry| entry.rel_path.clone())
            .collect()
    }

    pub fn selected_size(&self) -> u64 {
        self.files
            .iter()
            .filter(|entry| entry.selectable() && self.entry_selected(entry))
            .map(|entry| entry.size)
            .sum()
    }

    pub fn visible_files(&self, filter: &str) -> Vec<&FileEntry> {
        self.files
            .iter()
            .filter(|entry| {
                entry.visible(self.show_ignored)
                    && Self::matches_filter(&self.label, &entry.rel_path, filter)
            })
            .collect()
    }
}

fn path_under(path: &str, dir: &str) -> bool {
    dir.is_empty() || path == dir || path.starts_with(&format!("{dir}/"))
}
