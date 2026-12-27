use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

const NEGATION_TOKENS: &[&str] = &["not", "never", "cannot", "without", "forbid", "prohibit"];

pub(super) fn extract_fences(md: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut active = false;
    let mut cur = String::new();
    for line in md.lines() {
        if line.trim_start().starts_with("```") {
            cur.push_str(line);
            cur.push('\n');
            if active {
                out.push(std::mem::take(&mut cur));
                active = false;
            } else {
                active = true;
            }
        } else if active {
            cur.push_str(line);
            cur.push('\n');
        }
    }
    out
}

pub(super) fn extract_kb_summary(md: &str) -> String {
    let Some(s) = md.find("<!-- kb:summary -->") else {
        return String::new();
    };
    let rest = &md[s + "<!-- kb:summary -->".len()..];
    rest.find("<!-- /kb:summary -->")
        .map(|e| rest[..e].trim().to_string())
        .unwrap_or_default()
}

fn strip_line_range_citations(text: &str) -> String {
    static CITATION_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = CITATION_RE.get_or_init(|| {
        regex::Regex::new(r"(?:\[[^\s\[\]]+:L\d+(?:-L\d+)?\]|[^\s()\[\]]+#L\d+(?:-L\d+)?)")
            .expect("valid line-range citation regex")
    });
    re.replace_all(text, " ").into_owned()
}

pub(super) fn extract_numbers(s: &str) -> BTreeSet<String> {
    let cleaned = strip_line_range_citations(s);
    cleaned
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .map(|w| w.trim_matches('.'))
        .filter(|w| !w.is_empty() && w.chars().any(|c| c.is_ascii_digit()))
        .map(str::to_string)
        .collect()
}

fn is_wildcard_number(n: &str) -> bool {
    matches!(n, "0" | "1")
}

/// Evaluate numeric grounding between original and rewritten text against `cited_numbers`.
/// Returns `(unjustified_dropped_numbers, uncited_new_numbers)`.
///
/// Every newly introduced number (`new_nums \ orig_nums`) MUST exist in `cited_numbers`, and
/// `"0"` / `"1"` never act as universal wildcards excusing unrelated dropped numbers.
pub(super) fn check_numeric_grounding(
    orig_nums: &BTreeSet<String>,
    new_nums: &BTreeSet<String>,
    cited_numbers: &BTreeSet<String>,
) -> (Vec<String>, Vec<String>) {
    let added: Vec<&String> = new_nums.difference(orig_nums).collect();
    let uncited_new: Vec<String> = added
        .iter()
        .filter(|n| !cited_numbers.contains(**n))
        .map(|n| (*n).clone())
        .collect();

    let non_wildcard_cited_added_count = added
        .iter()
        .filter(|n| cited_numbers.contains(**n) && !is_wildcard_number(n.as_str()))
        .count();
    let wildcard_cited_added = added
        .iter()
        .any(|n| cited_numbers.contains(*n) && is_wildcard_number(n.as_str()));

    let mut non_wildcard_drops = Vec::new();
    let mut wildcard_drops = Vec::new();
    for d in orig_nums.difference(new_nums) {
        if is_wildcard_number(d.as_str()) {
            wildcard_drops.push(d.clone());
        } else {
            non_wildcard_drops.push(d.clone());
        }
    }

    if non_wildcard_drops.is_empty() && wildcard_drops.is_empty() {
        return (Vec::new(), uncited_new);
    }

    if !uncited_new.is_empty() {
        let mut all_dropped = non_wildcard_drops;
        all_dropped.extend(wildcard_drops);
        all_dropped.sort();
        return (all_dropped, uncited_new);
    }

    let mut dropped_numbers = Vec::new();
    let non_wildcard_covered = non_wildcard_drops.len() <= non_wildcard_cited_added_count;
    let remaining_non_wildcard_budget = if non_wildcard_covered {
        non_wildcard_cited_added_count.saturating_sub(non_wildcard_drops.len())
    } else {
        dropped_numbers.extend(non_wildcard_drops);
        0
    };

    if !wildcard_drops.is_empty()
        && !wildcard_cited_added
        && remaining_non_wildcard_budget < wildcard_drops.len()
    {
        dropped_numbers.extend(wildcard_drops);
    }

    dropped_numbers.sort();
    (dropped_numbers, uncited_new)
}

pub(super) fn extract_backtick_tokens(s: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut parts = s.split('`');
    let _ = parts.next();
    while let Some(code) = parts.next() {
        let trimmed = code.trim();
        if !trimmed.is_empty() {
            out.insert(trimmed.to_string());
        }
        let _ = parts.next();
    }
    out
}

