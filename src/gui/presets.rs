use super::{Gui, jobs, state};
use ctxpack::workspace::Workspace;

impl Gui {
    pub(super) fn preset_selected(&self, name: String) {
        if name.is_empty() {
            return;
        }
        let saved = self.state.borrow().config.presets.get(&name).cloned();
        let Some(saved) = saved else {
            self.set_status(format!("Preset \"{name}\" not found"), true);
            return;
        };
        let (settings, generation) = {
            let mut st = self.state.borrow_mut();
            st.preset_gen = st.preset_gen.wrapping_add(1);
            (st.workspace.settings.clone(), st.preset_gen)
        };
        jobs::spawn_load_preset(
            self.bus.clone(),
            self.window.clone(),
            name,
            saved,
            settings,
            generation,
        );
    }

    pub(super) fn handle_preset_loaded(
        &self,
        generation: u64,
        name: String,
        workspace: Workspace,
        issues: Vec<String>,
    ) {
        let index = self
            .state
            .borrow()
            .preset_names
            .iter()
            .position(|item| item == &name);
        {
            let mut st = self.state.borrow_mut();
            if generation != st.preset_gen {
                return;
            }
            st.workspace = workspace;
            let roots = st.workspace.roots.len();
            st.expansion.clear();
            st.expansion.add_roots(roots);
            st.focus = None;
            st.preview_gen = st.preview_gen.wrapping_add(1);
            st.scan_gen = st.scan_gen.wrapping_add(1);
            st.git_gen = st.git_gen.wrapping_add(1);
            st.scan_pending = true;
            st.scan_had_errors = false;
            st.selected_preset = Some(name.clone());
            st.status = if issues.is_empty() {
                format!("Loaded preset {name}")
            } else {
                issues.join("; ")
            };
            st.status_error = !issues.is_empty();
        }
        let (task, format_index) = {
            let st = self.state.borrow();
            (
                st.workspace.task.clone(),
                state::format_index(st.workspace.format),
            )
        };
        if let Some(window) = self.window.upgrade() {
            window.set_task(task.into());
            window.set_format_index(format_index);
            window.set_filter_text("".into());
            window.set_show_ignored(false);
            window.set_preview_title("".into());
            window.set_preview_text("".into());
            window.set_preset_dialog_open(false);
            if let Some(index) = index {
                window.set_preset_index(index as i32);
            }
        }
        self.persist();
        self.start_scan();
    }

    pub(super) fn preset_save_requested(&self) {
        let selected = self
            .state
            .borrow()
            .selected_preset
            .clone()
            .unwrap_or_default();
        if let Some(window) = self.window.upgrade() {
            window.set_preset_name(selected.into());
            window.set_preset_dialog_open(true);
        }
    }

    pub(super) fn preset_save_confirmed(&self, name: String) {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            self.set_status("Preset name cannot be empty".into(), true);
            return;
        }
        {
            let mut st = self.state.borrow_mut();
            let saved = st.workspace.to_saved();
            st.config.save_preset(&trimmed, saved);
            st.selected_preset = Some(trimmed.clone());
        }
        self.persist();
        self.sync_lists();
        let index = self
            .state
            .borrow()
            .preset_names
            .iter()
            .position(|item| item == &trimmed);
        if let Some(window) = self.window.upgrade() {
            window.set_preset_dialog_open(false);
            window.set_preset_name("".into());
            if let Some(index) = index {
                window.set_preset_index(index as i32);
            }
        }
        self.set_status(format!("Saved preset {trimmed}"), false);
    }

    pub(super) fn preset_delete_requested(&self) {
        let selected = self.state.borrow().selected_preset.clone();
        let Some(name) = selected else {
            self.set_status("Select a preset to delete".into(), true);
            return;
        };
        {
            let mut st = self.state.borrow_mut();
            st.config.delete_preset(&name);
            st.selected_preset = None;
        }
        self.persist();
        self.sync_lists();
        if let Some(window) = self.window.upgrade() {
            window.set_preset_index(-1);
        }
        self.set_status(format!("Deleted preset {name}"), false);
    }

    pub(super) fn distro_selected(&self, name: String) {
        let mut st = self.state.borrow_mut();
        st.selected_distro = if name.is_empty() { None } else { Some(name) };
    }
}
