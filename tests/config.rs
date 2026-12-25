use ctxpack::config::{Config, SavedRoot, SavedWorkspace, Settings};
use ctxpack::pack::Format;
use ctxpack::project::Selection;
use std::fs;
use tempfile::tempdir;

#[test]
fn defaults_match_spec() {
    let settings = Settings::default();
    assert_eq!(
        settings.excluded_dirs,
        vec![".git", "node_modules", "target", ".venv", "__pycache__"]
    );
    assert_eq!(settings.max_file_kb, 256);
    assert_eq!(settings.max_file_bytes(), 256 * 1024);
    assert!(settings.token_budget > 0);
}

#[test]
fn save_and_load_roundtrip() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("ctxpack/config.json");
    let mut config = Config::default();
    config.settings.max_file_kb = 128;
    config.settings.excluded_dirs.push("dist".into());
    let mut selection = Selection::default();
    selection.folders.insert("src".into());
    selection.files.insert("README.md".into());
    let preset = SavedWorkspace {
        roots: vec![SavedRoot {
            path: "/home/u/proj".into(),
            distro: Some("Ubuntu".into()),
            label: "proj".into(),
            selection: selection.clone(),
        }],
        task: "preset task".into(),
        format: Format::Xml,
    };
    config.presets.insert("mine".into(), preset);
    config.workspace = SavedWorkspace {
        roots: vec![SavedRoot {
            path: "/tmp/local".into(),
            distro: None,
            label: "local".into(),
            selection,
        }],
        task: "do it".into(),
        format: Format::Markdown,
    };
    config.save_to(&path).unwrap();
    assert!(path.exists());
    assert!(!tmp.path().join("ctxpack/config.json.tmp").exists());
    let loaded = Config::load_from(&path).unwrap();
    assert_eq!(loaded, config);
    assert_eq!(loaded.presets["mine"].format, Format::Xml);
}

#[test]
fn corrupt_config_is_moved_to_bak() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("config.json");
    fs::write(&path, b"{ not valid json").unwrap();
    let loaded = Config::load_from(&path).unwrap();
    assert_eq!(loaded, Config::default());
    assert!(!path.exists());
    let bak = tmp.path().join("config.json.bak");
    assert_eq!(fs::read_to_string(&bak).unwrap(), "{ not valid json");
    let missing = Config::load_from(&tmp.path().join("nope.json")).unwrap();
    assert_eq!(missing, Config::default());
}

#[test]
fn recent_folders_are_deduped_and_capped() {
    let mut config = Config::default();
    for i in 0..12 {
        config.add_recent(format!("/p/{i}"));
    }
    assert_eq!(config.recent.len(), 10);
    assert_eq!(config.recent.first().unwrap(), "/p/11");
    assert_eq!(config.recent.last().unwrap(), "/p/2");
    config.add_recent("/p/5".into());
    assert_eq!(config.recent.len(), 10);
    assert_eq!(config.recent.first().unwrap(), "/p/5");
    assert_eq!(config.recent.iter().filter(|p| *p == "/p/5").count(), 1);
    config.add_recent("  ".into());
    assert_eq!(config.recent.len(), 10);
}
