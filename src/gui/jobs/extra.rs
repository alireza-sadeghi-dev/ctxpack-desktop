use super::super::state;
use super::{Bus, Event, WindowWeak, wake};
use ctxpack::config::{SavedWorkspace, Settings};
use ctxpack::source::{ParsedPath, Source};
use ctxpack::workspace::Workspace;

pub(crate) fn spawn_preview(
    bus: Bus,
    weak: WindowWeak,
    source: Source,
    path: String,
    generation: u64,
) {
    std::thread::spawn(move || {
        let result = source
            .read(std::slice::from_ref(&path))
            .map_err(|error| format!("{error:#}"));
        let text = state::preview_text(result, &path);
        wake(&bus, &weak, Event::PreviewDone { generation, text });
    });
}

pub(crate) fn spawn_git(bus: Bus, weak: WindowWeak, sources: Vec<Source>, generation: u64) {
    std::thread::spawn(move || {
        let results: Vec<Result<Vec<String>, String>> = std::thread::scope(|scope| {
            let handles: Vec<_> = sources
                .iter()
                .map(|source| {
                    scope.spawn(|| source.git_changed().map_err(|error| format!("{error:#}")))
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| {
                    handle
                        .join()
                        .unwrap_or_else(|_| Err("git failed".to_string()))
                })
                .collect()
        });
        wake(
            &bus,
            &weak,
            Event::GitDone {
                generation,
                results,
            },
        );
    });
}

pub(crate) fn spawn_load_preset(
    bus: Bus,
    weak: WindowWeak,
    name: String,
    saved: SavedWorkspace,
    settings: Settings,
    generation: u64,
) {
    std::thread::spawn(move || {
        let mut workspace = Workspace::new(settings);
        workspace.task = saved.task;
        workspace.format = saved.format;
        let mut issues = Vec::new();
        for root in &saved.roots {
            let parsed = match &root.distro {
                Some(distro) => ParsedPath::Wsl {
                    distro: distro.clone(),
                    path: root.path.clone(),
                },
                None => ParsedPath::Local(root.path.clone()),
            };
            if let Err(error) = workspace.add_restored_root_deferred(
                &parsed,
                Some(root.label.clone()),
                root.selection.clone(),
            ) {
                issues.push(format!("{}: {error:#}", root.label));
            }
        }
        wake(
            &bus,
            &weak,
            Event::PresetLoaded {
                generation,
                name,
                workspace: Box::new(workspace),
                issues,
            },
        );
    });
}
