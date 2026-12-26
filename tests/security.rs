use serde_json::Value;

fn rule(rules: &[Value], action: &str, resource: &str, effect: &str) -> bool {
    rules.iter().any(|rule| {
        rule["action"] == action && rule["resource"] == resource && rule["effect"] == effect
    })
}

#[test]
fn opencode_permissions_are_explicit_and_deny_sensitive_actions() {
    let raw = include_str!("../.opencode/opencode.jsonc");
    let config: Value = serde_json::from_str(raw).unwrap();
    let permissions = config["permissions"].as_array().unwrap();
    assert!(rule(permissions, "shell", "*", "ask"));
    assert!(rule(permissions, "read", "*", "ask"));
    assert!(rule(permissions, "webfetch", "*", "ask"));
    assert!(rule(permissions, "external_directory", "*", "deny"));
    assert!(rule(permissions, "shell", "git status *", "allow"));
    assert!(rule(permissions, "shell", "git diff *", "allow"));
    assert!(rule(permissions, "shell", "git ls-files *", "allow"));
    assert!(rule(permissions, "shell", "git push *", "deny"));
    assert!(rule(permissions, "shell", "git restore *", "deny"));
    assert!(rule(permissions, "read", "*.env*", "deny"));

    let deny = permissions.clone();
    for (action, resource) in [
        ("shell", "*sudo*"),
        ("shell", "*doas*"),
        ("shell", "git push *"),
        ("shell", "git reset *"),
        ("shell", "git config *"),
        ("read", "*.env*"),
        ("read", "*.pem"),
        ("read", "*.key"),
        ("read", "*id_rsa*"),
        ("read", "*.npmrc"),
        ("read", "*.aws/credentials"),
        ("read", "*.docker/config.json"),
        ("read", "*tfstate*"),
        ("external_directory", "*"),
    ] {
        assert!(rule(&deny, action, resource, "deny"), "{action} {resource}");
    }
    for item in permissions {
        if item["action"] == "shell" && item["effect"] == "deny" {
            let resource = item["resource"].as_str().unwrap_or("");
            if resource.contains("git") {
                assert!(
                    resource.starts_with("git ") && resource.ends_with(" *"),
                    "git rule is not anchored to the subcommand: {resource}"
                );
            }
        }
    }
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    if let Some(base) = pattern.strip_suffix(" *")
        && wildcard_match(base, text)
    {
        return true;
    }
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == text;
    }
    let mut rest = text;
    if let Some(first) = parts.first()
        && !first.is_empty()
    {
        let Some(after) = rest.strip_prefix(first) else {
            return false;
        };
        rest = after;
    }
    for part in parts.iter().skip(1).take(parts.len().saturating_sub(2)) {
        if part.is_empty() {
            continue;
        }
        let Some(pos) = rest.find(part) else {
            return false;
        };
        rest = &rest[pos + part.len()..];
    }
    if let Some(last) = parts.last()
        && !last.is_empty()
    {
        return rest.ends_with(last);
    }
    true
}

