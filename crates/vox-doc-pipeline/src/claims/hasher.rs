use regex::Regex;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn is_valid_rust_ident(seg: &str) -> bool {
    let mut chars = seg.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Validate that an anchor target path is strictly jailed inside `repo_root` with no NUL bytes,
/// absolute/drive prefixes, traversal segments, secrets/key/DB suffixes, build artifact trees,
/// or symlink components, while permitting jailed in-repo `.md`/`.mdx` files (such as `AGENTS.md`).
pub fn is_safe_jailed_anchor_rel_path(repo_root: &Path, rel: &str) -> bool {
    if rel.contains('\0') {
        return false;
    }
    let replaced = rel.trim().replace('\\', "/");
    let replaced_bytes = replaced.as_bytes();
    if replaced.is_empty()
        || replaced.starts_with('/')
        || replaced.ends_with('/')
        || (replaced_bytes.len() >= 2
            && replaced_bytes[0].is_ascii_alphabetic()
            && replaced_bytes[1] == b':')
        || Path::new(&replaced).is_absolute()
    {
        return false;
    }

    let segments: Vec<&str> = replaced.split('/').collect();
    if segments
        .iter()
        .any(|seg| seg.is_empty() || *seg == "." || *seg == "..")
    {
        return false;
    }

    let file_name = segments.last().copied().unwrap_or("");
    let lower_name = file_name.to_ascii_lowercase();
    if lower_name.starts_with(".env") {
        return false;
    }

    if segments
        .iter()
        .any(|seg| seg.eq_ignore_ascii_case("target") || seg.eq_ignore_ascii_case("node_modules"))
    {
        return false;
    }

    if !(segments.len() == 1 && segments[0] == ".voxignore") {
        for (idx, seg) in segments.iter().enumerate() {
            if seg.starts_with('.') {
                if idx == 0 && *seg == ".github" {
                    continue;
                }
                return false;
            }
        }
        if segments[0] == ".github"
            && !(lower_name.ends_with(".yml") || lower_name.ends_with(".yaml"))
        {
            return false;
        }
    }

    for banned_ext in [
        ".pem", ".key", ".p12", ".pfx", ".db", ".sqlite", ".sqlite3", ".wal", "-wal", "-shm",
    ] {
        if lower_name.ends_with(banned_ext) {
            return false;
        }
    }

    let Ok(canon_root) = fs::canonicalize(repo_root) else {
        return false;
    };
    let mut cur = repo_root.to_path_buf();
    for seg in &segments {
        cur.push(seg);
        let Ok(meta) = fs::symlink_metadata(&cur) else {
            return false;
        };
        if meta.file_type().is_symlink() {
            return false;
        }
    }
    let Ok(canon_full) = fs::canonicalize(&cur) else {
        return false;
    };
    canon_full.starts_with(&canon_root)
}

fn is_punct(c: char) -> bool {
    matches!(
        c,
        '(' | ')'
            | '{'
            | '}'
            | '['
            | ']'
            | ','
            | ':'
            | ';'
            | '='
            | '+'
            | '-'
            | '*'
            | '<'
            | '>'
            | '&'
            | '|'
            | '!'
            | '?'
            | '.'
            | '/'
    )
}

/// Compute a normalized SHA-256 hex digest for a code string.
/// Strips comments and collapses whitespace around punctuation so that
/// rustfmt reformatting, indentation, and comment edits do not cause hash churn.
pub fn hash_normalized_code(code: &str) -> String {
    let stripped = strip_comments(code);
    let chars: Vec<char> = stripped.chars().collect();
    let mut normalized = String::with_capacity(chars.len());
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() {
            // Check preceding non-whitespace character in `normalized`
            let prev_non_ws = normalized.chars().rev().find(|c| !c.is_whitespace());
            // Look ahead to next non-whitespace character in `chars`
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            let next_non_ws = chars.get(j).copied();

            if let (Some(prev), Some(next)) = (prev_non_ws, next_non_ws) {
                // Only insert space if neither adjacent char is a punctuation token
                if !is_punct(prev) && !is_punct(next) && !normalized.ends_with(' ') {
                    normalized.push(' ');
                }
            }
            i = j;
        } else {
            normalized.push(ch);
            i += 1;
        }
    }

    let trimmed = normalized.trim();
    vox_crypto::hex_encode(&vox_crypto::interop_sha256(trimmed.as_bytes()))
}

