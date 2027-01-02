//! Contract test: production `vox-db` code must never call `last_insert_rowid()` or
//! execute `SELECT last_insert_rowid()`.
//!
//! All row-id reads after `INSERT` must use atomic `INSERT ... RETURNING <pk_or_rowid>`
//! (with conflict-path fallback `SELECT` for `INSERT OR IGNORE` / `ON CONFLICT DO NOTHING`)
//! so concurrent tasks sharing a `GuardedConnection` cannot race on connection-local
//! `last_insert_rowid` state.

use std::fs;
use std::path::{Path, PathBuf};

/// Strip `//` line comments outside double-quoted string literals.
fn strip_line_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut in_string = false;
    let mut escaped = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            in_string = true;
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            return &line[..i];
        }
        i += 1;
    }
    line
}

/// Returns true if `code` starts or contains a `#[cfg(test)]` or `#[cfg(all(test, ...))]` attribute.
fn is_cfg_test_attr(code: &str) -> bool {
    let compact: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    compact.contains("#[cfg(test)]")
        || compact.contains("#[cfg(all(test,")
        || compact.contains("#[cfg(all(test))]")
}

/// Count `{`, `}`, and `;` transitions outside double-quoted string literals on a single
/// comment-stripped line, updating `pending_cfg_test`, `in_cfg_test_block`, and `brace_depth`.
fn advance_cfg_test_state(
    code: &str,
    pending_cfg_test: &mut bool,
    in_cfg_test_block: &mut bool,
    brace_depth: &mut usize,
) {
    let bytes = code.as_bytes();
    let mut i = 0;
    let mut in_string = false;
    let mut escaped = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'{' => {
                if *pending_cfg_test {
                    *pending_cfg_test = false;
                    *in_cfg_test_block = true;
                    *brace_depth = 1;
                } else if *in_cfg_test_block {
                    *brace_depth += 1;
                }
            }
            b'}' => {
                if *in_cfg_test_block {
                    *brace_depth = brace_depth.saturating_sub(1);
                    if *brace_depth == 0 {
                        *in_cfg_test_block = false;
                    }
                }
            }
            b';' => {
                if *pending_cfg_test {
                    // E.g. `#[cfg(test)] mod tests;`
                    *pending_cfg_test = false;
                }
            }
            _ => {}
        }
        i += 1;
    }
}

/// Scan a Rust source string and return `(1-based line_no, trimmed_line)` for every
/// non-comment, non-`#[cfg(test)]` occurrence of `last_insert_rowid`.
fn find_last_insert_rowid_violations(src: &str) -> Vec<(usize, String)> {
    let mut violations = Vec::new();
    let mut pending_cfg_test = false;
    let mut in_cfg_test_block = false;
    let mut brace_depth = 0usize;

    for (idx, line) in src.lines().enumerate() {
        let line_no = idx + 1;
        let code = strip_line_comment(line);
        let trimmed = code.trim();

        let was_in_test = in_cfg_test_block;
        if !in_cfg_test_block && !pending_cfg_test && is_cfg_test_attr(trimmed) {
            pending_cfg_test = true;
        }

        let in_test_before_advance = was_in_test || pending_cfg_test;
        if pending_cfg_test || in_cfg_test_block {
            advance_cfg_test_state(
                code,
                &mut pending_cfg_test,
                &mut in_cfg_test_block,
                &mut brace_depth,
            );
        }

        if in_test_before_advance || in_cfg_test_block {
            continue;
        }

        if code.contains("last_insert_rowid") {
            violations.push((line_no, line.trim().to_string()));
        }
    }

    violations
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries =
        fs::read_dir(dir).unwrap_or_else(|e| panic!("failed to read {}: {e}", dir.display()));
    for entry in entries {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

#[test]
fn no_production_last_insert_rowid_in_vox_db() {
    let src_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect_rs_files(&src_root, &mut files);
    files.sort();
    assert!(
        !files.is_empty(),
        "expected Rust source files under {}",
        src_root.display()
    );

    let mut all_violations = Vec::new();
    for path in files {
        let content = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
        let rel = path.strip_prefix(&src_root).unwrap_or(&path);
        for (line_no, snippet) in find_last_insert_rowid_violations(&content) {
            all_violations.push(format!("src/{}:{}: {}", rel.display(), line_no, snippet));
        }
    }

    assert!(
        all_violations.is_empty(),
        "Found forbidden production `last_insert_rowid` usage(s) in vox-db \
         (use atomic `INSERT ... RETURNING <pk_or_rowid>` instead):\n{}",
        all_violations.join("\n")
    );
}

#[test]
fn scanner_mutation_self_test() {
    let sample_method = r#"
pub async fn bad_method(conn: &Connection) -> i64 {
    conn.last_insert_rowid()
}
"#;
    let v_method = find_last_insert_rowid_violations(sample_method);
    assert_eq!(
        v_method.len(),
        1,
        "must detect conn.last_insert_rowid(), got: {v_method:?}"
    );
    assert_eq!(v_method[0].0, 3);

    let sample_sql = r#"
pub async fn bad_sql(conn: &Connection) {
    let _ = conn.query("SELECT last_insert_rowid()", ()).await;
}
"#;
    let v_sql = find_last_insert_rowid_violations(sample_sql);
    assert_eq!(
        v_sql.len(),
        1,
        "must detect SELECT last_insert_rowid(), got: {v_sql:?}"
    );
    assert_eq!(v_sql[0].0, 3);

    let sample_comments_and_tests = r#"
/// Doc comment mentioning last_insert_rowid() is allowed.
// Inline comment mentioning last_insert_rowid() is allowed.
pub fn ok_fn() -> i64 {
    let x = 42; // trailing comment about last_insert_rowid()
    x
}

#[cfg(test)]
mod tests {
    fn helper() {
        let _ = conn.last_insert_rowid();
        let _ = "SELECT last_insert_rowid()";
    }
}

#[cfg(all(test, feature = "local"))]
mod local_tests {
    fn pool_race_test() {
        let _ = db.connection().last_insert_rowid();
    }
}
"#;
    let v_clean = find_last_insert_rowid_violations(sample_comments_and_tests);
    assert!(
        v_clean.is_empty(),
        "must ignore comments and #[cfg(test)] blocks, got: {v_clean:?}"
    );

    let sample_after_cfg_test = r#"
#[cfg(test)]
mod tests {
    fn ok() { let _ = conn.last_insert_rowid(); }
}

pub fn leaked_after_test_mod() {
    let _ = conn.last_insert_rowid();
}
"#;
    let v_after = find_last_insert_rowid_violations(sample_after_cfg_test);
    assert_eq!(
        v_after.len(),
        1,
        "must resume scanning after #[cfg(test)] block closes, got: {v_after:?}"
    );
    assert_eq!(v_after[0].0, 8);
}
