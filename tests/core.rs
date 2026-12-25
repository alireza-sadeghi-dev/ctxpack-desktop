use ctxpack::config::{Config, Settings};
use ctxpack::project::{Project, Selection, TriState};
use ctxpack::source::{ParsedPath, Source};
use ctxpack::workspace::Workspace;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn local(path: &Path) -> ParsedPath {
    ParsedPath::Local(path.to_string_lossy().into_owned())
}

fn entry<'a>(project: &'a Project, rel: &str) -> &'a ctxpack::project::FileEntry {
    project.files.iter().find(|e| e.rel_path == rel).unwrap()
}

#[test]
fn nested_gitignore_and_show_ignored() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    write(root, ".gitignore", "*.log\nbuild/\n!important.log\n");
    write(root, "a.log", "ignored");
    write(root, "important.log", "kept");
    write(root, "build/out.txt", "ignored by dir");
    write(root, "sub/.gitignore", "ignored.txt\n!keep.log\n");
    write(root, "sub/ignored.txt", "ignored nested");
    write(root, "sub/keep.log", "unignored nested");
    write(root, "sub/ok.txt", "ok");
    let project = Project::new(
        Source::local(root),
        "root".into(),
        Selection::default(),
        &Settings::default(),
    );
    assert!(project.error.is_none());
    assert!(entry(&project, "a.log").ignored);
    assert!(!entry(&project, "important.log").ignored);
    assert!(entry(&project, "build/out.txt").ignored);
    assert!(entry(&project, "sub/ignored.txt").ignored);
    assert!(!entry(&project, "sub/keep.log").ignored);
    assert!(!entry(&project, "sub/ok.txt").ignored);

    let visible: Vec<&str> = project
        .visible_files("")
        .iter()
        .map(|e| e.rel_path.as_str())
        .collect();
    assert!(!visible.contains(&"a.log"));
    assert!(!visible.contains(&"build/out.txt"));
    assert!(visible.contains(&"important.log"));
    assert!(visible.contains(&"sub/keep.log"));

    let mut project = project;
    project.set_show_ignored(true);
    let visible: Vec<&str> = project
        .visible_files("")
        .iter()
        .map(|e| e.rel_path.as_str())
        .collect();
    assert!(visible.contains(&"a.log"));
    assert!(visible.contains(&"build/out.txt"));
    assert!(visible.contains(&"sub/ignored.txt"));
}

#[test]
fn secrets_are_marked_and_never_bulk_selected() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    for name in [
        "main.rs",
        ".env",
        ".env.local",
        ".env.example",
        "key.pem",
        "a.key",
        "cert.pfx",
        "id_rsa",
        "id_rsa.pub",
        "id_ed25519",
        "notes.txt",
    ] {
        write(root, name, "x");
    }
    let mut project = Project::new(
        Source::local(root),
        "root".into(),
        Selection::default(),
        &Settings::default(),
    );
    for secret in [
        ".env",
        ".env.local",
        "key.pem",
        "a.key",
        "cert.pfx",
        "id_rsa",
        "id_rsa.pub",
        "id_ed25519",
    ] {
        assert!(entry(&project, secret).secret, "{secret}");
    }
    assert!(!entry(&project, ".env.example").secret);
    assert!(!entry(&project, "notes.txt").secret);
    assert!(!entry(&project, "main.rs").secret);

    project.select_folder("");
    assert!(project.is_file_selected("main.rs"));
    assert!(!project.is_file_selected(".env"));
    assert_eq!(project.folder_state(""), TriState::Indeterminate);
    for secret in [
        ".env",
        ".env.local",
        "key.pem",
        "a.key",
        "cert.pfx",
        "id_rsa",
        "id_rsa.pub",
        "id_ed25519",
    ] {
        project.select_file(secret, true);
    }
    assert!(project.is_file_selected(".env"));
    assert_eq!(project.folder_state(""), TriState::Checked);
    project.select_file(".env", false);
    assert!(!project.is_file_selected(".env"));
    project.all_visible("", false);
    assert!(project.selected_paths().is_empty());
    project.all_visible("", true);
    assert!(project.is_file_selected("main.rs"));
    assert!(!project.is_file_selected(".env"));
}

