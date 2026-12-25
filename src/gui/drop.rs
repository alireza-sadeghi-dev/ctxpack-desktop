use slint::winit_030::{CustomApplicationHandler, EventResult, winit};
use std::sync::{Arc, Mutex};

pub(super) type DropSink = Arc<Mutex<Vec<String>>>;

struct DropHandler {
    sink: DropSink,
    dark_applied: bool,
}

pub(super) fn install() -> DropSink {
    let sink = Arc::new(Mutex::new(Vec::new()));
    let handler = DropHandler {
        sink: sink.clone(),
        dark_applied: false,
    };
    let _ = slint::BackendSelector::new()
        .with_winit_custom_application_handler(handler)
        .select();
    sink
}

pub(super) fn take(sink: &DropSink) -> Vec<String> {
    let mut paths = match sink.lock() {
        Ok(mut guard) => std::mem::take(&mut *guard),
        Err(poisoned) => std::mem::take(&mut *poisoned.into_inner()),
    };
    paths.retain(|path| !path.trim().is_empty());
    paths
}

impl CustomApplicationHandler for DropHandler {
    fn window_event(
        &mut self,
        _event_loop: &winit::event_loop::ActiveEventLoop,
        _window_id: winit::window::WindowId,
        winit_window: Option<&winit::window::Window>,
        _slint_window: Option<&slint::Window>,
        event: &winit::event::WindowEvent,
    ) -> EventResult {
        if !self.dark_applied
            && let Some(window) = winit_window
        {
            window.set_theme(Some(winit::window::Theme::Dark));
            self.dark_applied = true;
        }
        if let winit::event::WindowEvent::DroppedFile(path) = event
            && let Ok(mut guard) = self.sink.lock()
        {
            guard.push(path.to_string_lossy().into_owned());
        }
        EventResult::Propagate
    }
}
