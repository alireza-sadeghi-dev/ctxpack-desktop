use ctxpack::config::Settings;
use ctxpack::source::ParsedPath;
use ctxpack::workspace::Workspace;
use std::fs;
use std::time::{Duration, Instant};
use tempfile::tempdir;

#[test]
fn list_and_tree_20000_files_under_3s() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    for dir_index in 0..200 {
        let dir = root.join(format!("dir{dir_index:03}"));
        fs::create_dir_all(&dir).unwrap();
        for file_index in 0..100 {
            fs::write(
                dir.join(format!("file{file_index:03}.rs")),
                "fn main() {}\n",
            )
            .unwrap();
        }
    }
    let start = Instant::now();
    let mut workspace = Workspace::new(Settings::default());
    workspace
        .add_root(&ParsedPath::Local(root.to_string_lossy().into_owned()))
        .unwrap();
    let rows = workspace.rows("");
    let elapsed = start.elapsed();
    assert_eq!(workspace.roots[0].files.len(), 20_000);
    assert_eq!(rows.len(), 20_201);
    assert!(
        elapsed < Duration::from_secs(3),
        "list + tree took {elapsed:?}"
    );

    let select_start = Instant::now();
    workspace.roots[0].all_visible("", true);
    assert_eq!(workspace.roots[0].selected_paths().len(), 20_000);
    let rows = workspace.rows("");
    assert_eq!(rows[0].check, ctxpack::project::TriState::Checked);
    assert!(
        select_start.elapsed() < Duration::from_secs(3),
        "select + tree took {:?}",
        select_start.elapsed()
    );
}