/// Strip both line (`//`, `#`) and block (`/* ... */`) comments.
fn strip_comments(code: &str) -> String {
    let mut out = String::with_capacity(code.len());
    let mut chars = code.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '/' {
            if let Some(&next_ch) = chars.peek() {
                if next_ch == '/' {
                    // Line comment: skip until newline
                    chars.next();
                    for c in chars.by_ref() {
                        if c == '\n' {
                            out.push('\n');
                            break;
                        }
                    }
                    continue;
                } else if next_ch == '*' {
                    // Block comment: skip until */
                    chars.next();
                    let mut prev = ' ';
                    for c in chars.by_ref() {
                        if prev == '*' && c == '/' {
                            break;
                        }
                        prev = c;
                    }
                    continue;
                }
            }
        } else if ch == '#' {
            // Shell / Python / YAML line comment
            for c in chars.by_ref() {
                if c == '\n' {
                    out.push('\n');
                    break;
                }
            }
            continue;
        }
        out.push(ch);
    }

    out
}

/// Recursively canonicalize JSON object keys into sorted BTreeMaps.
fn canonicalize_json(val: serde_json::Value) -> serde_json::Value {
    match val {
        serde_json::Value::Object(map) => {
            let sorted: BTreeMap<String, serde_json::Value> = map
                .into_iter()
                .map(|(k, v)| (k, canonicalize_json(v)))
                .collect();
            serde_json::to_value(sorted).unwrap_or(serde_json::Value::Null)
        }
        serde_json::Value::Array(arr) => {
            serde_json::Value::Array(arr.into_iter().map(canonicalize_json).collect())
        }
        other => other,
    }
}

/// Normalize JSON / YAML by parsing and formatting with sorted keys.
pub fn hash_normalized_contract(content: &str) -> Result<String, String> {
    // Try JSON first
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(content) {
        let canonical_val = canonicalize_json(val);
        let canonical_str = serde_json::to_string(&canonical_val).map_err(|e| e.to_string())?;
        return Ok(hash_normalized_code(&canonical_str));
    }
    // Try YAML
    if let Ok(val) = serde_yaml::from_str::<serde_yaml::Value>(content) {
        let json_val: serde_json::Value = serde_json::to_value(val).map_err(|e| e.to_string())?;
        let canonical_val = canonicalize_json(json_val);
        let canonical_str = serde_json::to_string(&canonical_val).map_err(|e| e.to_string())?;
        return Ok(hash_normalized_code(&canonical_str));
    }

    // Fallback to normalized text
    Ok(hash_normalized_code(content))
}

/// Extract symbol span from code text (functions, structs, enums, traits).
pub fn extract_symbol_span<'a>(code: &'a str, symbol: &str) -> Option<&'a str> {
    let escaped = regex::escape(symbol);
    let pattern_str = format!(
        r"(?m)(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?(?:fn|struct|enum|trait|type|const|actor|workflow|component)\s+{}\b",
        escaped
    );
    let re = Regex::new(&pattern_str).ok()?;
    let mat = re.find(code)?;
    let start = mat.start();

    // Locate the balanced curly brace block if present
    let remainder = &code[start..];
    if let Some(open_brace_rel) = remainder.find('{') {
        let mut depth = 0;
        let mut end_rel = None;
        for (i, c) in remainder[open_brace_rel..].char_indices() {
            if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
                if depth == 0 {
                    end_rel = Some(open_brace_rel + i + 1);
                    break;
                }
            }
        }
        if let Some(end) = end_rel {
            return Some(&remainder[..end]);
        }
    }

    // If no brace (e.g. type alias or single line declaration), take until semicolon or newline
    if let Some(semi) = remainder.find(';') {
        return Some(&remainder[..=semi]);
    }

    Some(remainder.lines().next().unwrap_or(remainder))
}

