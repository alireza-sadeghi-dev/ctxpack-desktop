const TOKEN_PREFIXES: &[&str] = &[
    "akia",
    "asia",
    "aiza",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "github_pat_",
    "glpat-",
    "xoxb-",
    "xoxp-",
    "xoxa-",
    "xoxr-",
    "sk-",
    "sk_live_",
    "rk_live_",
    "pk_live_",
    "ya29.",
];

fn is_private_key_line(line: &str) -> bool {
    let trimmed = line.trim();
    let lower = trimmed.to_lowercase();
    lower.starts_with("-----begin") && lower.contains("private key") && lower.contains("-----")
}

fn contains_prefixed_token(line: &str) -> bool {
    let lower = line.to_lowercase();
    for prefix in TOKEN_PREFIXES {
        let mut start = 0usize;
        while let Some(found) = lower[start..].find(prefix) {
            let at = start + found;
            let before_ok = at == 0 || !line.as_bytes()[at - 1].is_ascii_alphanumeric();
            let rest = &line[at + prefix.len()..];
            let token_len = rest
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-')
                .count();
            if before_ok && token_len >= 12 {
                return true;
            }
            start = at + prefix.len();
        }
    }
    false
}

fn sensitive_key(key: &str) -> bool {
    let mut cleaned = String::new();
    let mut last_sep = true;
    for ch in key.chars() {
        if ch.is_ascii_alphanumeric() {
            cleaned.push(ch.to_ascii_lowercase());
            last_sep = false;
        } else if !last_sep {
            cleaned.push('_');
            last_sep = true;
        }
    }
    let cleaned = cleaned.trim_matches('_');
    const PHRASES: &[&str] = &[
        "api_key",
        "access_key",
        "private_key",
        "client_secret",
        "auth_key",
    ];
    const WORDS: &[&str] = &[
        "password",
        "passwd",
        "secret",
        "token",
        "apikey",
        "accesskey",
        "privatekey",
        "clientsecret",
        "authkey",
        "credential",
        "credentials",
    ];
    let has = |word: &str| {
        cleaned == word
            || cleaned.ends_with(&format!("_{word}"))
            || cleaned.starts_with(&format!("{word}_"))
            || cleaned.contains(&format!("_{word}_"))
    };
    PHRASES.iter().any(|word| has(word)) || WORDS.iter().any(|word| has(word))
}

fn secret_value(value: &str) -> bool {
    let raw = value.trim().trim_end_matches([',', ';']).trim();
    let quoted = raw.len() >= 2
        && ((raw.starts_with('"') && raw.ends_with('"'))
            || (raw.starts_with('\'') && raw.ends_with('\''))
            || (raw.starts_with('`') && raw.ends_with('`')));
    let trimmed = if quoted { &raw[1..raw.len() - 1] } else { raw };
    if trimmed.len() < 4 {
        return false;
    }
    let lower = trimmed.to_lowercase();
    if [
        "true",
        "false",
        "null",
        "none",
        "nil",
        "example",
        "placeholder",
        "string",
        "bool",
        "str",
        "option",
        "result",
        "vec",
        "unknown",
        "changeme",
        "todo",
    ]
    .contains(&lower.as_str())
    {
        return false;
    }
    if trimmed.starts_with('$') || trimmed.starts_with('{') || trimmed.contains("::") {
        return false;
    }
    if quoted {
        return true;
    }
    if trimmed.chars().any(|c| c.is_whitespace())
        || trimmed.starts_with('&')
        || trimmed.contains(['(', ')', '{', '}', '[', ']', '<', '>', '=', ':', ',', ';'])
        || trimmed.contains('.')
    {
        return false;
    }
    if trimmed.chars().all(|c| c.is_ascii_alphabetic())
        && trimmed
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_uppercase())
    {
        return false;
    }
    if trimmed.len() < 8
        && !trimmed
            .chars()
            .any(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
    {
        return false;
    }
    true
}

fn inside_url(text: &str, at: usize) -> bool {
    let prefix = &text[..at];
    let segment = prefix
        .rsplit(|c: char| {
            c.is_whitespace() || matches!(c, ')' | ']' | '>' | '"' | '\'' | '`' | '<')
        })
        .next()
        .unwrap_or(prefix);
    segment.contains("://")
}

fn high_entropy_token(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut start = 0usize;
    while start < bytes.len() {
        while start < bytes.len()
            && !(bytes[start].is_ascii_alphanumeric()
                || matches!(bytes[start], b'_' | b'-' | b'+' | b'/' | b'='))
        {
            start += 1;
        }
        let mut end = start;
        while end < bytes.len()
            && (bytes[end].is_ascii_alphanumeric()
                || matches!(bytes[end], b'_' | b'-' | b'+' | b'/' | b'='))
        {
            end += 1;
        }
        if end.saturating_sub(start) >= 32 && !inside_url(text, start) {
            let token = &bytes[start..end];
            let has_lower = token.iter().any(|b| b.is_ascii_lowercase());
            let has_upper = token.iter().any(|b| b.is_ascii_uppercase());
            let has_digit = token.iter().any(|b| b.is_ascii_digit());
            if has_upper && has_lower && has_digit && shannon_entropy(token) > 4.0 {
                return true;
            }
        }
        start = end.saturating_add(1);
    }
    false
}

fn shannon_entropy(bytes: &[u8]) -> f64 {
    let mut counts = [0u32; 256];
    for &byte in bytes {
        counts[byte as usize] += 1;
    }
    let len = bytes.len() as f64;
    let mut entropy = 0.0;
    for count in counts.into_iter().filter(|&count| count > 0) {
        let p = count as f64 / len;
        entropy -= p * p.log2();
    }
    entropy
}

fn has_secret_line(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return false;
    }
    if is_private_key_line(trimmed) || contains_prefixed_token(trimmed) {
        return true;
    }
    if let Some(pos) = trimmed.find('=').or_else(|| trimmed.find(':')) {
        let key = &trimmed[..pos];
        let value = &trimmed[pos + 1..];
        if sensitive_key(key) && secret_value(value) {
            return true;
        }
    }
    high_entropy_token(trimmed)
}

pub fn has_secret_content(content: &str) -> bool {
    content.lines().any(has_secret_line)
}

pub fn redact_secret_lines(content: &str) -> (String, bool) {
    let mut out = String::with_capacity(content.len());
    let mut changed = false;
    let mut in_key_block = false;
    for segment in content.split_inclusive('\n') {
        let body = segment.trim_end_matches(['\r', '\n']);
        let lower = body.to_lowercase();
        let begin_key = is_private_key_line(body);
        let end_key = in_key_block && lower.contains("-----end");
        if in_key_block || begin_key || has_secret_line(body) {
            changed = true;
            let line_ending = if segment.ends_with('\n') { "\n" } else { "" };
            out.push_str("[REDACTED: possible secret]");
            out.push_str(line_ending);
            if begin_key {
                in_key_block = true;
            }
            if end_key {
                in_key_block = false;
            }
        } else {
            out.push_str(segment);
        }
    }
    (out, changed)
}
