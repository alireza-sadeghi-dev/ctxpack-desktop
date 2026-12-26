use ctxpack::config::{SavedRoot, SavedWorkspace, Settings};
use ctxpack::pack::Format;
use ctxpack::project::{Project, Selection, TriState, has_secret_content};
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
fn secrets_are_marked_and_never_bulk_selected() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let secret_files = [
        ".env",
        ".env.local",
        "key.pem",
        "a.key",
        "cert.pfx",
        "id_rsa",
        "id_rsa.pub",
        "id_ed25519",
        ".npmrc",
        ".netrc",
        ".git-credentials",
        ".pgpass",
        ".s3cfg",
        ".htpasswd",
        ".envrc",
        ".docker/config.json",
        ".aws/credentials",
        ".aws/config",
        ".kube/config",
        "credentials",
        "credentials.json",
        "service-account-prod.json",
        "cert.p12",
        "cert.p8",
        "store.jks",
        "store.keystore",
        "putty.ppk",
        "terraform.tfstate",
        "prod.tfvars",
        "secret.asc",
        "secret.gpg",
        "id_ecdsa",
        "id_dsa",
    ];
    for name in [
        "main.rs",
        ".env.example",
        "id_ecdsa.pub",
        "config.json",
        "notes.txt",
    ]
    .into_iter()
    .chain(secret_files)
    {
        write(root, name, "x");
    }
    let mut project = Project::new(
        Source::local(root),
        "root".into(),
        Selection::default(),
        &Settings::default(),
    );
    for secret in secret_files {
        assert!(entry(&project, secret).secret, "{secret}");
    }
    assert!(!entry(&project, ".env.example").secret);
    assert!(!entry(&project, "id_ecdsa.pub").secret);
    assert!(!entry(&project, "config.json").secret);
    assert!(!entry(&project, "notes.txt").secret);
    assert!(!entry(&project, "main.rs").secret);

    project.select_folder("");
    assert!(project.is_file_selected("main.rs"));
    assert!(!project.is_file_selected(".env"));
    assert!(!project.is_file_selected(".npmrc"));
    assert_eq!(project.folder_state(""), TriState::Indeterminate);
    for secret in secret_files {
        project.select_file(secret, true);
    }
    assert!(project.is_file_selected(".env"));
    assert!(project.is_file_selected(".npmrc"));
    assert_eq!(project.folder_state(""), TriState::Checked);
    project.select_file(".env", false);
    assert!(!project.is_file_selected(".env"));
    project.all_visible("", false);
    assert!(project.selected_paths().is_empty());
    project.all_visible("", true);
    assert!(project.is_file_selected("main.rs"));
    assert!(!project.is_file_selected(".env"));
    assert!(!project.is_file_selected(".npmrc"));
}

#[test]
fn content_secrets_are_marked_and_redacted() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "main.rs",
        "const DB_PASSWORD: &str = \"hunter2\";\nfn main() {}\n",
    );
    write(root, "config.toml", "token = \"abc12345\"\n");
    write(
        root,
        "keynotes.txt",
        "-----BEGIN PRIVATE KEY-----\nMIIEow\n-----END PRIVATE KEY-----\n",
    );
    write(root, "notes.txt", "hello\n");
    let mut workspace = Workspace::new(Settings::default());
    workspace.add_root(&local(root)).unwrap();
    let project = &workspace.roots[0];
    assert!(entry(project, "main.rs").secret);
    assert!(entry(project, "main.rs").content_secret);
    assert!(entry(project, "config.toml").secret);
    assert!(entry(project, "keynotes.txt").secret);
    assert!(!entry(project, "notes.txt").secret);
    workspace.roots[0].all_visible("", true);
    assert!(workspace.roots[0].is_file_selected("notes.txt"));
    assert!(!workspace.roots[0].is_file_selected("main.rs"));
    workspace.roots[0].select_file("main.rs", true);
    let packed = ctxpack::pack::pack_workspace(&workspace, Format::Markdown);
    assert!(!packed.text.contains("hunter2"));
    assert!(packed.text.contains("[REDACTED: possible secret]"));
    assert!(packed.issues.iter().any(|issue| issue.contains("main.rs")));
}