/// Hash target anchor (file path, directory, crate, command, env var, or file#symbol).
pub fn hash_anchor(repo_root: &Path, target: &str) -> Result<String, String> {
    let (raw_file, symbol_opt) = match target.split_once('#') {
        Some((file, sym)) => (file.trim(), Some(sym.trim())),
        None => (target.trim(), None),
    };
    let raw_bytes = raw_file.as_bytes();
    if raw_file.contains('\0')
        || (raw_bytes.len() >= 2
            && raw_bytes[0].is_ascii_alphabetic()
            && raw_bytes[1] == b':'
            && raw_bytes.get(2) != Some(&b':'))
    {
        return Err(format!("Unsafe anchor path rejected: {raw_file}"));
    }

    let file_rel = raw_file
        .split(':')
        .next()
        .unwrap_or(raw_file)
        .trim_end_matches('/');

    if symbol_opt.is_none()
        && (file_rel.starts_with("VOX_")
            || file_rel.starts_with("RUST_")
            || file_rel.starts_with("TURSO_")
            || file_rel.starts_with("vox ")
            || file_rel == "vox"
            || file_rel.starts_with("cargo run -p vox"))
    {
        return Ok(hash_normalized_code(target.trim()));
    }

    // If target contains `::` and no `#`, attempt to resolve as a Rust symbol in a workspace crate
    if symbol_opt.is_none() && target.contains("::") {
        let clean = target.trim();
        let parts: Vec<&str> = clean
            .split("::")
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .collect();
        if parts.len() >= 2 && parts.iter().all(|p| is_valid_rust_ident(p)) {
            let root_mod = parts[0];
            let as_crate = root_mod.replace('_', "-");
            let src_rel = format!("crates/{as_crate}/src");
            let crate_dir = repo_root.join("crates").join(&as_crate);
            let src_dir = crate_dir.join("src");
            if crate_dir.is_dir()
                && src_dir.is_dir()
                && is_safe_jailed_anchor_rel_path(repo_root, &src_rel)
            {
                let symbol_name = parts.last().copied().unwrap_or(clean);
                let container_qualified = parts[parts.len() - 2..].join("::");
                let has_uppercase_container = parts[parts.len() - 2]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_uppercase());

                // Look for candidate source files in crate/src
                let mut candidate_files: Vec<PathBuf> = Vec::new();
                let is_regular_non_symlink =
                    |p: &Path| fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_file());
                if parts.len() > 2 {
                    let submod = parts[1];
                    let direct_file = src_dir.join(format!("{submod}.rs"));
                    if is_regular_non_symlink(&direct_file) {
                        candidate_files.push(direct_file);
                    }
                    let submod_dir = src_dir.join(submod);
                    let submod_dir_file = submod_dir.join("mod.rs");
                    if fs::symlink_metadata(&submod_dir).is_ok_and(|m| m.file_type().is_dir())
                        && is_regular_non_symlink(&submod_dir_file)
                    {
                        candidate_files.push(submod_dir_file);
                    }
                }
                let lib_rs = src_dir.join("lib.rs");
                if is_regular_non_symlink(&lib_rs) && !candidate_files.contains(&lib_rs) {
                    candidate_files.push(lib_rs);
                }
                let main_rs = src_dir.join("main.rs");
                if is_regular_non_symlink(&main_rs) && !candidate_files.contains(&main_rs) {
                    candidate_files.push(main_rs);
                }
                let mut walked_rs: Vec<PathBuf> = walkdir::WalkDir::new(&src_dir)
                    .follow_links(false)
                    .max_depth(4)
                    .into_iter()
                    .flatten()
                    .filter(|entry| {
                        entry.file_type().is_file()
                            && entry.path().extension().is_some_and(|e| e == "rs")
                    })
                    .map(|entry| entry.into_path())
                    .collect();
                walked_rs.sort();
                for p in walked_rs {
                    if !candidate_files.contains(&p) {
                        candidate_files.push(p);
                    }
                }

                let mut fallback_hash: Option<String> = None;
                for fpath in &candidate_files {
                    let Ok(content) = vox_bounded_fs::read_utf8_path_capped(fpath) else {
                        continue;
                    };
                    if let Some((_, _, slice_text)) =
                        vox_graph_reader::ast::find_symbol_span_in_file(
                            fpath,
                            &content,
                            &container_qualified,
                        )
                    {
                        return Ok(hash_normalized_code(&slice_text));
                    }
                    if !has_uppercase_container && fallback_hash.is_none() {
                        if let Some((_, _, slice_text)) =
                            vox_graph_reader::ast::find_symbol_span_in_file(
                                fpath,
                                &content,
                                symbol_name,
                            )
                        {
                            fallback_hash = Some(hash_normalized_code(&slice_text));
                        } else if let Some(span) = extract_symbol_span(&content, symbol_name) {
                            fallback_hash = Some(hash_normalized_code(span));
                        }
                    }
                }
                if let Some(hash) = fallback_hash {
                    return Ok(hash);
                }
            }
        }
        return Err(format!("Unresolved Rust symbol anchor: {clean}"));
    }

    let file_rel_norm = file_rel.replace('\\', "/");
    let file_rel = file_rel_norm.trim_end_matches('/');
    if file_rel.is_empty() {
        return Err("File does not exist: ".to_string());
    }
    if file_rel.starts_with('/')
        || Path::new(file_rel).is_absolute()
        || file_rel.split('/').any(|seg| seg == "..")
    {
        return Err(format!("Unsafe anchor path rejected: {file_rel}"));
    }

    let raw_candidate = repo_root.join(file_rel);
    let resolved_file_rel = if !raw_candidate.exists()
        && fs::symlink_metadata(&raw_candidate).is_err()
    {
        if symbol_opt.is_none() && file_rel.starts_with("vox-") && !file_rel.contains('/') {
            let crate_manifest = format!("crates/{file_rel}/Cargo.toml");
            if repo_root.join(&crate_manifest).exists() {
                crate_manifest
            } else {
                return Err(format!("Crate manifest does not exist: {crate_manifest}"));
            }
        } else if !file_rel.contains('/') && !file_rel.starts_with("vox-") && symbol_opt.is_none() {
            if file_rel.contains('.') {
                return Err(format!("File does not exist: {file_rel}"));
            }
            // Config key or standalone identifier
            return Ok(hash_normalized_code(file_rel));
        } else if file_rel.contains('/')
            && file_rel.starts_with("vox-")
            && repo_root.join("crates").join(file_rel).exists()
        {
            format!("crates/{file_rel}")
        } else {
            return Err(format!("File does not exist: {file_rel}"));
        }
    } else {
        file_rel.to_string()
    };

    if !is_safe_jailed_anchor_rel_path(repo_root, &resolved_file_rel) {
        return Err(format!(
            "Unsafe or unjailed anchor path rejected: {resolved_file_rel}"
        ));
    }

    let mut final_rel = resolved_file_rel.clone();
    let mut file_path = repo_root.join(&final_rel);
    if file_path.is_dir() {
        let mut chosen: Option<(String, PathBuf)> = None;
        for fallback in ["Cargo.toml", "src/lib.rs", "mod.rs", "index.ts"] {
            let cand_rel = format!("{resolved_file_rel}/{fallback}");
            let cand_path = repo_root.join(&cand_rel);
            if fs::symlink_metadata(&cand_path).is_ok() {
                if !is_safe_jailed_anchor_rel_path(repo_root, &cand_rel) {
                    return Err(format!(
                        "Unsafe or unjailed directory fallback path rejected: {cand_rel}"
                    ));
                }
                if cand_path.is_file() {
                    chosen = Some((cand_rel, cand_path));
                    break;
                }
            }
        }
        let Some((cand_rel, cand_path)) = chosen else {
            return Err(format!(
                "Directory anchor lacks manifest or entrypoint: {file_rel}"
            ));
        };
        final_rel = cand_rel;
        file_path = cand_path;
    }

    if !is_safe_jailed_anchor_rel_path(repo_root, &final_rel) {
        return Err(format!(
            "Unsafe or unjailed anchor path rejected: {final_rel}"
        ));
    }
    if !file_path.exists() {
        return Err(format!("File does not exist: {file_rel}"));
    }

    let content = vox_bounded_fs::read_utf8_path_capped(&file_path)
        .map_err(|e| format!("Failed to read {final_rel}: {e}"))?;

    if let Some(symbol) = symbol_opt {
        if let Some((_, _, slice_text)) =
            vox_graph_reader::ast::find_symbol_span_in_file(&file_path, &content, symbol)
        {
            return Ok(hash_normalized_code(&slice_text));
        }
        if !symbol.contains("::")
            && let Some(span) = extract_symbol_span(&content, symbol)
        {
            return Ok(hash_normalized_code(span));
        }
        return Err(format!("Symbol '{symbol}' not found in {file_rel}"));
    }

    // Whole file hashing
    if final_rel.ends_with(".yaml") || final_rel.ends_with(".yml") || final_rel.ends_with(".json") {
        hash_normalized_contract(&content)
    } else {
        Ok(hash_normalized_code(&content))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rustfmt_invariance() {
        let unformatted = r#"
            // Leading comment
            fn calculate( x :  i32,  y: i32 ) ->  i32 {
                /* Inline comment */
                let z = x + y;
                z * 2
            }
        "#;

        let formatted = r#"
            fn calculate(x: i32, y: i32) -> i32 {
                let z = x + y;
                z * 2
            }
        "#;

        let modified = r#"
            fn calculate(x: i32, y: i32) -> i32 {
                let z = x + y;
                z * 3
            }
        "#;

        let h1 = hash_normalized_code(unformatted);
        let h2 = hash_normalized_code(formatted);
        let h3 = hash_normalized_code(modified);

        assert_eq!(
            h1, h2,
            "Formatting and comments must produce identical hash"
        );
        assert_ne!(h1, h3, "Code change must produce different hash");
    }

    #[test]
    fn test_contract_canonicalization() {
        let yaml1 = "b: 2\na: 1\n";
        let yaml2 = "a: 1\nb: 2\n";
        let yaml3 = "a: 1\nb: 3\n";

        let h1 = hash_normalized_contract(yaml1).unwrap();
        let h2 = hash_normalized_contract(yaml2).unwrap();
        let h3 = hash_normalized_contract(yaml3).unwrap();

        assert_eq!(h1, h2, "Key order in contracts must not affect hash");
        assert_ne!(h1, h3, "Value change must change hash");
    }

    #[test]
    fn test_symbol_extraction() {
        let code = r#"
            struct Other;

            pub fn my_target_fn(a: u32) -> u32 {
                a + 1
            }

            struct Another;
        "#;

        let span = extract_symbol_span(code, "my_target_fn").unwrap();
        assert!(span.contains("pub fn my_target_fn"));
        assert!(span.contains("a + 1"));
        assert!(!span.contains("Another"));
    }

    #[test]
    fn test_hash_anchor_on_rust_symbol_changes_when_function_body_changes() {
        let temp_dir = std::env::temp_dir().join(format!("vox-hasher-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let crate_src = temp_dir.join("crates/vox-demo-test/src");
        fs::create_dir_all(&crate_src).unwrap();
        fs::write(
            temp_dir.join("crates/vox-demo-test/Cargo.toml"),
            "[package]\nname = \"vox-demo-test\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();

        let v1 = "pub fn compute_sum(a: i32, b: i32) -> i32 {\n    a + b\n}\n";
        let v2 = "pub fn compute_sum(a: i32, b: i32) -> i32 {\n    a + b + 1\n}\n";

        fs::write(crate_src.join("lib.rs"), v1).unwrap();
        let h1 = hash_anchor(&temp_dir, "vox_demo_test::compute_sum").expect("hash v1");

        fs::write(crate_src.join("lib.rs"), v2).unwrap();
        let h2 = hash_anchor(&temp_dir, "vox_demo_test::compute_sum").expect("hash v2");

        assert_ne!(
            h1, h2,
            "body modification must produce different anchor hash"
        );

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_hash_anchor_fail_closed_and_ast_qualified_symbol() {
        let temp_dir = std::env::temp_dir().join(format!(
            "vox-hasher-fail-closed-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&temp_dir);
        let crate_src = temp_dir.join("crates/vox-demo-test/src");
        fs::create_dir_all(&crate_src).unwrap();
        fs::write(
            temp_dir.join("crates/vox-demo-test/Cargo.toml"),
            "[package]\nname = \"vox-demo-test\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        fs::write(
            crate_src.join("lib.rs"),
            r#"
pub struct Alpha;
impl Alpha {
    pub fn validate(&self) -> u32 {
        111
    }
}

pub struct Beta;
impl Beta {
    pub fn validate(&self) -> u32 {
        222
    }
}
"#,
        )
        .unwrap();

        assert!(
            hash_anchor(&temp_dir, "crates/vox-demo-test/src/missing.rs").is_err(),
            "missing crate source file must fail closed"
        );
        assert!(
            hash_anchor(&temp_dir, "vox_demo_test::missing_symbol").is_err(),
            "missing Rust symbol must fail closed"
        );
        assert!(
            hash_anchor(&temp_dir, "vox-missing-crate").is_err(),
            "missing bare crate must fail closed"
        );
        assert!(
            hash_anchor(&temp_dir, "docs/some_dir/missing.toml").is_err(),
            "missing path outside crates must fail closed"
        );

        let beta_hash = hash_anchor(&temp_dir, "crates/vox-demo-test/src/lib.rs#Beta::validate")
            .expect("Beta::validate AST span should hash");
        let alpha_hash = hash_anchor(&temp_dir, "crates/vox-demo-test/src/lib.rs#Alpha::validate")
            .expect("Alpha::validate AST span should hash");
        assert_ne!(
            beta_hash, alpha_hash,
            "Beta::validate and Alpha::validate must resolve to distinct AST spans"
        );
        assert_eq!(
            beta_hash,
            hash_normalized_code("pub fn validate(&self) -> u32 {\n        222\n    }"),
            "Beta::validate hash must match Beta's method body via AST span"
        );

        let beta_rust_sym_hash = hash_anchor(&temp_dir, "vox_demo_test::Beta::validate")
            .expect("vox_demo_test::Beta::validate should resolve via AST");
        assert_eq!(beta_rust_sym_hash, beta_hash);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_hash_anchor_jailed_rejects_traversal_abs_symlink_secrets_and_missing_ext() {
        let ns = std::time::SystemTime::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default()
            .as_nanos();
        let base =
            std::env::temp_dir().join(format!("vox-hasher-jail-{}-{ns}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let repo = base.join("repo");
        let outside = base.join("outside.txt");
        fs::create_dir_all(repo.join("crates/vox-demo/src")).unwrap();
        fs::create_dir_all(repo.join(".github/workflows")).unwrap();
        fs::create_dir_all(repo.join("target/debug")).unwrap();
        fs::create_dir_all(repo.join("node_modules/pkg")).unwrap();
        fs::write(&outside, "secret outside content\n").unwrap();
        fs::write(repo.join("AGENTS.md"), "# Agents\n").unwrap();
        fs::write(repo.join(".voxignore"), "target/\n").unwrap();
        fs::write(repo.join(".env"), "TOKEN=secret\n").unwrap();
        fs::write(repo.join("server.pem"), "KEY\n").unwrap();
        fs::write(repo.join("local.sqlite3"), "DB\n").unwrap();
        fs::write(repo.join(".github/workflows/ci.yml"), "name: CI\n").unwrap();
        fs::write(repo.join(".github/CODEOWNERS"), "* @team\n").unwrap();
        fs::write(repo.join("target/debug/out.rs"), "pub fn x() {}\n").unwrap();
        fs::write(repo.join("node_modules/pkg/index.js"), "export {};\n").unwrap();
        fs::write(
            repo.join("crates/vox-demo/Cargo.toml"),
            "[package]\nname = \"vox-demo\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        fs::write(repo.join("crates/vox-demo/src/lib.rs"), "pub fn ok() {}\n").unwrap();

        // Allowed jailed paths (including mounted markdown, .voxignore, and .github/*.yml)
        assert!(is_safe_jailed_anchor_rel_path(&repo, "AGENTS.md"));
        assert!(is_safe_jailed_anchor_rel_path(&repo, ".voxignore"));
        assert!(is_safe_jailed_anchor_rel_path(
            &repo,
            ".github/workflows/ci.yml"
        ));
        assert!(hash_anchor(&repo, "AGENTS.md").is_ok());

        // Rejected traversal, absolute paths, Windows drives, NUL, secrets, build dirs
        for bad in [
            "../outside.txt",
            "crates/../../outside.txt",
            "/etc/passwd",
            "C:/Windows/win.ini",
            "C:\\Windows\\win.ini",
            "AGENTS.md\0",
            "./AGENTS.md",
            ".env",
            "server.pem",
            "local.sqlite3",
            ".github/CODEOWNERS",
            "target/debug/out.rs",
            "node_modules/pkg/index.js",
        ] {
            assert!(
                !is_safe_jailed_anchor_rel_path(&repo, bad),
                "is_safe_jailed_anchor_rel_path must reject `{bad}`"
            );
            assert!(
                hash_anchor(&repo, bad).is_err(),
                "hash_anchor must reject `{bad}`"
            );
        }

        // Bare missing filename with extension must fail closed
        assert!(
            hash_anchor(&repo, "missing.toml").is_err(),
            "missing bare filename with extension must fail closed"
        );
        // Malformed Rust symbol segments must fail closed
        assert!(hash_anchor(&repo, "vox_demo::../outside::foo").is_err());

        // External symlink must fail closed
        #[cfg(unix)]
        {
            let link = repo.join("crates/vox-demo/src/ext_link.rs");
            std::os::unix::fs::symlink(&outside, &link).unwrap();
            assert!(!is_safe_jailed_anchor_rel_path(
                &repo,
                "crates/vox-demo/src/ext_link.rs"
            ));
            assert!(
                hash_anchor(&repo, "crates/vox-demo/src/ext_link.rs").is_err(),
                "external symlink must fail closed"
            );

            let dir_link = repo.join("crates/vox-linked-dir");
            fs::create_dir_all(&dir_link).unwrap();
            std::os::unix::fs::symlink(&outside, dir_link.join("Cargo.toml")).unwrap();
            assert!(
                hash_anchor(&repo, "crates/vox-linked-dir").is_err(),
                "symlinked directory fallback file must fail closed"
            );
        }

        let _ = fs::remove_dir_all(&base);
    }
}
