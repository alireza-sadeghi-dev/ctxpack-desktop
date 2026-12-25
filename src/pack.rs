mod text;

use crate::project::{has_secret_content, redact_secret_lines};
use crate::sort::compare_paths;
use crate::source::{ReadResult, Source};
use crate::workspace::Workspace;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use text::{build_tree, language_for};
pub use text::{fence_for, longest_backticks};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Format {
    #[default]
    #[serde(rename = "md")]
    Markdown,
    #[serde(rename = "xml")]
    Xml,
}

impl Format {
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "md" | "markdown" => Some(Self::Markdown),
            "xml" => Some(Self::Xml),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Markdown => "md",
            Self::Xml => "xml",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileData {
    pub path: String,
    pub content: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RootData {
    pub label: String,
    pub files: Vec<FileData>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackResult {
    pub text: String,
    pub issues: Vec<String>,
}

pub fn estimate_tokens(bytes: u64) -> u64 {
    bytes / 4
}

pub fn format_tokens(tokens: u64) -> String {
    format!("≈{tokens}")
}

fn display_path(multi: bool, label: &str, path: &str) -> String {
    if multi {
        format!("{label}/{path}")
    } else {
        path.to_string()
    }
}

pub fn render(roots: &[RootData], task: &str, format: Format) -> String {
    match format {
        Format::Markdown => render_markdown(roots, task),
        Format::Xml => render_xml(roots, task),
    }
}

fn render_markdown(roots: &[RootData], task: &str) -> String {
    let labels: Vec<&str> = roots.iter().map(|r| r.label.as_str()).collect();
    let multi = roots.len() > 1;
    let mut entries: Vec<(String, &FileData)> = Vec::new();
    for root in roots {
        let mut files: Vec<&FileData> = root.files.iter().collect();
        files.sort_by(|a, b| compare_paths(&a.path, &b.path));
        for file in files {
            entries.push((display_path(multi, &root.label, &file.path), file));
        }
    }
    let paths: Vec<String> = entries.iter().map(|(p, _)| p.clone()).collect();
    let root_order: &[&str] = if multi { &labels } else { &[] };
    let tree = build_tree(&paths, root_order);
    let tree_fence = fence_for(&tree);
    let mut out = String::new();
    out.push_str(&format!("# {}\n", labels.join(", ")));
    out.push_str("## Tree\n");
    out.push_str(&tree_fence);
    out.push('\n');
    out.push_str(&tree);
    out.push_str(&tree_fence);
    out.push('\n');
    out.push_str("## Files\n");
    for (path, file) in &entries {
        out.push_str(&format!("### {path}\n"));
        let fence = fence_for(&file.content);
        let lang = language_for(path);
        out.push_str(&fence);
        out.push_str(lang);
        out.push('\n');
        out.push_str(&file.content);
        if !file.content.is_empty() && !file.content.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&fence);
        out.push('\n');
    }
    if !task.is_empty() {
        out.push_str("## Task\n");
        out.push_str(task);
        if !task.ends_with('\n') {
            out.push('\n');
        }
    }
    out
}

fn render_xml(roots: &[RootData], task: &str) -> String {
    let labels: Vec<&str> = roots.iter().map(|r| r.label.as_str()).collect();
    let multi = roots.len() > 1;
    let mut entries: Vec<(String, &FileData)> = Vec::new();
    for root in roots {
        let mut files: Vec<&FileData> = root.files.iter().collect();
        files.sort_by(|a, b| compare_paths(&a.path, &b.path));
        for file in files {
            entries.push((display_path(multi, &root.label, &file.path), file));
        }
    }
    let paths: Vec<String> = entries.iter().map(|(p, _)| p.clone()).collect();
    let root_order: &[&str] = if multi { &labels } else { &[] };
    let tree = build_tree(&paths, root_order);
    let mut out = String::new();
    out.push_str(&format!(
        "<project name=\"{}\">\n",
        escape_attr(&labels.join(", "))
    ));
    out.push_str("<tree>\n");
    out.push_str(&tree);
    out.push_str("</tree>\n");
    for (path, file) in &entries {
        out.push_str(&format!("<file path=\"{}\">\n", escape_attr(path)));
        out.push_str(&file.content);
        if !file.content.is_empty() && !file.content.ends_with('\n') {
            out.push('\n');
        }
        out.push_str("</file>\n");
    }
    if !task.is_empty() {
        out.push_str("<task>\n");
        out.push_str(task);
        if !task.ends_with('\n') {
            out.push('\n');
        }
        out.push_str("</task>\n");
    }
    out.push_str("</project>\n");
    out
}

fn escape_attr(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn pack_workspace(workspace: &Workspace, format: Format) -> PackResult {
    struct Job {
        index: usize,
        label: String,
        source: Option<Source>,
        paths: Vec<String>,
        content_secret: BTreeSet<String>,
        error: Option<String>,
    }
    let mut jobs = Vec::new();
    for (index, root) in workspace.roots.iter().enumerate() {
        if let Some(error) = &root.error {
            jobs.push(Job {
                index,
                label: root.label.clone(),
                source: None,
                paths: Vec::new(),
                content_secret: BTreeSet::new(),
                error: Some(error.clone()),
            });
        } else {
            jobs.push(Job {
                index,
                label: root.label.clone(),
                source: Some(root.source.clone()),
                paths: root.selected_paths(),
                content_secret: root
                    .files
                    .iter()
                    .filter(|entry| entry.content_secret)
                    .map(|entry| entry.rel_path.clone())
                    .collect(),
                error: None,
            });
        }
    }
    struct Outcome {
        index: usize,
        label: String,
        outcome: Option<Result<ReadResult, String>>,
        content_secret: BTreeSet<String>,
        error: Option<String>,
    }
    let mut results: Vec<Outcome> = Vec::new();
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for job in &jobs {
            handles.push(scope.spawn(move || {
                let outcome = match &job.source {
                    Some(source) if !job.paths.is_empty() => {
                        Some(source.read(&job.paths).map_err(|err| format!("{err:#}")))
                    }
                    _ => None,
                };
                Outcome {
                    index: job.index,
                    label: job.label.clone(),
                    outcome,
                    content_secret: job.content_secret.clone(),
                    error: job.error.clone(),
                }
            }));
        }
        for handle in handles {
            match handle.join() {
                Ok(item) => results.push(item),
                Err(_) => results.push(Outcome {
                    index: usize::MAX,
                    label: String::new(),
                    outcome: None,
                    content_secret: BTreeSet::new(),
                    error: Some("read failed".into()),
                }),
            }
        }
    });
    results.sort_by_key(|item| item.index);
    let mut issues = Vec::new();
    let mut root_data: Vec<RootData> = workspace
        .roots
        .iter()
        .map(|root| RootData {
            label: root.label.clone(),
            files: Vec::new(),
        })
        .collect();
    for item in results {
        let label = item.label;
        if let Some(error) = item.error {
            issues.push(format!("{label}: {error}"));
            continue;
        }
        let Some(outcome) = item.outcome else {
            continue;
        };
        let read = match outcome {
            Ok(read) => read,
            Err(error) => {
                issues.push(format!("{label}: {error}"));
                continue;
            }
        };
        let mut data_files = Vec::new();
        for (path, bytes) in read.files {
            if bytes.contains(&0) {
                issues.push(format!("{label}/{path}: skipped (contains NUL)"));
                continue;
            }
            match String::from_utf8(bytes) {
                Ok(content) => {
                    let marked = item.content_secret.contains(&path);
                    if marked || has_secret_content(&content) {
                        let (redacted, changed) = redact_secret_lines(&content);
                        if changed || marked {
                            issues
                                .push(format!("{label}/{path}: possible secret content redacted"));
                        }
                        data_files.push(FileData {
                            path,
                            content: redacted,
                        });
                    } else {
                        data_files.push(FileData { path, content });
                    }
                }
                Err(_) => issues.push(format!("{label}/{path}: skipped (invalid UTF-8)")),
            }
        }
        for path in read.missing {
            issues.push(format!("{label}/{path}: missing"));
        }
        if let Some(error) = read.error {
            issues.push(format!("{label}: {error}"));
        }
        if let Some(slot) = root_data.get_mut(item.index) {
            slot.files = data_files;
        }
    }
    let text = render(&root_data, &workspace.task, format);
    PackResult { text, issues }
}
