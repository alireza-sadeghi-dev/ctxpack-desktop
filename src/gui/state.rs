use crate::TreeRowData;
use ctxpack::config::Config;
use ctxpack::pack::{Format, format_tokens};
use ctxpack::source::ReadResult;
use ctxpack::workspace::{TreeRow, Workspace};
use slint::{Model, ModelRc, SharedString, VecModel};
use std::collections::BTreeSet;
use std::rc::Rc;

pub(super) fn string_model(values: &[String]) -> ModelRc<SharedString> {
    let items: Vec<SharedString> = values.iter().map(SharedString::from).collect();
    ModelRc::from(Rc::new(VecModel::from(items)))
}

pub(super) struct State {
    pub workspace: Workspace,
    pub config: Config,
    pub collapsed: BTreeSet<(usize, String)>,
    pub visible: Vec<TreeRow>,
    pub focus: Option<(usize, String)>,
    pub preview_gen: u64,
    pub scan_gen: u64,
    pub git_gen: u64,
    pub preset_gen: u64,
    pub scan_pending: bool,
    pub copy_gen: u64,
    pub save_gen: u64,
    pub status: String,
    pub status_error: bool,
    pub scan_had_errors: bool,
    pub initialized: bool,
    pub selected_preset: Option<String>,
    pub preset_names: Vec<String>,
    pub recent_list: Vec<String>,
    pub selected_distro: Option<String>,
}

impl State {
    pub fn new() -> Self {
        Self {
            workspace: Workspace::new(Config::default().settings),
            config: Config::default(),
            collapsed: BTreeSet::new(),
            visible: Vec::new(),
            focus: None,
            preview_gen: 0,
            scan_gen: 0,
            git_gen: 0,
            preset_gen: 0,
            scan_pending: true,
            copy_gen: 0,
            save_gen: 0,
            status: String::new(),
            status_error: false,
            scan_had_errors: false,
            initialized: false,
            selected_preset: None,
            preset_names: Vec::new(),
            recent_list: Vec::new(),
            selected_distro: None,
        }
    }
}

pub(super) fn format_index(format: Format) -> i32 {
    match format {
        Format::Markdown => 0,
        Format::Xml => 1,
    }
}

pub(super) fn visible_rows(
    workspace: &Workspace,
    collapsed: &BTreeSet<(usize, String)>,
) -> Vec<TreeRow> {
    let filtering = !workspace.filter.trim().is_empty();
    workspace
        .rows(&workspace.filter)
        .into_iter()
        .filter(|row| filtering || !is_hidden(row, collapsed))
        .collect()
}

fn is_hidden(row: &TreeRow, collapsed: &BTreeSet<(usize, String)>) -> bool {
    if row.is_root {
        return false;
    }
    collapsed.iter().any(|(root_index, path)| {
        *root_index == row.root_index
            && (path.is_empty()
                || (row.path.len() > path.len()
                    && row.path.starts_with(path.as_str())
                    && row.path.as_bytes()[path.len()] == b'/'))
    })
}

pub(super) fn row_data(
    row: &TreeRow,
    workspace: &Workspace,
    collapsed: &BTreeSet<(usize, String)>,
    focus: Option<&(usize, String)>,
) -> TreeRowData {
    let distro = if row.is_root {
        workspace
            .roots
            .get(row.root_index)
            .map(|root| match &root.source.kind {
                ctxpack::source::SourceKind::Wsl { distro } => distro.clone(),
                ctxpack::source::SourceKind::Local => String::new(),
            })
            .unwrap_or_default()
    } else {
        String::new()
    };
    let mut flags = Vec::new();
    if row.ignored {
        flags.push("ignored");
    }
    if row.secret {
        flags.push("secret");
    }
    if row.binary {
        flags.push("binary");
    }
    if row.large {
        flags.push("large");
    }
    let selectable = if row.is_dir {
        row.expandable
    } else {
        !row.binary && !row.large
    };
    let focused =
        focus.is_some_and(|(root_index, path)| *root_index == row.root_index && path == &row.path);
    let filtering = !workspace.filter.trim().is_empty();
    TreeRowData {
        root_index: row.root_index as i32,
        depth: row.depth as i32,
        name: row.name.as_str().into(),
        path: row.path.as_str().into(),
        is_dir: row.is_dir,
        is_root: row.is_root,
        expandable: row.expandable,
        expanded: row.is_dir
            && (filtering || !collapsed.contains(&(row.root_index, row.path.clone()))),
        check: match row.check {
            ctxpack::project::TriState::Unchecked => 0,
            ctxpack::project::TriState::Indeterminate => 1,
            ctxpack::project::TriState::Checked => 2,
        },
        tokens: format_tokens(row.tokens).into(),
        flags: flags.join(" · ").into(),
        distro: distro.into(),
        error: row.error.clone().unwrap_or_default().into(),
        focused,
        selectable,
        dimmed: row.ignored || row.binary || row.large,
    }
}

