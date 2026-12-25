mod extra;

pub(super) use extra::{spawn_git, spawn_load_preset, spawn_preview};

use super::save::{SaveOutcome, save_workspace_to};
use crate::AppWindow;
use ctxpack::config::Config;
use ctxpack::pack::pack_workspace;
use ctxpack::project::Selection;
use ctxpack::source::{Distro, ParsedPath, parse_cli_path, parse_gui_path, platform_distros};
use ctxpack::workspace::Workspace;
use slint::Weak;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};

pub(super) struct RootOutcome {
    pub files: Vec<ctxpack::project::FileEntry>,
    pub error: Option<String>,
}

pub(super) struct ClipJob {
    pub generation: u64,
    pub text: String,
    pub file_count: usize,
    pub issues: Vec<String>,
}

pub(super) enum Event {
    Initial {
        config: Box<Config>,
        workspace: Box<Workspace>,
        distros: Vec<Distro>,
        issues: Vec<String>,
    },
    ParsedPaths(Vec<Result<ParsedPath, String>>),
    ScanDone {
        generation: u64,
        outcomes: Vec<RootOutcome>,
    },
    GitDone {
        generation: u64,
        results: Vec<Result<Vec<String>, String>>,
    },
    PresetLoaded {
        generation: u64,
        name: String,
        workspace: Box<Workspace>,
        issues: Vec<String>,
    },
    PreviewDone {
        generation: u64,
        text: String,
    },
    CopyDone {
        generation: u64,
        file_count: usize,
        issues: Vec<String>,
        error: Option<String>,
    },
    SaveDone {
        generation: u64,
        result: Result<SaveOutcome, String>,
    },
    ConfigError(String),
}

pub(super) type Bus = Arc<Mutex<VecDeque<Event>>>;
pub(super) type WindowWeak = Weak<AppWindow>;

fn wake(bus: &Bus, weak: &WindowWeak, event: Event) {
    match bus.lock() {
        Ok(mut queue) => queue.push_back(event),
        Err(poisoned) => poisoned.into_inner().push_back(event),
    }
    let _ = weak.upgrade_in_event_loop(|window| {
        window.invoke_worker_event();
    });
}

pub(super) fn spawn_initial(bus: Bus, weak: WindowWeak, args: Vec<String>) {
    std::thread::spawn(move || {
        let mut issues = Vec::new();
        let mut config = match Config::load() {
            Ok(config) => config,
            Err(error) => {
                issues.push(format!("config: {error:#}"));
                Config::default()
            }
        };
        let mut workspace = Workspace::new(config.settings.clone());
        if args.is_empty() {
            workspace.task = config.workspace.task.clone();
            workspace.format = config.workspace.format;
            for saved in &config.workspace.roots {
                let parsed = match &saved.distro {
                    Some(distro) => ParsedPath::Wsl {
                        distro: distro.clone(),
                        path: saved.path.clone(),
                    },
                    None => ParsedPath::Local(saved.path.clone()),
                };
                if let Err(error) = workspace.add_restored_root_deferred(
                    &parsed,
                    Some(saved.label.clone()),
                    saved.selection.clone(),
                ) {
                    issues.push(format!("restore {}: {error:#}", saved.label));
                }
            }
        } else {
            for arg in &args {
                match parse_cli_path(arg) {
                    Ok(parsed) => {
                        match workspace.add_root_deferred(&parsed, None, Selection::default()) {
                            Ok(index) => {
                                if let Some(root) = workspace.roots.get(index) {
                                    config.add_recent(root.source.display_path());
                                }
                            }
                            Err(error) => issues.push(format!("{arg}: {error:#}")),
                        }
                    }
                    Err(error) => issues.push(format!("{arg}: {error:#}")),
                }
            }
        }
        let distros = match platform_distros() {
            Ok(distros) => distros,
            Err(error) => {
                issues.push(format!("distros: {error:#}"));
                Vec::new()
            }
        };
        if !args.is_empty() {
            config.workspace = workspace.to_saved();
            if let Err(error) = config.save() {
                issues.push(format!("cannot save config: {error:#}"));
            }
        }
        wake(
            &bus,
            &weak,
            Event::Initial {
                config: Box::new(config),
                workspace: Box::new(workspace),
                distros,
                issues,
            },
        );
    });
}

pub(super) fn spawn_parse_paths(
    bus: Bus,
    weak: WindowWeak,
    raw_paths: Vec<String>,
    selected_distro: Option<String>,
) {
    std::thread::spawn(move || {
        let results = raw_paths
            .into_iter()
            .map(
                |raw| match parse_gui_path(raw.trim(), selected_distro.as_deref()) {
                    Ok(parsed) => Ok(parsed),
                    Err(error) => Err(format!("{raw}: {error:#}")),
                },
            )
            .collect();
        wake(&bus, &weak, Event::ParsedPaths(results));
    });
}

