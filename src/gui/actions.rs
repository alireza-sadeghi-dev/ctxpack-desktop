use super::{Gui, jobs, state};
use ctxpack::pack::Format;
use ctxpack::project::Selection;
use ctxpack::source::ParsedPath;
use std::sync::atomic::Ordering;

impl Gui {
    pub(super) fn add_paths(&self, raw_paths: Vec<String>) {
        let raw_paths: Vec<String> = raw_paths
            .into_iter()
            .map(|path| path.trim().to_string())
            .filter(|path| !path.is_empty())
            .collect();
        if raw_paths.is_empty() {
            return;
        }
        let selected_distro = self.state.borrow().selected_distro.clone();
        jobs::spawn_parse_paths(
            self.bus.clone(),
            self.window.clone(),
            raw_paths,
            selected_distro,
        );
    }

    pub(super) fn add_path(&self, text: String) {
        self.add_paths(vec![text]);
    }

    pub(super) fn add_folders(&self) {
        let selected_distro = self.state.borrow().selected_distro.clone();
        jobs::spawn_pick_folders(self.bus.clone(), self.window.clone(), selected_distro);
    }

    pub(super) fn add_parsed(&self, results: Vec<Result<ParsedPath, String>>) {
        let mut added = 0usize;
        let mut issues = Vec::new();
        {
            let mut st = self.state.borrow_mut();
            for result in results {
                match result {
                    Ok(parsed) => {
                        match st
                            .workspace
                            .add_root_deferred(&parsed, None, Selection::default())
                        {
                            Ok(index) => {
                                added += 1;
                                let recent = st
                                    .workspace
                                    .roots
                                    .get(index)
                                    .map(|root| root.source.display_path());
                                if let Some(recent) = recent {
                                    st.config.add_recent(recent);
                                }
                            }
                            Err(error) => issues.push(format!("{error:#}")),
                        }
                    }
                    Err(message) => issues.push(message),
                }
            }
            if added > 0 {
                st.git_gen = st.git_gen.wrapping_add(1);
            }
            if !issues.is_empty() {
                st.status = issues.join("; ");
                st.status_error = true;
            } else if added > 0 {
                st.status = format!("Added {added} folder(s)");
                st.status_error = false;
            }
        }
        if added > 0 {
            self.sync_lists();
            self.persist();
            self.start_scan();
        } else if !issues.is_empty() {
            self.sync_view();
        }
    }

    pub(super) fn remove_root(&self, index: i32) {
        let Ok(index) = usize::try_from(index) else {
            return;
        };
        let (pending, focus_removed, title) = {
            let mut st = self.state.borrow_mut();
            if st.workspace.remove_root(index).is_none() {
                return;
            }
            st.git_gen = st.git_gen.wrapping_add(1);
            let old_collapsed = std::mem::take(&mut st.collapsed);
            for (root_index, path) in old_collapsed {
                if root_index == index {
                    continue;
                }
                let mapped = if root_index > index {
                    root_index - 1
                } else {
                    root_index
                };
                st.collapsed.insert((mapped, path));
            }
            let mut focus_removed = false;
            let mut title = None;
            if let Some((root_index, path)) = st.focus.take() {
                if root_index == index {
                    st.preview_gen = st.preview_gen.wrapping_add(1);
                    focus_removed = true;
                } else {
                    let mapped = if root_index > index {
                        root_index - 1
                    } else {
                        root_index
                    };
                    st.focus = Some((mapped, path.clone()));
                    title = Some(match st.workspace.roots.get(mapped) {
                        Some(root)
                            if st.workspace.roots.len() > 1
                                && root.files.iter().any(|entry| entry.rel_path == path) =>
                        {
                            format!("{}/{}", root.label, path)
                        }
                        Some(root) if root.files.iter().any(|entry| entry.rel_path == path) => path,
                        _ => String::new(),
                    });
                }
            }
            (st.scan_pending, focus_removed, title)
        };
        if focus_removed && let Some(window) = self.window.upgrade() {
            window.set_preview_title("".into());
            window.set_preview_text("".into());
        } else if let Some(title) = title
            && let Some(window) = self.window.upgrade()
        {
            window.set_preview_title(title.into());
        }
        self.persist();
        if pending {
            self.start_scan();
        } else {
            self.sync_view();
        }
    }

