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