pub(super) fn apply_rows(model: &VecModel<TreeRowData>, new_rows: &[TreeRowData]) {
    if model.row_count() == new_rows.len() {
        for (index, new_row) in new_rows.iter().enumerate() {
            let same = match model.row_data(index) {
                Some(old) => rows_equal(&old, new_row),
                None => false,
            };
            if !same {
                model.set_row_data(index, new_row.clone());
            }
        }
        return;
    }
    let mut old = Vec::with_capacity(model.row_count());
    for index in 0..model.row_count() {
        if let Some(row) = model.row_data(index) {
            old.push(row);
        }
    }
    let prefix = old
        .iter()
        .zip(new_rows.iter())
        .take_while(|(a, b)| rows_equal(a, b))
        .count();
    let max_suffix = old.len().min(new_rows.len()).saturating_sub(prefix);
    let suffix = old[old.len() - max_suffix..]
        .iter()
        .rev()
        .zip(new_rows[new_rows.len() - max_suffix..].iter().rev())
        .take_while(|(a, b)| rows_equal(a, b))
        .count();
    let old_end = old.len() - suffix;
    for _ in prefix..old_end {
        model.remove(prefix);
    }
    let new_end = new_rows.len() - suffix;
    for (offset, row) in new_rows[prefix..new_end].iter().enumerate() {
        model.insert(prefix + offset, row.clone());
    }
}

fn rows_equal(a: &TreeRowData, b: &TreeRowData) -> bool {
    a.root_index == b.root_index
        && a.depth == b.depth
        && a.name == b.name
        && a.path == b.path
        && a.is_dir == b.is_dir
        && a.is_root == b.is_root
        && a.expandable == b.expandable
        && a.expanded == b.expanded
        && a.check == b.check
        && a.tokens == b.tokens
        && a.flags == b.flags
        && a.distro == b.distro
        && a.error == b.error
        && a.focused == b.focused
        && a.selectable == b.selectable
        && a.dimmed == b.dimmed
}

pub(super) fn preview_text(result: Result<ReadResult, String>, path: &str) -> String {
    let read = match result {
        Ok(read) => read,
        Err(error) => return format!("Unable to read {path}: {error}"),
    };
    if let Some((_, bytes)) = read.files.into_iter().next() {
        return truncate_preview(&bytes);
    }
    if let Some(error) = read.error {
        return format!("Unable to read {path}: {error}");
    }
    format!("{path} is missing")
}

pub(super) fn truncate_preview(bytes: &[u8]) -> String {
    const MAX_BYTES: usize = 64 * 1024;
    const MAX_LINES: usize = 500;
    let slice = if bytes.len() > MAX_BYTES {
        &bytes[..MAX_BYTES]
    } else {
        bytes
    };
    let text = String::from_utf8_lossy(slice).replace('\0', "\u{fffd}");
    let mut out = String::new();
    for (index, line) in text.split_inclusive('\n').enumerate() {
        if index >= MAX_LINES {
            break;
        }
        out.push_str(line);
    }
    out
}

pub(super) fn focus_exists(workspace: &Workspace, focus: &(usize, String)) -> bool {
    let (root_index, path) = focus;
    let Some(root) = workspace.roots.get(*root_index) else {
        return false;
    };
    if path.is_empty() {
        return true;
    }
    root.files.iter().any(|entry| {
        let rel = &entry.rel_path;
        rel == path
            || (rel.len() > path.len()
                && rel.starts_with(path.as_str())
                && rel.as_bytes()[path.len()] == b'/')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_limits_lines_and_bytes() {
        let mut lines = String::new();
        for index in 0..600 {
            lines.push_str(&format!("line {index}\n"));
        }
        let preview = truncate_preview(lines.as_bytes());
        assert_eq!(preview.lines().count(), 500);
        assert!(preview.ends_with("line 499\n"));

        let long = vec![b'a'; 70 * 1024];
        let preview = truncate_preview(&long);
        assert_eq!(preview.len(), 64 * 1024);
        assert!(preview.bytes().all(|byte| byte == b'a'));
    }

    #[test]
    fn preview_replaces_nul_and_invalid_utf8() {
        let preview = truncate_preview(b"ok\0\xff\nnext\n");
        assert_eq!(preview, "ok\u{fffd}\u{fffd}\nnext\n");
    }

    #[test]
    fn preview_reports_missing_and_errors() {
        let missing = ReadResult {
            missing: vec!["gone.txt".into()],
            ..ReadResult::default()
        };
        assert_eq!(preview_text(Ok(missing), "gone.txt"), "gone.txt is missing");
        let failed = ReadResult {
            error: Some("denied".into()),
            ..ReadResult::default()
        };
        assert_eq!(
            preview_text(Ok(failed), "x.txt"),
            "Unable to read x.txt: denied"
        );
        assert_eq!(
            preview_text(Err("no root".into()), "x.txt"),
            "Unable to read x.txt: no root"
        );
    }
}