pub(super) fn spawn_pick_folders(bus: Bus, weak: WindowWeak, selected_distro: Option<String>) {
    std::thread::spawn(move || {
        let picked = rfd::FileDialog::new().pick_folders().unwrap_or_default();
        let results = picked
            .into_iter()
            .map(|path| {
                let raw = path.to_string_lossy().into_owned();
                match parse_gui_path(raw.trim(), selected_distro.as_deref()) {
                    Ok(parsed) => Ok(parsed),
                    Err(error) => Err(format!("{raw}: {error:#}")),
                }
            })
            .collect();
        wake(&bus, &weak, Event::ParsedPaths(results));
    });
}

pub(super) fn spawn_scan(bus: Bus, weak: WindowWeak, workspace: Workspace, generation: u64) {
    std::thread::spawn(move || {
        let mut scanned = workspace;
        scanned.refresh_all();
        let outcomes = scanned
            .roots
            .into_iter()
            .map(|root| RootOutcome {
                files: root.files,
                error: root.error,
            })
            .collect();
        wake(
            &bus,
            &weak,
            Event::ScanDone {
                generation,
                outcomes,
            },
        );
    });
}

pub(super) fn spawn_copy(
    bus: Bus,
    weak: WindowWeak,
    clipboard_tx: mpsc::Sender<ClipJob>,
    workspace: Workspace,
    generation: u64,
) {
    std::thread::spawn(move || {
        let file_count: usize = workspace
            .roots
            .iter()
            .map(|root| root.selected_paths().len())
            .sum();
        let packed = pack_workspace(&workspace, workspace.format);
        let job = ClipJob {
            generation,
            text: packed.text,
            file_count,
            issues: packed.issues,
        };
        if clipboard_tx.send(job).is_err() {
            wake(
                &bus,
                &weak,
                Event::CopyDone {
                    generation,
                    file_count,
                    issues: Vec::new(),
                    error: Some("clipboard worker unavailable".into()),
                },
            );
        }
    });
}

pub(super) fn spawn_clipboard(
    bus: Bus,
    weak: WindowWeak,
    latest: Arc<AtomicU64>,
) -> mpsc::Sender<ClipJob> {
    let (tx, rx) = mpsc::channel::<ClipJob>();
    std::thread::spawn(move || {
        let mut clipboard: Option<arboard::Clipboard> = None;
        while let Ok(job) = rx.recv() {
            if job.generation != latest.load(Ordering::SeqCst) {
                continue;
            }
            let mut error = None;
            if clipboard.is_none() {
                match arboard::Clipboard::new() {
                    Ok(instance) => clipboard = Some(instance),
                    Err(err) => error = Some(format!("clipboard unavailable: {err}")),
                }
            }
            if error.is_none() {
                match clipboard.as_mut() {
                    Some(instance) => {
                        if let Err(err) = instance.set_text(job.text) {
                            error = Some(format!("clipboard error: {err}"));
                        }
                    }
                    None => error = Some("clipboard unavailable".into()),
                }
            }
            wake(
                &bus,
                &weak,
                Event::CopyDone {
                    generation: job.generation,
                    file_count: job.file_count,
                    issues: job.issues,
                    error,
                },
            );
        }
    });
    tx
}

pub(super) fn spawn_save(bus: Bus, weak: WindowWeak, workspace: Workspace, generation: u64) {
    std::thread::spawn(move || {
        let default_name = match workspace.format {
            ctxpack::pack::Format::Markdown => "context.md",
            ctxpack::pack::Format::Xml => "context.xml",
        };
        let picked = rfd::FileDialog::new()
            .set_file_name(default_name)
            .save_file();
        let Some(path) = picked else {
            return;
        };
        let result = save_workspace_to(&workspace, &path);
        wake(&bus, &weak, Event::SaveDone { generation, result });
    });
}

pub(super) fn spawn_config_saver(
    bus: Bus,
    weak: WindowWeak,
) -> (mpsc::Sender<Config>, std::thread::JoinHandle<()>) {
    let (tx, rx) = mpsc::channel::<Config>();
    let handle = std::thread::spawn(move || {
        while let Ok(mut config) = rx.recv() {
            while let Ok(next) = rx.try_recv() {
                config = next;
            }
            if let Err(error) = config.save() {
                wake(
                    &bus,
                    &weak,
                    Event::ConfigError(format!("cannot save config: {error:#}")),
                );
            }
        }
    });
    (tx, handle)
}
