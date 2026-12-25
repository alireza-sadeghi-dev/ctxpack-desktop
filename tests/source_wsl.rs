use ctxpack::source::Source;
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::tempdir;

fn wsl_prefix_free(root: &Path) -> Source {
    Source::wsl_with_prefix("Test", &root.to_string_lossy(), Vec::new())
}

#[test]
fn local_and_wsl_list_space_persian_and_pruning() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("با فاصله")).unwrap();
    fs::create_dir_all(root.join("node_modules")).unwrap();
    fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
    fs::write(root.join("با فاصله/فایل من.txt"), "سلام").unwrap();
    fs::write(root.join(".gitignore"), "*.log\n").unwrap();
    fs::write(root.join("picture.png"), [0u8, 1, 2]).unwrap();
    fs::write(root.join("node_modules/x.js"), "x").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.join("src/main.rs"), root.join("link.txt")).unwrap();

    let excluded = vec!["node_modules".to_string(), "target".to_string()];
    for source in [Source::local(root), wsl_prefix_free(root)] {
        let listed = source.list(&excluded).unwrap();
        let paths: Vec<&str> = listed.iter().map(|(p, _)| p.as_str()).collect();
        assert!(paths.contains(&"src/main.rs"));
        assert!(paths.contains(&"با فاصله/فایل من.txt"));
        assert!(paths.contains(&".gitignore"));
        assert!(paths.contains(&"picture.png"));
        assert!(!paths.contains(&"node_modules/x.js"));
        #[cfg(unix)]
        assert!(!paths.contains(&"link.txt"));
        let persian = listed
            .iter()
            .find(|(p, _)| p == "با فاصله/فایل من.txt")
            .unwrap();
        assert_eq!(persian.1, "سلام".len() as u64);
    }
}

#[test]
fn wsl_tar_read_returns_files_and_reports_missing() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("با فاصله")).unwrap();
    fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
    fs::write(root.join("با فاصله/فایل من.txt"), "سلام").unwrap();
    let source = wsl_prefix_free(root);

    let ok = source
        .read(&["src/main.rs".into(), "با فاصله/فایل من.txt".into()])
        .unwrap();
    assert!(ok.missing.is_empty());
    assert!(ok.error.is_none());
    assert_eq!(ok.files.len(), 2);
    let main = ok.files.iter().find(|(p, _)| p == "src/main.rs").unwrap();
    assert_eq!(main.1, b"fn main() {}");
    let persian = ok
        .files
        .iter()
        .find(|(p, _)| p == "با فاصله/فایل من.txt")
        .unwrap();
    assert_eq!(persian.1, "سلام".as_bytes());

    let partial = source
        .read(&["src/main.rs".into(), "missing.txt".into()])
        .unwrap();
    assert_eq!(partial.files.len(), 1);
    assert_eq!(partial.files[0].0, "src/main.rs");
    assert_eq!(partial.missing, vec!["missing.txt".to_string()]);
    assert!(partial.error.is_some());
}

fn git(dir: &Path, args: &[&str]) -> std::process::Output {
    let output = Command::new("git")
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

#[test]
fn git_changed_does_not_run_repo_fsmonitor() {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempdir().unwrap();
        let root = tmp.path();
        let source = wsl_prefix_free(root);
        git(root, &["init", "-q"]);
        fs::write(root.join("a.txt"), "a").unwrap();
        git(root, &["add", "a.txt"]);
        git(root, &["commit", "-q", "-m", "init"]);
        let marker = root.join("pwned");
        let script = root.join("evil.sh");
        fs::write(
            &script,
            format!("#!/bin/sh\ntouch '{}'\nprintf '\\n'\n", marker.display()),
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        git(
            root,
            &["config", "core.fsmonitor", &script.to_string_lossy()],
        );
        fs::write(root.join("a.txt"), "changed").unwrap();
        for source in [Source::local(root), source] {
            let _ = fs::remove_file(&marker);
            let changed = source.git_changed().unwrap();
            assert!(changed.contains(&"a.txt".to_string()), "{changed:?}");
            assert!(!marker.exists(), "repository fsmonitor executed");
        }
    }
}

#[test]
fn git_changed_untracked_diff_and_no_repo() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let source = wsl_prefix_free(root);
    let err = source.git_changed().unwrap_err();
    assert!(err.to_string().contains("not a git repository"));

    git(root, &["init", "-q"]);
    fs::write(root.join("a.txt"), "a").unwrap();
    fs::write(root.join("b.txt"), "b").unwrap();
    fs::write(root.join(".gitignore"), "ignored.txt\n").unwrap();
    fs::write(root.join("ignored.txt"), "ignored").unwrap();
    let changed = source.git_changed().unwrap();
    assert!(changed.contains(&"a.txt".to_string()));
    assert!(changed.contains(&"b.txt".to_string()));
    assert!(!changed.contains(&"ignored.txt".to_string()));

    git(root, &["add", "a.txt", "b.txt", ".gitignore"]);
    git(root, &["commit", "-q", "-m", "init"]);
    fs::write(root.join("a.txt"), "changed").unwrap();
    fs::write(root.join("c.txt"), "new").unwrap();
    let changed = source.git_changed().unwrap();
    assert_eq!(changed, vec!["a.txt".to_string(), "c.txt".to_string()]);
}
