use ctxpack::config::{Config, SavedRoot, SavedWorkspace};
use ctxpack::pack::Format;
use ctxpack::project::Selection;
use std::fs;
use std::process::Command;
use tempfile::tempdir;

fn cli(config_home: &std::path::Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ctxpack-cli"));
    cmd.env("XDG_CONFIG_HOME", config_home);
    cmd
}

fn fixture(dir: &std::path::Path) {
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::create_dir_all(dir.join("ignored_dir")).unwrap();
    fs::write(dir.join("src/main.rs"), "fn main() {}\n").unwrap();
    fs::write(dir.join("README.md"), "# hello\n").unwrap();
    fs::write(dir.join(".gitignore"), "*.log\nignored_dir/\n").unwrap();
    fs::write(dir.join("debug.log"), "no\n").unwrap();
    fs::write(dir.join("ignored_dir/x.txt"), "no\n").unwrap();
    fs::write(dir.join(".env"), "SECRET=1\n").unwrap();
    fs::write(dir.join(".npmrc"), "//registry/:_authToken=abc12345\n").unwrap();
    fs::write(dir.join("picture.png"), [0x89, 0x50, 0x4e, 0x47]).unwrap();
    fs::write(dir.join("big.txt"), "x".repeat(257 * 1024)).unwrap();
    fs::write(dir.join("نام من.txt"), "سلام\n").unwrap();
}

#[test]
fn pack_paths_selects_only_text_non_ignored_non_secret() {
    let tmp = tempdir().unwrap();
    let root = tmp.path().join("proj");
    fixture(&root);
    let config_home = tmp.path().join("config");
    let output = cli(&config_home).arg("pack").arg(&root).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.starts_with("# proj\n"));
    assert!(stdout.contains("### src/main.rs\n```rust\nfn main() {}\n```\n"));
    assert!(stdout.contains("### README.md\n"));
    assert!(stdout.contains("### .gitignore\n"));
    assert!(stdout.contains("### نام من.txt\n```\nسلام\n```\n"));
    for excluded in [
        ".env",
        ".npmrc",
        "debug.log",
        "ignored_dir/x.txt",
        "picture.png",
        "big.txt",
    ] {
        assert!(
            !stdout.contains(excluded),
            "unexpected {excluded} in output"
        );
    }
    assert!(!stdout.contains("## Task"));
}

#[test]
fn pack_supports_xml_and_output_file() {
    let tmp = tempdir().unwrap();
    let root = tmp.path().join("proj");
    fixture(&root);
    let config_home = tmp.path().join("config");
    let out_file = tmp.path().join("out.xml");
    let output = cli(&config_home)
        .args(["pack"])
        .arg(&root)
        .args(["--format", "xml", "-o"])
        .arg(&out_file)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stdout.is_empty());
    let xml = fs::read_to_string(&out_file).unwrap();
    assert!(xml.starts_with("<project name=\"proj\">\n"));
    assert!(xml.contains("<file path=\"src/main.rs\">\nfn main() {}\n</file>\n"));
    assert!(xml.contains("<file path=\"نام من.txt\">\nسلام\n</file>\n"));
    assert!(!xml.contains("<task>"));
    assert!(!xml.contains(".env"));
}

#[test]
fn pack_preset_uses_saved_selection_task_and_format() {
    let tmp = tempdir().unwrap();
    let root = tmp.path().join("proj");
    fixture(&root);
    let config_home = tmp.path().join("config");
    let mut selection = Selection::default();
    selection.folders.insert("src".into());
    let mut config = Config::default();
    config.presets.insert(
        "demo".into(),
        SavedWorkspace {
            roots: vec![SavedRoot {
                path: root.to_string_lossy().into_owned(),
                distro: None,
                label: "prj".into(),
                selection,
            }],
            task: "Please review".into(),
            format: Format::Xml,
        },
    );
    config
        .save_to(&config_home.join("ctxpack/config.json"))
        .unwrap();

    let output = cli(&config_home)
        .args(["pack", "--preset", "demo"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let xml = String::from_utf8(output.stdout).unwrap();
    assert!(xml.starts_with("<project name=\"prj\">\n"));
    assert!(xml.contains("<file path=\"src/main.rs\">"));
    assert!(!xml.contains("README.md"));
    assert!(xml.contains("<task>\nPlease review\n</task>"));
    assert!(!xml.contains(".gitignore"));

    let output = cli(&config_home)
        .args(["pack", "--preset", "demo", "--format", "md"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let md = String::from_utf8(output.stdout).unwrap();
    assert!(md.starts_with("# prj\n"));
    assert!(md.contains("### src/main.rs\n"));
    assert!(md.contains("## Task\nPlease review\n"));
    assert!(!md.contains(".gitignore"));
}

#[test]
fn pack_marks_content_secrets_and_warns() {
    let tmp = tempdir().unwrap();
    let root = tmp.path().join("proj");
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.rs"),
        "const DB_PASSWORD: &str = \"hunter2\";\nfn main() {}\n",
    )
    .unwrap();
    fs::write(root.join("config.toml"), "token = \"abc12345\"\n").unwrap();
    fs::write(root.join("notes.txt"), "hello\n").unwrap();
    let config_home = tmp.path().join("config");
    let output = cli(&config_home).arg("pack").arg(&root).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stdout.contains("### notes.txt\n"));
    assert!(!stdout.contains("hunter2"));
    assert!(!stdout.contains("abc12345"));
    assert!(!stdout.contains("### main.rs"));
    assert!(!stdout.contains("### config.toml"));
    assert!(stderr.contains("main.rs"), "{stderr}");
    assert!(stderr.contains("config.toml"), "{stderr}");
    assert!(stderr.contains("possible secret content"), "{stderr}");
}

#[test]
fn pack_preset_strips_saved_secret_and_ignored_selections() {
    let tmp = tempdir().unwrap();
    let root = tmp.path().join("proj");
    fixture(&root);
    let config_home = tmp.path().join("config");
    let mut selection = Selection::default();
    for path in [".env", ".npmrc", "debug.log", "README.md"] {
        selection.files.insert(path.into());
    }
    let mut config = Config::default();
    config.presets.insert(
        "leaky".into(),
        SavedWorkspace {
            roots: vec![SavedRoot {
                path: root.to_string_lossy().into_owned(),
                distro: None,
                label: "prj".into(),
                selection,
            }],
            task: String::new(),
            format: Format::Markdown,
        },
    );
    config
        .save_to(&config_home.join("ctxpack/config.json"))
        .unwrap();
    let output = cli(&config_home)
        .args(["pack", "--preset", "leaky"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stdout.contains("### README.md\n"));
    assert!(!stdout.contains(".env"));
    assert!(!stdout.contains("SECRET=1"));
    assert!(!stdout.contains("abc12345"));
    assert!(!stdout.contains("debug.log"));
    assert!(stderr.contains("removed secret/ignored"), "{stderr}");
    assert!(stderr.contains(".env"), "{stderr}");
    assert!(stderr.contains(".npmrc"), "{stderr}");
}

#[test]
fn pack_rejects_bad_arguments_and_missing_preset() {
    let tmp = tempdir().unwrap();
    let config_home = tmp.path().join("config");
    let output = cli(&config_home).args(["pack"]).output().unwrap();
    assert!(!output.status.success());

    let output = cli(&config_home)
        .args(["pack", "--preset", "missing"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("not found"), "{stderr}");

    let output = cli(&config_home)
        .args(["pack", "a", "--preset", "x"])
        .output()
        .unwrap();
    assert!(!output.status.success());
}