pub(super) fn extract_negations(s: &str) -> BTreeSet<String> {
    s.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphabetic())
        .filter(|w| NEGATION_TOKENS.contains(w))
        .map(str::to_string)
        .collect()
}

/// Resolve an evidence file path jailed strictly inside `repo_root`, enforcing the evidence
/// allowlist (`is_permitted_evidence_rel_path`) and rejecting `..`, backslashes, absolute paths,
/// and symlinks along any path component below `repo_root`.
fn resolve_jailed_repo_file(repo_root: &Path, raw_rel: &str) -> Option<std::path::PathBuf> {
    let rel = raw_rel.trim();
    if rel.is_empty() || rel.contains('\\') || rel.contains('\0') {
        return None;
    }
    let path = Path::new(rel);
    if path.is_absolute() {
        return None;
    }
    let mut normal_segments = Vec::new();
    for comp in path.components() {
        match comp {
            std::path::Component::Normal(seg) => normal_segments.push(seg),
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir
            | std::path::Component::RootDir
            | std::path::Component::Prefix(_) => return None,
        }
    }
    if normal_segments.is_empty() {
        return None;
    }
    let norm_rel = normal_segments
        .iter()
        .map(|s| s.to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    if !crate::claims::resolver::is_permitted_evidence_rel_path(repo_root, &norm_rel) {
        return None;
    }
    let canon_root = fs::canonicalize(repo_root).ok()?;
    let mut cur = repo_root.to_path_buf();
    for seg in &normal_segments {
        cur.push(seg);
        let meta = fs::symlink_metadata(&cur).ok()?;
        if meta.file_type().is_symlink() {
            return None;
        }
    }
    let canon_file = fs::canonicalize(&cur).ok()?;
    if !canon_file.starts_with(&canon_root) || !canon_file.is_file() {
        return None;
    }
    Some(canon_file)
}

/// Extract numeric literals from on-disk line spans identified by `[path:Lstart-Lend]` citations (`D-05`).
/// Paths are jailed strictly inside `repo_root` and checked against `is_permitted_evidence_rel_path`.
pub fn extract_cited_numbers_from_evidence(
    repo_root: &Path,
    evidence_citations: &[String],
) -> BTreeSet<String> {
    let mut numbers = BTreeSet::new();
    for citation in evidence_citations {
        let trimmed = citation
            .trim()
            .trim_start_matches('[')
            .trim_end_matches(']');
        let Some((path_part, range_part)) = trimmed.rsplit_once(":L") else {
            continue;
        };
        let Some(canon_file) = resolve_jailed_repo_file(repo_root, path_part) else {
            continue;
        };
        let Ok(content) = vox_bounded_fs::read_utf8_path_capped(&canon_file) else {
            continue;
        };
        let (start, end) = if let Some((s_str, e_str)) = range_part.split_once("-L") {
            let s = s_str.parse::<usize>().unwrap_or(0);
            let e = e_str.parse::<usize>().unwrap_or(0);
            (s, e)
        } else if let Ok(s) = range_part.parse::<usize>() {
            (s, s)
        } else {
            continue;
        };
        if start == 0 || end < start {
            continue;
        }
        let norm_content = content.replace("\r\n", "\n");
        for (idx, line) in norm_content.lines().enumerate() {
            let line_num = idx + 1;
            if line_num >= start && line_num <= end {
                for token in line
                    .split(|c: char| !c.is_ascii_digit() && c != '.')
                    .map(|w| w.trim_matches('.'))
                    .filter(|w| !w.is_empty() && w.chars().any(|c| c.is_ascii_digit()))
                {
                    numbers.insert(token.to_string());
                }
            }
        }
    }
    numbers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_cited_numbers_enforces_permitted_evidence_allowlist() {
        let ns = std::time::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "vox-evidence-allowlist-{}-{ns}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("docs/src")).unwrap();
        fs::write(root.join("src/ok.rs"), "pub const ALLOWED_NUM: u64 = 77;\n").unwrap();
        fs::write(root.join(".env"), "API_PORT=8888\n").unwrap();
        fs::write(root.join("docs/src/doc.md"), "Circular doc number 6666.\n").unwrap();

        let cits = vec![
            "[src/ok.rs:L1-L1]".to_string(),
            "[.env:L1-L1]".to_string(),
            "[docs/src/doc.md:L1-L1]".to_string(),
        ];
        let nums = extract_cited_numbers_from_evidence(&root, &cits);
        assert!(nums.contains("77"), "{nums:?}");
        assert!(!nums.contains("8888"), ".env must be rejected: {nums:?}");
        assert!(
            !nums.contains("6666"),
            "markdown doc must be rejected as circular evidence: {nums:?}"
        );
        let _ = fs::remove_dir_all(&root);
    }
}
