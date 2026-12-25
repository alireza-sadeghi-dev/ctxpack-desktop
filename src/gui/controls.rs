use super::{Gui, jobs};
use ctxpack::project::Selection;
use ctxpack::workspace::Workspace;
use std::collections::BTreeSet;

impl Gui {
    pub(super) fn filter_changed(&self, text: String) {
        {
            let mut st = self.state.borrow_mut();
            st.workspace.set_filter(text);
        }
        self.validate_focus();
        self.sync_view();
    }

    pub(super) fn all_requested(&self, select: bool) {
        {
            let mut st = self.state.borrow_mut();
            let filter = st.workspace.filter.clone();
            for root in &mut st.workspace.roots {
                root.all_visible(&filter, select);
            }
        }
        self.persist();
        self.sync_view();
    }

    pub(super) fn show_ignored_changed(&self, show: bool) {
        {
            let mut st = self.state.borrow_mut();
            st.workspace.set_show_ignored(show);
        }
        self.validate_focus();
        self.sync_view();
    }

    pub(super) fn git_requested(&self) {
        let (generation, sources) = {
            let mut st = self.state.borrow_mut();
            st.git_gen = st.git_gen.wrapping_add(1);
            let sources = st
                .workspace
                .roots
                .iter()
                .map(|root| root.source.clone())
                .collect::<Vec<_>>();
            (st.git_gen, sources)
        };
        if sources.is_empty() {
            return;
        }
        jobs::spawn_git(self.bus.clone(), self.window.clone(), sources, generation);
    }

    pub(super) fn handle_git_done(
        &self,
        generation: u64,
        results: Vec<Result<Vec<String>, String>>,
    ) {
        let mut skipped = Vec::new();
        let mut unexpected = false;
        let mut changed_total = 0usize;
        {
            let mut st = self.state.borrow_mut();
            if generation != st.git_gen || results.len() != st.workspace.roots.len() {
                return;
            }
            for (root, result) in st.workspace.roots.iter_mut().zip(results) {
                match result {
                    Ok(paths) => {
                        let changed: BTreeSet<String> = paths.into_iter().collect();
                        let files: BTreeSet<String> = root
                            .files
                            .iter()
                            .filter(|entry| {
                                changed.contains(&entry.rel_path)
                                    && entry.selectable()
                                    && !entry.secret
                                    && !entry.ignored
                                    && entry.visible(root.show_ignored)
                            })
                            .map(|entry| entry.rel_path.clone())
                            .collect();
                        changed_total += files.len();
                        root.selection = Selection {
                            folders: BTreeSet::new(),
                            files,
                        };
                    }
                    Err(error) => {
                        if !error.contains("not a git repository") {
                            unexpected = true;
                        }
                        skipped.push(format!("{} ({})", root.label, error));
                    }
                }
            }
            let mut message = format!("Selected {changed_total} changed file(s)");
            if !skipped.is_empty() {
                message.push_str("; skipped: ");
                message.push_str(&skipped.join(", "));
            }
            st.status = message;
            st.status_error = unexpected;
        }
        self.persist();
        self.sync_view();
    }

    pub(super) fn clear_workspace(&self) {
        {
            let mut st = self.state.borrow_mut();
            let settings = st.workspace.settings.clone();
            st.workspace = Workspace::new(settings);
            st.expansion.clear();
            st.focus = None;
            st.preview_gen = st.preview_gen.wrapping_add(1);
            st.scan_gen = st.scan_gen.wrapping_add(1);
            st.git_gen = st.git_gen.wrapping_add(1);
            st.preset_gen = st.preset_gen.wrapping_add(1);
            st.scan_pending = false;
            st.status.clear();
            st.status_error = false;
            st.scan_had_errors = false;
            st.selected_preset = None;
        }
        if let Some(window) = self.window.upgrade() {
            window.set_task("".into());
            window.set_format_index(0);
            window.set_filter_text("".into());
            window.set_show_ignored(false);
            window.set_preview_title("".into());
            window.set_preview_text("".into());
            window.set_preset_index(-1);
        }
        self.persist();
        self.sync_view();
    }

    pub(super) fn move_focus(&self, delta: i32) {
        let next = {
            let st = self.state.borrow();
            let len = st.visible.len();
            if len == 0 {
                return;
            }
            let current = st.focus.as_ref().and_then(|(root_index, path)| {
                st.visible
                    .iter()
                    .position(|row| row.root_index == *root_index && &row.path == path)
            });
            match current {
                Some(index) => {
                    (index as isize + delta as isize).clamp(0, len as isize - 1) as usize
                }
                None if delta >= 0 => 0,
                None => len - 1,
            }
        };
        self.focus_row(next as i32);
    }

    pub(super) fn expand_focused(&self, direction: i32) {
        let row = {
            let st = self.state.borrow();
            let Some((root_index, path)) = st.focus.as_ref() else {
                return;
            };
            let Some(row) = st
                .visible
                .iter()
                .find(|row| row.root_index == *root_index && &row.path == path)
            else {
                return;
            };
            if !row.is_dir || !row.expandable {
                return;
            }
            row.clone()
        };
        {
            let mut st = self.state.borrow_mut();
            if direction > 0 {
                st.expansion.expand(row.root_index, &row.path);
            } else {
                st.expansion.collapse(row.root_index, &row.path);
            }
        }
        self.validate_focus();
        self.sync_view();
    }

    pub(super) fn toggle_focused(&self) {
        let index = {
            let st = self.state.borrow();
            let Some((root_index, path)) = st.focus.as_ref() else {
                return;
            };
            st.visible
                .iter()
                .position(|row| row.root_index == *root_index && &row.path == path)
        };
        if let Some(index) = index {
            self.toggle_row(index as i32);
        }
    }

    pub(super) fn delete_focused(&self) {
        let root_index = {
            let st = self.state.borrow();
            let Some((root_index, path)) = st.focus.as_ref() else {
                return;
            };
            st.visible
                .iter()
                .find(|row| row.root_index == *root_index && &row.path == path)
                .filter(|row| row.is_root)
                .map(|row| row.root_index)
        };
        if let Some(index) = root_index {
            self.remove_root(index as i32);
        }
    }

    pub(super) fn recent_selected(&self, path: String) {
        self.add_path(path);
    }
}
