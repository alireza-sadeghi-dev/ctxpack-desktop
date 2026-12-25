mod rules;
mod secrets;
mod selection;

use crate::config::Settings;
use crate::source::Source;
use anyhow::Result;
pub use rules::{is_binary, is_secret};
pub use secrets::{has_secret_content, redact_secret_lines};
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
    pub content_secret: bool,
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
    pub sanitize_selection: bool,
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
            sanitize_selection: false,
        }
    }

    pub fn refresh(&mut self, settings: &Settings) {
        self.excluded = settings.excluded_dirs.clone();
        self.max_file_bytes = settings.max_file_bytes();
        match self.compute_files() {
            Ok(files) => {
                self.files = files;
                self.error = None;
                self.sanitize_after_scan();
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