#[test]
fn content_secret_detection_avoids_code_false_positives() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "main.rs",
        "struct Auth { token: String, password: &'static str }\nlet tokenizer = 1;\n",
    );
    write(root, "notes.txt", "let token = get_token();\n");
    write(
        root,
        "leak.txt",
        &format!("const API_KEY: &str = \"{}abcdefghijklmnop\";\n", "ghp_"),
    );
    let project = Project::new(
        Source::local(root),
        "root".into(),
        Selection::default(),
        &Settings::default(),
    );
    assert!(!entry(&project, "main.rs").secret);
    assert!(!entry(&project, "notes.txt").secret);
    assert!(entry(&project, "leak.txt").secret);
}

#[test]
fn repository_lock_files_are_not_flagged_as_content_secrets() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for name in ["Cargo.lock", "skills-lock.json"] {
        let text = fs::read_to_string(root.join(name)).unwrap();
        assert!(!has_secret_content(&text), "{name}");
    }
}

#[test]
fn content_secret_detection_avoids_fields_inline_headers_short_values_and_urls() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "fields.rs",
        "content_secret: root\nsecret: entry.secret\nlet token_len = rest;\n",
    );
    write(
        root,
        "inline.txt",
        "let header = \"-----BEGIN PRIVATE KEY-----\";\n",
    );
    write(root, "values.txt", "password = root\ntoken = abc.def\n");
    write(
        root,
        "url.txt",
        "const endpoint = \"https://example.com/AbCdEfGh12345678IjKlMnOp90123456\";\n",
    );
    write(
        root,
        "entropy.txt",
        &format!(
            "let value = \"{}{}\";\n",
            "AbCdEfGh12345678", "IjKlMnOp90123456"
        ),
    );
    write(root, "quoted.txt", "password = \"abc.def\"\n");
    let project = Project::new(
        Source::local(root),
        "root".into(),
        Selection::default(),
        &Settings::default(),
    );
    for name in ["fields.rs", "inline.txt", "values.txt", "url.txt"] {
        assert!(!entry(&project, name).secret, "{name}");
    }
    for name in ["entropy.txt", "quoted.txt"] {
        assert!(entry(&project, name).secret, "{name}");
    }
}

#[test]
fn show_ignored_does_not_bulk_select_ignored() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    write(root, ".gitignore", "ignored.txt\n");
    write(root, "ignored.txt", "secret ignored");
    write(root, "keep.rs", "keep");
    write(root, "sub/a.rs", "nested");
    let mut project = Project::new(
        Source::local(root),
        "root".into(),
        Selection::default(),
        &Settings::default(),
    );
    project.set_show_ignored(true);
    project.all_visible("", true);
    assert!(project.is_file_selected("keep.rs"));
    assert!(project.is_file_selected("sub/a.rs"));
    assert!(!project.is_file_selected("ignored.txt"));
    assert_eq!(project.folder_state(""), TriState::Checked);
    project.all_visible("", false);
    project.select_folder("");
    assert!(project.is_file_selected("sub/a.rs"));
    assert!(!project.is_file_selected("ignored.txt"));
    project.select_file("ignored.txt", true);
    assert!(project.is_file_selected("ignored.txt"));
}

#[test]
fn restored_selection_strips_secret_ignored_and_missing_files() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    write(root, ".gitignore", "ignored.txt\n");
    write(root, "ignored.txt", "no");
    write(root, "main.rs", "fn main() {}\n");
    write(root, ".env", "SECRET=1\n");
    write(root, ".npmrc", "//registry/:_authToken=abc123\n");
    let mut selection = Selection::default();
    for path in ["main.rs", ".env", ".npmrc", "ignored.txt", "missing.txt"] {
        selection.files.insert(path.into());
    }
    let saved = SavedWorkspace {
        roots: vec![SavedRoot {
            path: root.to_string_lossy().into_owned(),
            distro: None,
            label: "root".into(),
            selection,
        }],
        task: String::new(),
        format: Format::Markdown,
    };
    let (workspace, stripped) = Workspace::from_saved_checked(&saved, Settings::default());
    let files: Vec<&String> = workspace.roots[0].selection.files.iter().collect();
    assert_eq!(files, vec!["main.rs"]);
    for path in [".env", ".npmrc", "ignored.txt", "missing.txt"] {
        assert!(
            stripped.iter().any(|item| item.ends_with(path)),
            "{path} not stripped: {stripped:?}"
        );
    }
    let mut workspace = workspace;
    workspace.roots[0].select_file(".env", true);
    let saved = workspace.to_saved();
    assert!(!saved.roots[0].selection.files.contains(".env"));
}
