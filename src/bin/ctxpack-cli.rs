use anyhow::{Context, Result, bail};
use ctxpack::config::{Config, Settings};
use ctxpack::pack::{Format, pack_workspace};
use ctxpack::source::{Source, list_distros, parse_cli_path};
use ctxpack::workspace::Workspace;
use std::io::Write;

struct PackArgs {
    paths: Vec<String>,
    format: Option<Format>,
    output: Option<String>,
    preset: Option<String>,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match run(&args) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("ctxpack-cli: {err:#}");
            1
        }
    };
    std::process::exit(code);
}

fn run(args: &[String]) -> Result<i32> {
    let Some(command) = args.first() else {
        bail!("usage: ctxpack-cli <distros|pack|selftest-wsl> ...");
    };
    match command.as_str() {
        "distros" => {
            if args.len() > 1 {
                bail!("distros takes no arguments");
            }
            for distro in list_distros()? {
                if distro.default {
                    println!("* {}", distro.name);
                } else {
                    println!("  {}", distro.name);
                }
            }
            Ok(0)
        }
        "pack" => {
            pack_command(&args[1..])?;
            Ok(0)
        }
        "selftest-wsl" => selftest_command(&args[1..]),
        "-h" | "--help" => {
            println!(
                "usage:\n  ctxpack-cli distros\n  ctxpack-cli pack <path>... [--format md|xml] [-o FILE]\n  ctxpack-cli pack --preset NAME [--format md|xml] [-o FILE]\n  ctxpack-cli selftest-wsl [--distro NAME]"
            );
            Ok(0)
        }
        other => bail!("unknown command \"{other}\""),
    }
}

fn parse_pack_args(args: &[String]) -> Result<PackArgs> {
    let mut parsed = PackArgs {
        paths: Vec::new(),
        format: None,
        output: None,
        preset: None,
    };
    let mut index = 0usize;
    let mut only_paths = false;
    while index < args.len() {
        let arg = &args[index];
        if only_paths {
            parsed.paths.push(arg.clone());
            index += 1;
            continue;
        }
        match arg.as_str() {
            "--" => only_paths = true,
            "--format" => {
                index += 1;
                let value = args.get(index).context("--format needs a value")?;
                let format =
                    Format::parse(value).with_context(|| format!("unknown format \"{value}\""))?;
                parsed.format = Some(format);
            }
            "-o" => {
                index += 1;
                let value = args.get(index).context("-o needs a file")?;
                if value.is_empty() {
                    bail!("-o needs a non-empty file");
                }
                parsed.output = Some(value.clone());
            }
            "--preset" => {
                index += 1;
                let value = args.get(index).context("--preset needs a name")?;
                if value.is_empty() {
                    bail!("--preset needs a non-empty name");
                }
                parsed.preset = Some(value.clone());
            }
            _ if arg.starts_with("--format=") => {
                let value = arg.trim_start_matches("--format=");
                let format =
                    Format::parse(value).with_context(|| format!("unknown format \"{value}\""))?;
                parsed.format = Some(format);
            }
            _ if arg.starts_with('-') && arg != "-" => {
                bail!("unknown option \"{arg}\"");
            }
            _ => parsed.paths.push(arg.clone()),
        }
        index += 1;
    }
    if parsed.preset.is_some() && !parsed.paths.is_empty() {
        bail!("--preset cannot be combined with paths");
    }
    if parsed.preset.is_none() && parsed.paths.is_empty() {
        bail!("pack needs at least one path or --preset");
    }
    Ok(parsed)
}

fn pack_command(args: &[String]) -> Result<()> {
    let parsed = parse_pack_args(args)?;
    let config = Config::load()?;
    let mut workspace = if let Some(name) = &parsed.preset {
        let saved = config
            .presets
            .get(name)
            .with_context(|| format!("preset \"{name}\" not found"))?;
        let (workspace, stripped) = Workspace::from_saved_checked(saved, config.settings.clone());
        if !stripped.is_empty() {
            eprintln!(
                "preset \"{name}\": removed secret/ignored selection(s): {}",
                stripped.join(", ")
            );
        }
        workspace
    } else {
        let mut workspace = Workspace::new(config.settings.clone());
        for path in &parsed.paths {
            let parsed_path = parse_cli_path(path)?;
            workspace.add_root(&parsed_path)?;
        }
        select_default_files(&mut workspace);
        workspace
    };
    for root in &workspace.roots {
        for entry in &root.files {
            if entry.content_secret && !root.is_file_selected(&entry.rel_path) {
                eprintln!(
                    "{}/{}: skipped (possible secret content)",
                    root.label, entry.rel_path
                );
            }
        }
    }
    let format = match parsed.format {
        Some(format) => format,
        None => workspace.format,
    };
    workspace.format = format;
    let packed = pack_workspace(&workspace, format);
    for issue in &packed.issues {
        eprintln!("{issue}");
    }
    match parsed.output {
        Some(file) => std::fs::write(&file, packed.text.as_bytes())
            .with_context(|| format!("cannot write {file}"))?,
        None => {
            let mut stdout = std::io::stdout().lock();
            stdout.write_all(packed.text.as_bytes())?;
            stdout.flush()?;
        }
    }
    Ok(())
}

fn select_default_files(workspace: &mut Workspace) {
    for root in &mut workspace.roots {
        let paths: Vec<String> = root
            .files
            .iter()
            .filter(|entry| !entry.ignored && !entry.secret && entry.selectable())
            .map(|entry| entry.rel_path.clone())
            .collect();
        for path in paths {
            root.select_file(&path, true);
        }
    }
}

