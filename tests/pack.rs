use ctxpack::config::Settings;
use ctxpack::pack::{
    FileData, Format, RootData, fence_for, longest_backticks, pack_workspace, render,
};
use ctxpack::source::ParsedPath;
use ctxpack::workspace::Workspace;
use std::fs;
use tempfile::tempdir;

fn sample_roots() -> Vec<RootData> {
    vec![RootData {
        label: "alpha".into(),
        files: vec![
            FileData {
                path: "src/main.rs".into(),
                content: "fn main() {\n    println!(\"hi\");\n}\n".into(),
            },
            FileData {
                path: "README.md".into(),
                content: "hello".into(),
            },
        ],
    }]
}

#[test]
fn golden_markdown_output() {
    let text = render(&sample_roots(), "Summarize this.", Format::Markdown);
    let expected = r#"# alpha
## Tree
```
src/
  main.rs
README.md
```
## Files
### src/main.rs
```rust
fn main() {
    println!("hi");
}
```
### README.md
```markdown
hello
```
## Task
Summarize this.
"#;
    assert_eq!(text, expected);
}

#[test]
fn golden_xml_output() {
    let text = render(&sample_roots(), "Summarize this.", Format::Xml);
    let expected = r#"<project name="alpha">
<tree>
src/
  main.rs
README.md
</tree>
<file path="src/main.rs">
fn main() {
    println!("hi");
}
</file>
<file path="README.md">
hello
</file>
<task>
Summarize this.
</task>
</project>
"#;
    assert_eq!(text, expected);
}

#[test]
fn path_prefixes_with_one_and_two_roots() {
    let one = render(&sample_roots(), "", Format::Markdown);
    assert!(one.contains("### src/main.rs\n"));
    assert!(one.contains("### README.md\n"));
    assert!(!one.contains("alpha/src/main.rs"));
    assert!(!one.contains("## Task"));

    let roots = vec![
        RootData {
            label: "alpha".into(),
            files: vec![FileData {
                path: "src/main.rs".into(),
                content: "a".into(),
            }],
        },
        RootData {
            label: "beta".into(),
            files: vec![FileData {
                path: "src/main.rs".into(),
                content: "b".into(),
            }],
        },
    ];
    let md = render(&roots, "", Format::Markdown);
    let alpha_pos = md.find("### alpha/src/main.rs").unwrap();
    let beta_pos = md.find("### beta/src/main.rs").unwrap();
    assert!(alpha_pos < beta_pos);
    assert!(md.contains("alpha/\n  src/\n    main.rs\n"));
    assert!(md.contains("beta/\n  src/\n    main.rs\n"));

    let xml = render(&roots, "", Format::Xml);
    assert!(xml.contains("<project name=\"alpha, beta\">"));
    assert!(xml.contains("<file path=\"alpha/src/main.rs\">"));
    assert!(xml.contains("<file path=\"beta/src/main.rs\">"));
    assert!(!xml.contains("<task>"));

    let reversed = vec![roots[1].clone(), roots[0].clone()];
    let md = render(&reversed, "", Format::Markdown);
    let beta_pos = md.find("### beta/src/main.rs").unwrap();
    let alpha_pos = md.find("### alpha/src/main.rs").unwrap();
    assert!(beta_pos < alpha_pos);
    let beta_tree = md.find("beta/\n").unwrap();
    let alpha_tree = md.find("alpha/\n").unwrap();
    assert!(beta_tree < alpha_tree);
}

#[test]
fn output_uses_explorer_order_in_tree_and_files() {
    let roots = vec![RootData {
        label: "proj".into(),
        files: [
            "README.md",
            "file10.txt",
            "file2.txt",
            "src/main.rs",
            "src/lib.rs",
        ]
        .into_iter()
        .map(|path| FileData {
            path: path.into(),
            content: path.into(),
        })
        .collect(),
    }];
    let md = render(&roots, "", Format::Markdown);
    assert!(md.contains("```\nsrc/\n  lib.rs\n  main.rs\nfile2.txt\nfile10.txt\nREADME.md\n```\n"));
    let headings: Vec<&str> = md
        .lines()
        .filter_map(|line| line.strip_prefix("### "))
        .collect();
    assert_eq!(
        headings,
        vec![
            "src/lib.rs",
            "src/main.rs",
            "file2.txt",
            "file10.txt",
            "README.md",
        ]
    );
}

#[test]
fn fences_cover_backtick_runs() {
    assert_eq!(longest_backticks("no ticks"), 0);
    assert_eq!(longest_backticks("a ``` b ````"), 4);
    assert_eq!(fence_for("plain"), "```");
    assert_eq!(fence_for("a ``` b"), "````");
    assert_eq!(fence_for("````"), "`````");
    let roots = vec![RootData {
        label: "one".into(),
        files: vec![FileData {
            path: "doc.md".into(),
            content: "before\n```\ncode\n```\nafter\n".into(),
        }],
    }];
    let md = render(&roots, "", Format::Markdown);
    assert!(md.contains("````markdown\nbefore\n```\ncode\n```\nafter\n````\n"));
}

#[test]
fn pack_reads_fresh_and_names_skipped_files() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("good.txt"), "ok").unwrap();
    fs::write(root.join("invalid.txt"), [0xff, 0xfe]).unwrap();
    fs::write(root.join("nul.txt"), b"a\0b").unwrap();
    fs::write(root.join("gone.txt"), "bye").unwrap();
    let mut workspace = Workspace::new(Settings::default());
    workspace
        .add_root(&ParsedPath::Local(root.to_string_lossy().into_owned()))
        .unwrap();
    workspace.roots[0].select_folder("");
    fs::remove_file(root.join("gone.txt")).unwrap();
    fs::write(root.join("good.txt"), "updated").unwrap();
    let result = pack_workspace(&workspace, Format::Markdown);
    assert!(result.text.contains("updated"));
    assert!(!result.text.contains("a\0b"));
    assert!(result.issues.iter().any(|s| s.contains("invalid.txt")));
    assert!(result.issues.iter().any(|s| s.contains("nul.txt")));
    assert!(result.issues.iter().any(|s| s.contains("gone.txt")));
}