#[test]
fn tri_state_and_partial_folder_expansion() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    write(root, "src/a.rs", "a");
    write(root, "src/sub/b.rs", "b");
    let mut project = Project::new(
        Source::local(root),
        "proj".into(),
        Selection::default(),
        &Settings::default(),
    );
    assert_eq!(project.folder_state("src"), TriState::Unchecked);
    project.select_file("src/a.rs", true);
    assert_eq!(project.folder_state("src"), TriState::Indeterminate);
    project.select_file("src/sub/b.rs", true);
    assert_eq!(project.folder_state("src"), TriState::Checked);
    project.select_file("src/sub/b.rs", false);
    assert_eq!(project.folder_state("src"), TriState::Indeterminate);
    project.toggle_folder("src");
    assert_eq!(project.folder_state("src"), TriState::Checked);
    project.toggle_folder("src");
    assert_eq!(project.folder_state("src"), TriState::Unchecked);
    assert!(project.selected_paths().is_empty());

    project.select_folder("src");
    project.toggle_folder("src/sub");
    assert_eq!(project.folder_state("src"), TriState::Indeterminate);
    assert!(project.is_file_selected("src/a.rs"));
    assert!(!project.is_file_selected("src/sub/b.rs"));
    project.toggle_folder("src/sub");
    assert_eq!(project.folder_state("src"), TriState::Checked);
    assert!(project.is_file_selected("src/sub/b.rs"));
}

#[test]
fn persisted_folder_selection_includes_new_files() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    write(root, "src/a.rs", "a");
    let mut workspace = Workspace::new(Settings::default());
    workspace.add_root(&local(root)).unwrap();
    workspace.roots[0].select_folder("src");
    let saved = workspace.to_saved();
    let config = Config {
        workspace: saved,
        ..Config::default()
    };
    let cfg_path = tmp.path().join("cfg/config.json");
    config.save_to(&cfg_path).unwrap();
    let loaded = Config::load_from(&cfg_path).unwrap();

    write(root, "src/new.rs", "new");
    workspace.refresh_all();
    let paths = workspace.roots[0].selected_paths();
    assert_eq!(paths, vec!["src/a.rs", "src/new.rs"]);

    let restored = Workspace::from_saved(&loaded.workspace, Settings::default());
    assert!(restored.roots[0].selection.folders.contains("src"));
    let paths = restored.roots[0].selected_paths();
    assert_eq!(paths, vec!["src/a.rs", "src/new.rs"]);
}

#[test]
fn label_collisions_and_stable_labels() {
    let tmp = tempdir().unwrap();
    let base = tmp.path();
    for rel in ["x/p/src", "y/p/src", "z/p/src", "n/src"] {
        fs::create_dir_all(base.join(rel)).unwrap();
        write(&base.join(rel), "f.txt", "x");
    }
    let mut workspace = Workspace::new(Settings::default());
    for rel in ["x/p/src", "y/p/src", "z/p/src"] {
        workspace.add_root(&local(&base.join(rel))).unwrap();
    }
    let labels: Vec<&str> = workspace.roots.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(labels, vec!["src", "p-src", "p-src-2"]);
    workspace.remove_root(0);
    let labels: Vec<&str> = workspace.roots.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(labels, vec!["p-src", "p-src-2"]);
    workspace.add_root(&local(&base.join("n/src"))).unwrap();
    let labels: Vec<&str> = workspace.roots.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(labels, vec!["p-src", "p-src-2", "src"]);
}

