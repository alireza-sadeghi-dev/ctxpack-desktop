use std::fs;
use std::path::Path;

fn forbidden(c: char) -> bool {
    let code = c as u32;
    (0x2190..=0x21ff).contains(&code)
        || (0x2500..=0x27bf).contains(&code)
        || (0x2b00..=0x2bff).contains(&code)
        || code >= 0x1f000
}

#[test]
fn ui_has_no_icon_font_characters() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<_> = fs::read_dir(root.join("ui"))
        .unwrap()
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "slint"))
        .collect();
    files.push(root.join("src/gui.rs"));
    files.sort();
    let mut failures = Vec::new();
    for path in files {
        let text = fs::read_to_string(&path).unwrap();
        for (line, content) in text.lines().enumerate() {
            for c in content.chars().filter(|c| forbidden(*c)) {
                failures.push(format!(
                    "{}:{}: U+{:04X}",
                    path.display(),
                    line + 1,
                    c as u32
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "icon font characters found:\n{}",
        failures.join("\n")
    );
}
