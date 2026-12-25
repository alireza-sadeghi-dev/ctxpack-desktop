use std::collections::BTreeMap;

pub fn longest_backticks(text: &str) -> usize {
    let mut longest = 0;
    let mut run = 0;
    for ch in text.chars() {
        if ch == '`' {
            run += 1;
            if run > longest {
                longest = run;
            }
        } else {
            run = 0;
        }
    }
    longest
}

pub fn fence_for(content: &str) -> String {
    let len = longest_backticks(content).saturating_add(1).max(3);
    "`".repeat(len)
}

pub fn build_tree(paths: &[String]) -> String {
    #[derive(Default)]
    struct Node {
        dirs: BTreeMap<String, Node>,
        files: BTreeMap<String, ()>,
    }
    impl Node {
        fn render(&self, depth: usize, out: &mut String) {
            for (name, child) in &self.dirs {
                for _ in 0..depth {
                    out.push_str("  ");
                }
                out.push_str(name);
                out.push_str("/\n");
                child.render(depth + 1, out);
            }
            for name in self.files.keys() {
                for _ in 0..depth {
                    out.push_str("  ");
                }
                out.push_str(name);
                out.push('\n');
            }
        }
    }
    let mut root = Node::default();
    for path in paths {
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        if parts.is_empty() {
            continue;
        }
        let mut node = &mut root;
        let last = parts.len().saturating_sub(1);
        for part in parts.iter().take(last) {
            node = node.dirs.entry((*part).to_string()).or_default();
        }
        if let Some(name) = parts.get(last) {
            node.files.insert((*name).to_string(), ());
        }
    }
    let mut out = String::new();
    root.render(0, &mut out);
    out
}

pub fn language_for(path: &str) -> &'static str {
    let name = path.rsplit('/').next().unwrap_or(path);
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase());
    match ext.as_deref() {
        Some("rs") => "rust",
        Some("ts") => "ts",
        Some("tsx") => "tsx",
        Some("js") => "js",
        Some("jsx") => "jsx",
        Some("py") => "python",
        Some("json") => "json",
        Some("toml") => "toml",
        Some("md") => "markdown",
        Some("html") => "html",
        Some("css") => "css",
        Some("sh") => "bash",
        Some("c") => "c",
        Some("h") => "c",
        Some("cpp") | Some("cc") | Some("hpp") => "cpp",
        Some("java") => "java",
        Some("go") => "go",
        Some("rb") => "ruby",
        Some("yml") | Some("yaml") => "yaml",
        Some("xml") => "xml",
        Some("sql") => "sql",
        _ => "",
    }
}
