use super::Gui;
use super::jobs;
use super::state;
use crate::AppWindow;
use crate::TreeRowData;
use ctxpack::pack::format_tokens;
use slint::{ComponentHandle, ModelRc, SharedString, Timer, VecModel};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub(super) fn run() -> anyhow::Result<()> {
    let window = AppWindow::new()?;
    let mut raw_args = std::env::args().skip(1);
    let mut smoke = false;
    let mut args = Vec::new();
    for arg in raw_args.by_ref() {
        if arg == "--smoke" {
            smoke = true;
        } else {
            args.push(arg);
        }
    }
    let rows = Rc::new(VecModel::<TreeRowData>::default());
    window.set_rows(ModelRc::from(rows.clone()));
    let bus: jobs::Bus = Arc::new(Mutex::new(VecDeque::new()));
    let weak = window.as_weak();
    let latest_copy_gen = Arc::new(AtomicU64::new(0));
    let clipboard_tx = jobs::spawn_clipboard(bus.clone(), weak.clone(), latest_copy_gen.clone());
    let (saver_tx, saver_handle) = jobs::spawn_config_saver(bus.clone(), weak.clone());
    let gui = Rc::new(Gui {
        window: weak.clone(),
        rows,
        state: std::cell::RefCell::new(state::State::new()),
        bus: bus.clone(),
        clipboard_tx,
        saver_tx,
        latest_copy_gen,
    });
    connect(&window, &gui);
    {
        let gui = gui.clone();
        window.on_worker_event(move || gui.drain());
    }
    gui.sync_view();
    jobs::spawn_initial(bus, weak.clone(), args);
    if smoke {
        let smoke_weak = weak.clone();
        Timer::single_shot(Duration::from_secs(2), move || {
            if let Some(window) = smoke_weak.upgrade() {
                let _ = window.hide();
            }
            let _ = slint::quit_event_loop();
        });
    }
    let result = window.run();
    drop(window);
    drop(gui);
    let _ = saver_handle.join();
    result?;
    Ok(())
}

fn connect(window: &AppWindow, gui: &Rc<Gui>) {
    let g = gui.clone();
    window.on_add_path(move |text: SharedString| g.add_path(text.to_string()));
    let g = gui.clone();
    window.on_add_folders(move || g.add_folders());
    let g = gui.clone();
    window.on_refresh(move || g.start_scan());
    let g = gui.clone();
    window.on_remove_root(move |index: i32| g.remove_root(index));
    let g = gui.clone();
    window.on_toggle_row(move |index: i32| g.toggle_row(index));
    let g = gui.clone();
    window.on_toggle_expand(move |index: i32| g.toggle_expand(index));
    let g = gui.clone();
    window.on_focus_row(move |index: i32| g.focus_row(index));
    let g = gui.clone();
    window.on_task_changed(move |text: SharedString| g.task_changed(text.to_string()));
    let g = gui.clone();
    window.on_format_selected(move |value: SharedString| g.format_selected(value.as_str()));
    let g = gui.clone();
    window.on_copy_requested(move || g.copy_requested());
    let g = gui.clone();
    window.on_save_requested(move || g.save_requested());
}
impl Gui {
    pub(super) fn sync_view(&self) {
        let rows_data: Vec<TreeRowData>;
        let selected_count: i32;
        let token_text: String;
        let (has_roots, over_budget, scanning, status, status_error) = {
            let mut st = self.state.borrow_mut();
            st.visible = state::visible_rows(&st.workspace, &st.collapsed);
            let focus = st.focus.clone();
            rows_data = st
                .visible
                .iter()
                .map(|row| state::row_data(row, &st.workspace, &st.collapsed, focus.as_ref()))
                .collect();
            let count: usize = st
                .workspace
                .roots
                .iter()
                .map(|root| root.selected_paths().len())
                .sum();
            selected_count = count as i32;
            let tokens = st.workspace.token_estimate();
            token_text = format_tokens(tokens);
            (
                !st.workspace.roots.is_empty(),
                tokens > st.workspace.settings.token_budget,
                st.scan_pending,
                st.status.clone(),
                st.status_error,
            )
        };
        state::apply_rows(&self.rows, &rows_data);
        if let Some(window) = self.window.upgrade() {
            window.set_has_roots(has_roots);
            window.set_selected_count(selected_count);
            window.set_token_text(token_text.into());
            window.set_over_budget(over_budget);
            window.set_scanning(scanning);
            window.set_status(status.into());
            window.set_status_error(status_error);
        }
    }
    pub(super) fn persist(&self) {
        let snapshot = {
            let mut st = self.state.borrow_mut();
            if !st.initialized {
                return;
            }
            st.config.workspace = st.workspace.to_saved();
            st.config.clone()
        };
        let _ = self.saver_tx.send(snapshot);
    }

    pub(super) fn start_scan(&self) {
        let job = {
            let mut st = self.state.borrow_mut();
            st.scan_gen = st.scan_gen.wrapping_add(1);
            let generation = st.scan_gen;
            if st.workspace.roots.is_empty() {
                st.scan_pending = false;
                None
            } else {
                st.scan_pending = true;
                Some((generation, st.workspace.clone()))
            }
        };
        if let Some((generation, workspace)) = job {
            jobs::spawn_scan(self.bus.clone(), self.window.clone(), workspace, generation);
        }
        self.sync_view();
    }
}