#[test]
fn opencode_denies_bypasses_but_not_safe_git_reads() {
    let raw = include_str!("../.opencode/opencode.jsonc");
    let config: Value = serde_json::from_str(raw).unwrap();
    let deny: Vec<Value> = config["permissions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|rule| rule["effect"] == "deny")
        .cloned()
        .collect();
    let blocked = |command: &str| {
        deny.iter().any(|rule| {
            rule["action"] == "shell"
                && wildcard_match(rule["resource"].as_str().unwrap_or(""), command)
        })
    };
    for safe in [
        "git status",
        "git diff --name-only",
        "git diff --format=shortstat",
        "git diff -- config.rs",
        "git ls-files -o --exclude-standard",
        "git add Cargo.toml",
        "git commit -m message",
        "git commit -m \"fix: restore preset\"",
        "git commit -m 'reset, checkout, clean, config'",
        "git -C . commit -m \"fix: restore preset\"",
        "echo git restore preset",
    ] {
        assert!(!blocked(safe), "safe command blocked: {safe}");
    }
    for bypass in [
        "git push",
        "git push origin main",
        "git reset --hard",
        "git restore preset",
        "git checkout -- .",
        "git switch main",
        "git clean -fd",
        "git rebase main",
        "git merge main",
        "git pull",
        "git config user.name x",
        "git stash drop",
        "git branch -D main",
        "git tag -d v1",
        "git gc",
        "git update-ref refs/heads/x HEAD",
        "git worktree add ../x",
        "git submodule update --init",
        "git filter-branch",
        "git fast-import",
        "sudo id",
        "/usr/bin/sudo id",
        "env sudo id",
    ] {
        assert!(blocked(bypass), "bypass not blocked: {bypass}");
    }
}

#[test]
fn dev_setup_and_docs_pin_and_verify_tools() {
    let setup = include_str!("../scripts/dev-setup.sh");
    let docs = include_str!("../DEVELOPMENT.md");
    assert!(!setup.contains("sh.rustup.rs"));
    assert!(
        !setup
            .lines()
            .any(|line| line.contains("curl") && line.contains("| sh"))
    );
    assert!(setup.contains("RUSTUP_VERSION=\"1.29.4\""));
    assert!(setup.contains("RUST_VERSION=\"1.101.0\""));
    assert!(setup.contains("dd881cd289f588cae10e098b675fe77e2dc66cba7246a2ef2381f33a0f363c13"));
    assert!(setup.contains("sha256sum -c -"));
    assert!(setup.contains("rustup default \"$RUST_VERSION\""));
    assert!(setup.contains("SKILLS_VERSION=\"1.12.2\""));
    assert!(setup.contains("skills@${SKILLS_VERSION}"));
    assert!(setup.contains("c2991ef3275c01ff92e74e44fecd623ec6aca621"));
    assert!(setup.contains("963937e48cb017008dfd9c153e26069e278a3ee7504e7958ef753fd48a5e6275"));
    assert!(!setup.contains("npx -y skills "));
    assert!(!docs.contains("npx -y skills "));
    assert!(docs.contains("skills@1.12.2"));
    assert!(docs.contains("c2991ef3275c01ff92e74e44fecd623ec6aca621"));
}

#[cfg(unix)]
#[test]
fn release_script_packages_both_binaries_and_license() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::process::Command;

    use tempfile::tempdir;

    let tmp = tempdir().unwrap();
    let repo = tmp.path().join("repo");
    let bare = tmp.path().join("origin.git");
    let bin = tmp.path().join("bin");
    let home = tmp.path().join("home");
    fs::create_dir_all(repo.join("scripts")).unwrap();
    fs::create_dir_all(repo.join("target/release")).unwrap();
    fs::create_dir_all(repo.join("target/x86_64-pc-windows-gnu/release")).unwrap();
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(&home).unwrap();

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    fs::copy(
        root.join("scripts/release.sh"),
        repo.join("scripts/release.sh"),
    )
    .unwrap();
    fs::copy(root.join("LICENSE"), repo.join("LICENSE")).unwrap();
    fs::write(
        repo.join("Cargo.toml"),
        "[package]\nname = \"ctxpack\"\nversion = \"9.9.9\"\n",
    )
    .unwrap();
    fs::write(repo.join(".gitignore"), "/target/\n/dist/\n").unwrap();
    for (path, content) in [
        ("target/release/ctxpack", "linux-gui"),
        ("target/release/ctxpack-cli", "linux-cli"),
        (
            "target/x86_64-pc-windows-gnu/release/ctxpack.exe",
            "windows-gui",
        ),
        (
            "target/x86_64-pc-windows-gnu/release/ctxpack-cli.exe",
            "windows-cli",
        ),
    ] {
        fs::write(repo.join(path), content).unwrap();
    }

    let gh = bin.join("gh");
    fs::write(
        &gh,
        "#!/usr/bin/env bash\nif [ \"$1 $2\" = \"release view\" ]; then exit 1; fi\nexit 0\n",
    )
    .unwrap();
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
    for name in ["cargo", "rustc"] {
        let stub = bin.join(name);
        fs::write(&stub, "#!/usr/bin/env bash\nexit 0\n").unwrap();
        fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
    }

    let git = |dir: &Path, args: &[&str]| {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    git(tmp.path(), &["init", "--bare", bare.to_str().unwrap()]);
    git(&repo, &["init", "-b", "main"]);
    git(&repo, &["config", "user.name", "Test"]);
    git(&repo, &["config", "user.email", "test@example.com"]);
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "test"]);
    git(&repo, &["remote", "add", "origin", bare.to_str().unwrap()]);
    git(&repo, &["push", "-u", "origin", "main"]);

    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let out = Command::new("bash")
        .arg("scripts/release.sh")
        .current_dir(&repo)
        .env("PATH", path)
        .env("HOME", &home)
        .env_remove("WSL_DISTRO_NAME")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "release.sh failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let rel = repo.join("dist/release");
    let check = r#"
import sys, tarfile, zipfile
rel, license_path = sys.argv[1], sys.argv[2]
expected = open(license_path, "rb").read()
with zipfile.ZipFile(f"{rel}/ctxpack-v9.9.9-windows-x86_64.zip") as z:
    assert sorted(z.namelist()) == ["LICENSE", "ctxpack-cli.exe", "ctxpack.exe"], z.namelist()
    assert z.read("LICENSE") == expected
    assert z.read("ctxpack.exe") == b"windows-gui"
    assert z.read("ctxpack-cli.exe") == b"windows-cli"
with tarfile.open(f"{rel}/ctxpack-v9.9.9-linux-x86_64.tar.gz") as t:
    assert sorted(t.getnames()) == ["LICENSE", "ctxpack", "ctxpack-cli"], t.getnames()
    assert t.extractfile("LICENSE").read() == expected
    assert t.extractfile("ctxpack").read() == b"linux-gui"
    assert t.extractfile("ctxpack-cli").read() == b"linux-cli"
"#;
    let out = Command::new("python3")
        .args(["-c", check])
        .arg(&rel)
        .arg(repo.join("LICENSE"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "archive check failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