#[test]
fn overlapping_roots_are_rejected() {
    let tmp = tempdir().unwrap();
    let base = tmp.path();
    for rel in ["ws", "ws/sub", "other", "other/sub", "sibling"] {
        fs::create_dir_all(base.join(rel)).unwrap();
    }
    let mut workspace = Workspace::new(Settings::default());
    workspace.add_root(&local(&base.join("ws"))).unwrap();
    let err = workspace
        .add_root(&local(&base.join("ws/sub")))
        .unwrap_err();
    assert!(err.to_string().contains("overlaps"));
    assert!(workspace.add_root(&local(&base.join("ws"))).is_err());
    assert!(workspace.add_root(&local(&base.join("ws/../ws"))).is_err());
    workspace.add_root(&local(&base.join("other"))).unwrap();
    assert!(workspace.add_root(&local(&base.join("other/sub"))).is_err());
    workspace.add_root(&local(&base.join("sibling"))).unwrap();
    assert_eq!(workspace.roots.len(), 3);

    let mut wsl = Workspace::new(Settings::default());
    let a = ParsedPath::Wsl {
        distro: "Ubuntu".into(),
        path: "/home/u/proj".into(),
    };
    let b = ParsedPath::Wsl {
        distro: "Ubuntu".into(),
        path: "/home/u/proj/sub".into(),
    };
    let c = ParsedPath::Wsl {
        distro: "Ubuntu".into(),
        path: "/home/u".into(),
    };
    wsl.add_root(&a).unwrap();
    assert!(wsl.add_root(&b).is_err());
    assert!(wsl.add_root(&c).is_err());
}

#[test]
fn failed_root_keeps_selection_and_does_not_block_others() {
    let tmp = tempdir().unwrap();
    let a = tmp.path().join("a");
    let b = tmp.path().join("b");
    write(&a, "x.rs", "x");
    write(&b, "y.rs", "y");
    let mut workspace = Workspace::new(Settings::default());
    workspace.add_root(&local(&a)).unwrap();
    workspace.add_root(&local(&b)).unwrap();
    workspace.roots[0].select_folder("");
    workspace.roots[1].select_file("y.rs", true);
    let saved_selection = workspace.roots[0].selection.clone();
    fs::remove_dir_all(&a).unwrap();
    workspace.refresh_all();
    assert!(workspace.roots[0].error.is_some());
    assert_eq!(workspace.roots[0].selection, saved_selection);
    assert!(workspace.roots[0].files.is_empty());
    assert!(workspace.roots[1].error.is_none());
    assert!(workspace.roots[1].is_file_selected("y.rs"));
}

#[test]
fn filter_terms_are_anded_and_keep_parents() {
    let tmp = tempdir().unwrap();
    let root = tmp.path().join("root");
    write(&root, "src/main.rs", "main");
    write(&root, "docs/readme.md", "docs");
    let mut workspace = Workspace::new(Settings::default());
    workspace.add_root(&local(&root)).unwrap();
    assert!(Project::matches_filter(
        "alpha",
        "src/main.rs",
        "ALPHA main"
    ));
    assert!(Project::matches_filter("alpha", "src/main.rs", "src MAIN"));
    assert!(!Project::matches_filter(
        "alpha",
        "docs/readme.md",
        "src main"
    ));
    let rows = workspace.rows("main");
    let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, vec!["root", "src", "main.rs"]);
}

#[test]
fn workspace_rows_use_explorer_order() {
    let tmp = tempdir().unwrap();
    let root = tmp.path().join("root");
    write(&root, "README.md", "r");
    write(&root, "file10.txt", "10");
    write(&root, "file2.txt", "2");
    write(&root, "Beta/inside.txt", "b");
    write(&root, "alpha/inside.txt", "a");
    write(&root, "dir10/x.txt", "x");
    write(&root, "dir2/y.txt", "y");
    let mut workspace = Workspace::new(Settings::default());
    workspace.add_root(&local(&root)).unwrap();
    let rows = workspace.rows("");
    let paths: Vec<&str> = rows
        .iter()
        .filter(|row| !row.is_root)
        .map(|row| row.path.as_str())
        .collect();
    assert_eq!(
        paths,
        vec![
            "alpha",
            "alpha/inside.txt",
            "Beta",
            "Beta/inside.txt",
            "dir2",
            "dir2/y.txt",
            "dir10",
            "dir10/x.txt",
            "file2.txt",
            "file10.txt",
            "README.md",
        ]
    );
}