fn selftest_command(args: &[String]) -> Result<i32> {
    let mut distro: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--distro" => {
                index += 1;
                let value = args.get(index).context("--distro needs a name")?;
                if value.is_empty() {
                    bail!("--distro needs a non-empty name");
                }
                distro = Some(value.clone());
            }
            other => bail!("unknown selftest-wsl argument \"{other}\""),
        }
        index += 1;
    }
    let distro = match distro {
        Some(name) => name,
        None => default_distro()?,
    };
    match selftest_wsl(&distro) {
        Ok(()) => {
            println!("PASS");
            Ok(0)
        }
        Err(err) => {
            println!("FAIL: {err:#}");
            Ok(1)
        }
    }
}

fn default_distro() -> Result<String> {
    let distros = list_distros().context("cannot list WSL distros")?;
    distros
        .iter()
        .find(|d| d.default)
        .or_else(|| distros.first())
        .map(|d| d.name.clone())
        .context("no WSL distro found")
}

const WSL_SCRIPT: &str = r#"set -eu
root='__ROOT__'
rm -rf "$root"
mkdir -p "$root/src" "$root/node_modules/pkg" "$root/با فاصله"
cat > "$root/src/main.rs" <<'CTXPACK_EOF'
fn main() { println!("wsl"); }
CTXPACK_EOF
cat > "$root/با فاصله/فایل من.txt" <<'CTXPACK_EOF'
سلام دنیا
CTXPACK_EOF
cat > "$root/.gitignore" <<'CTXPACK_EOF'
*.log
CTXPACK_EOF
printf '%s\n' 'two' > "$root/file2.txt"
printf '%s\n' 'ten' > "$root/file10.txt"
printf '%s\n' 'ignored' > "$root/debug.log"
printf '%s\n' 'SECRET=1' > "$root/.env"
printf '%s\n' 'module.exports = 1;' > "$root/node_modules/pkg/index.js"
printf '\211PNG\r\n\032\n\000\377' > "$root/picture.png"
ln -s src/main.rs "$root/link.txt"
"#;

fn selftest_wsl(distro: &str) -> Result<()> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let stamp = format!("{}-{nanos}", std::process::id());
    let wsl_base = format!("/tmp/ctxpack-selftest-{stamp}");
    let wsl_root = format!("{wsl_base}/wslfixture/proj");
    let local_base = std::env::temp_dir().join(format!("ctxpack-selftest-{stamp}"));
    let local_root = local_base.join("localfixture").join("proj");
    let control = Source::wsl(distro, "/");
    let script = WSL_SCRIPT.replace("__ROOT__", &wsl_root);
    let outcome = (|| -> Result<()> {
        let created = control.run_capture("sh", &["-c".to_string(), script])?;
        if !created.status.success() {
            bail!(
                "cannot create WSL fixture: {}",
                String::from_utf8_lossy(&created.stderr).trim()
            );
        }
        std::fs::create_dir_all(local_root.join("src"))
            .with_context(|| format!("cannot create {}", local_root.display()))?;
        std::fs::write(
            local_root.join("src").join("main.rs"),
            "fn main() { println!(\"local\"); }\n",
        )
        .context("cannot write local main.rs")?;

        let mut workspace = Workspace::new(Settings::default());
        workspace.add_root(&ctxpack::source::ParsedPath::Wsl {
            distro: distro.to_string(),
            path: wsl_root.clone(),
        })?;
        workspace.add_root(&ctxpack::source::ParsedPath::Local(
            local_root.to_string_lossy().into_owned(),
        ))?;
        for root in &workspace.roots {
            if let Some(error) = &root.error {
                bail!("root {} failed to scan: {error}", root.label);
            }
        }
        let labels: Vec<&str> = workspace.roots.iter().map(|r| r.label.as_str()).collect();
        if labels != ["proj", "localfixture-proj"] {
            bail!("unexpected labels: {labels:?}");
        }
        select_default_files(&mut workspace);
        let packed = pack_workspace(&workspace, Format::Markdown);
        if !packed.issues.is_empty() {
            bail!("unexpected pack issues: {:?}", packed.issues);
        }
        let headings: Vec<&str> = packed
            .text
            .lines()
            .filter_map(|line| line.strip_prefix("### "))
            .collect();
        let expected_headings = [
            "proj/src/main.rs",
            "proj/با فاصله/فایل من.txt",
            "proj/.gitignore",
            "proj/file2.txt",
            "proj/file10.txt",
            "localfixture-proj/src/main.rs",
        ];
        if headings != expected_headings {
            bail!("unexpected file order: {headings:?}");
        }
        let expected = "# proj, localfixture-proj\n## Tree\n```\nproj/\n  src/\n    main.rs\n  با فاصله/\n    فایل من.txt\n  .gitignore\n  file2.txt\n  file10.txt\nlocalfixture-proj/\n  src/\n    main.rs\n```\n## Files\n### proj/src/main.rs\n```rust\nfn main() { println!(\"wsl\"); }\n```\n### proj/با فاصله/فایل من.txt\n```\nسلام دنیا\n```\n### proj/.gitignore\n```\n*.log\n```\n### proj/file2.txt\n```\ntwo\n```\n### proj/file10.txt\n```\nten\n```\n### localfixture-proj/src/main.rs\n```rust\nfn main() { println!(\"local\"); }\n```\n";
        if packed.text != expected {
            bail!("packed output mismatch:\n{}", packed.text);
        }
        Ok(())
    })();

    let _ = control.run_capture("rm", &["-rf".to_string(), wsl_base]);
    let _ = std::fs::remove_dir_all(&local_base);
    outcome
}
