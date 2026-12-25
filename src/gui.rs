mod actions;
mod controls;
mod drop;
mod events;
mod expansion;
mod jobs;
mod presets;
mod save;
mod state;
mod wiring;

use crate::{AppWindow, TreeRowData};
use ctxpack::config::Config;
use slint::{VecModel, Weak};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, mpsc};

pub fn run() -> anyhow::Result<()> {
    wiring::run()
}

struct Gui {
    window: Weak<AppWindow>,
    rows: Rc<VecModel<TreeRowData>>,
    state: RefCell<state::State>,
    bus: jobs::Bus,
    clipboard_tx: mpsc::Sender<jobs::ClipJob>,
    saver_tx: mpsc::Sender<Config>,
    latest_copy_gen: Arc<AtomicU64>,
}
