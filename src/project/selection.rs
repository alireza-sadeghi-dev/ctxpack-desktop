use super::{Project, TriState};
use std::collections::BTreeSet;

impl Project {
    pub fn entry_selected(&self, entry: &super::FileEntry) -> bool {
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

    fn matching_entries(&self, dir: &str, filter: &str) -> Vec<&super::FileEntry> {
        self.files
            .iter()
            .filter(|entry| {
                path_under(&entry.rel_path, dir)
                    && entry.selectable()
                    && !entry.ignored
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
                        && !entry.ignored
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

    pub fn sanitize_restored_selection(&mut self) -> Vec<String> {
        if self.error.is_some() {
            return Vec::new();
        }
        let mut removed = Vec::new();
        let keep: BTreeSet<String> = self
            .selection
            .files
            .iter()
            .filter(|path| {
                let valid = self
                    .files
                    .iter()
                    .find(|entry| entry.rel_path == path.as_str())
                    .is_some_and(|entry| entry.selectable() && !entry.secret && !entry.ignored);
                if !valid {
                    removed.push((*path).clone());
                }
                valid
            })
            .cloned()
            .collect();
        self.selection.files = keep;
        removed
    }

    pub fn sanitize_after_scan(&mut self) {
        if self.sanitize_selection {
            self.sanitize_selection = false;
            self.sanitize_restored_selection();
        }
    }
}

fn path_under(path: &str, dir: &str) -> bool {
    dir.is_empty() || path == dir || path.starts_with(&format!("{dir}/"))
}