    pub(super) fn toggle_row(&self, index: i32) {
        let Ok(index) = usize::try_from(index) else {
            return;
        };
        let row = {
            let st = self.state.borrow();
            match st.visible.get(index) {
                Some(row) => row.clone(),
                None => return,
            }
        };
        if row.is_dir {
            if !row.expandable {
                return;
            }
        } else if row.binary || row.large {
            return;
        }
        {
            let mut st = self.state.borrow_mut();
            let filter = st.workspace.filter.clone();
            let Some(root) = st.workspace.roots.get_mut(row.root_index) else {
                return;
            };
            if row.is_dir {
                root.toggle_folder_filtered(&row.path, &filter);
            } else if root.is_file_selected(&row.path) {
                root.select_file(&row.path, false);
            } else {
                root.select_file(&row.path, true);
            }
        }
        self.persist();
        self.sync_view();
    }

    pub(super) fn toggle_expand(&self, index: i32) {
        let Ok(index) = usize::try_from(index) else {
            return;
        };
        let row = {
            let st = self.state.borrow();
            match st.visible.get(index) {
                Some(row) => row.clone(),
                None => return,
            }
        };
        if !row.is_dir || !row.expandable {
            return;
        }
        {
            let mut st = self.state.borrow_mut();
            let key = (row.root_index, row.path);
            if !st.collapsed.remove(&key) {
                st.collapsed.insert(key);
            }
        }
        self.validate_focus();
        self.sync_view();
    }

    pub(super) fn focus_row(&self, index: i32) {
        let Ok(index) = usize::try_from(index) else {
            return;
        };
        let row = {
            let st = self.state.borrow();
            match st.visible.get(index) {
                Some(row) => row.clone(),
                None => return,
            }
        };
        let focus = (row.root_index, row.path.clone());
        let mut preview_job = None;
        let mut title = String::new();
        {
            let mut st = self.state.borrow_mut();
            st.focus = Some(focus.clone());
            st.preview_gen = st.preview_gen.wrapping_add(1);
            let generation = st.preview_gen;
            if !row.is_dir
                && let Some(root) = st.workspace.roots.get(row.root_index)
            {
                title = if st.workspace.roots.len() > 1 {
                    format!("{}/{}", root.label, row.path)
                } else {
                    row.path.clone()
                };
                preview_job = Some((root.source.clone(), row.path.clone(), generation));
            }
        }
        if let Some(window) = self.window.upgrade() {
            window.set_preview_title(title.into());
            if preview_job.is_some() {
                window.set_preview_text("Loading…".into());
            } else {
                window.set_preview_text("".into());
            }
        }
        if let Some((source, path, generation)) = preview_job {
            jobs::spawn_preview(
                self.bus.clone(),
                self.window.clone(),
                source,
                path,
                generation,
            );
        }
        self.sync_view();
    }

    pub(super) fn task_changed(&self, text: String) {
        {
            let mut st = self.state.borrow_mut();
            st.workspace.task = text;
        }
        self.persist();
    }

    pub(super) fn format_selected(&self, value: &str) {
        let format = if value.eq_ignore_ascii_case("xml") {
            Format::Xml
        } else {
            Format::Markdown
        };
        {
            let mut st = self.state.borrow_mut();
            st.workspace.format = format;
        }
        if let Some(window) = self.window.upgrade() {
            window.set_format_index(state::format_index(format));
        }
        self.persist();
    }

    pub(super) fn copy_requested(&self) {
        let (generation, workspace) = {
            let mut st = self.state.borrow_mut();
            st.copy_gen = st.copy_gen.wrapping_add(1);
            let generation = st.copy_gen;
            self.latest_copy_gen.store(generation, Ordering::SeqCst);
            (generation, st.workspace.clone())
        };
        if workspace.roots.is_empty() {
            return;
        }
        jobs::spawn_copy(
            self.bus.clone(),
            self.window.clone(),
            self.clipboard_tx.clone(),
            workspace,
            generation,
        );
    }

    pub(super) fn save_requested(&self) {
        let (generation, workspace) = {
            let mut st = self.state.borrow_mut();
            st.save_gen = st.save_gen.wrapping_add(1);
            (st.save_gen, st.workspace.clone())
        };
        if workspace.roots.is_empty() {
            return;
        }
        jobs::spawn_save(self.bus.clone(), self.window.clone(), workspace, generation);
    }
}
