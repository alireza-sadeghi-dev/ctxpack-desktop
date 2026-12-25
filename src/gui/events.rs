use super::{Gui, jobs, state};

impl Gui {
    pub(super) fn set_status(&self, message: String, error: bool) {
        {
            let mut st = self.state.borrow_mut();
            st.status = message;
            st.status_error = error;
        }
        self.sync_view();
    }

    pub(super) fn validate_focus(&self) {
        let cleared = {
            let mut st = self.state.borrow_mut();
            let exists = match &st.focus {
                Some(focus) => {
                    let visible = st.expansion.visible_rows(&st.workspace);
                    state::focus_exists(&st.workspace, focus)
                        && visible
                            .iter()
                            .any(|row| row.root_index == focus.0 && row.path == focus.1)
                }
                None => true,
            };
            if exists {
                false
            } else {
                let had = st.focus.take().is_some();
                if had {
                    st.preview_gen = st.preview_gen.wrapping_add(1);
                }
                had
            }
        };
        if cleared && let Some(window) = self.window.upgrade() {
            window.set_preview_title("".into());
            window.set_preview_text("".into());
        }
    }

    pub(super) fn drain(&self) {
        loop {
            let batch: Vec<jobs::Event> = match self.bus.lock() {
                Ok(mut queue) => queue.drain(..).collect(),
                Err(poisoned) => poisoned.into_inner().drain(..).collect(),
            };
            if batch.is_empty() {
                break;
            }
            for event in batch {
                self.handle_event(event);
            }
        }
    }

    fn handle_event(&self, event: jobs::Event) {
        match event {
            jobs::Event::Initial {
                config,
                workspace,
                distros,
                issues,
            } => {
                let (task, format_index, distro_names, distro_index) = {
                    let mut st = self.state.borrow_mut();
                    st.config = *config;
                    st.workspace = *workspace;
                    let roots = st.workspace.roots.len();
                    st.expansion.clear();
                    st.expansion.add_roots(roots);
                    st.status = issues.join("; ");
                    st.status_error = !issues.is_empty();
                    st.initialized = true;
                    let default = distros
                        .iter()
                        .position(|distro| distro.default)
                        .or_else(|| (!distros.is_empty()).then_some(0));
                    st.selected_distro = default
                        .and_then(|index| distros.get(index).map(|distro| distro.name.clone()));
                    (
                        st.workspace.task.clone(),
                        state::format_index(st.workspace.format),
                        distros
                            .iter()
                            .map(|distro| distro.name.clone())
                            .collect::<Vec<_>>(),
                        default.map(|index| index as i32).unwrap_or(-1),
                    )
                };
                if let Some(window) = self.window.upgrade() {
                    window.set_task(task.into());
                    window.set_format_index(format_index);
                    window.set_preview_title("".into());
                    window.set_preview_text("".into());
                    window.set_filter_text("".into());
                    window.set_show_ignored(false);
                    window.set_distro_names(state::string_model(&distro_names));
                    window.set_distro_index(distro_index);
                    window.set_preset_dialog_open(false);
                    window.set_about_open(false);
                    window.set_recent_open(false);
                }
                self.sync_lists();
                if let Some(window) = self.window.upgrade() {
                    window.set_preset_index(-1);
                }
                self.start_scan();
            }
            jobs::Event::ParsedPaths(results) => self.add_parsed(results),
            jobs::Event::GitDone {
                generation,
                results,
            } => self.handle_git_done(generation, results),
            jobs::Event::PresetLoaded {
                generation,
                name,
                workspace,
                issues,
            } => self.handle_preset_loaded(generation, name, *workspace, issues),
            jobs::Event::ScanDone {
                generation,
                outcomes,
            } => {
                {
                    let mut st = self.state.borrow_mut();
                    if generation != st.scan_gen {
                        return;
                    }
                    if outcomes.len() == st.workspace.roots.len() {
                        for (root, outcome) in st.workspace.roots.iter_mut().zip(outcomes) {
                            root.files = outcome.files;
                            root.error = outcome.error;
                            root.sanitize_after_scan();
                        }
                    }
                    st.scan_pending = false;
                    let errors: Vec<String> = st
                        .workspace
                        .roots
                        .iter()
                        .filter_map(|root| {
                            root.error
                                .as_ref()
                                .map(|error| format!("{}: {error}", root.label))
                        })
                        .collect();
                    if !errors.is_empty() {
                        st.status = errors.join("; ");
                        st.status_error = true;
                        st.scan_had_errors = true;
                    } else if st.scan_had_errors {
                        st.status.clear();
                        st.status_error = false;
                        st.scan_had_errors = false;
                    }
                }
                self.validate_focus();
                self.sync_view();
            }
            jobs::Event::PreviewDone { generation, text } => {
                let current = {
                    let st = self.state.borrow();
                    generation == st.preview_gen
                };
                if current && let Some(window) = self.window.upgrade() {
                    window.set_preview_text(text.into());
                }
            }
            jobs::Event::CopyDone {
                generation,
                file_count,
                issues,
                error,
            } => {
                let mut all = issues;
                if let Some(error) = error {
                    all.push(error);
                }
                let (message, is_error) = if all.is_empty() {
                    (format!("Copied {file_count} files to clipboard"), false)
                } else {
                    (
                        format!("Copied {file_count} files with issues: {}", all.join("; ")),
                        true,
                    )
                };
                {
                    let mut st = self.state.borrow_mut();
                    if generation != st.copy_gen {
                        return;
                    }
                    st.status = message;
                    st.status_error = is_error;
                }
                self.sync_view();
            }
            jobs::Event::SaveDone { generation, result } => {
                let (message, is_error) = match result {
                    Ok(outcome) => {
                        if outcome.issues.is_empty() {
                            (
                                format!("Saved {} files to {}", outcome.file_count, outcome.path),
                                false,
                            )
                        } else {
                            (
                                format!(
                                    "Saved {} files to {} with issues: {}",
                                    outcome.file_count,
                                    outcome.path,
                                    outcome.issues.join("; ")
                                ),
                                true,
                            )
                        }
                    }
                    Err(error) => (format!("Save failed: {error}"), true),
                };
                {
                    let mut st = self.state.borrow_mut();
                    if generation != st.save_gen {
                        return;
                    }
                    st.status = message;
                    st.status_error = is_error;
                }
                self.sync_view();
            }
            jobs::Event::ConfigError(message) => self.set_status(message, true),
        }
    }
}
