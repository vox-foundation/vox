//! Ground-truth evidence span resolution for files, contracts, CLI operations, and Rust AST symbols.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use crate::claims::llm_verifier::EvidenceSpan;
use crate::claims::resolver::GroundTruthRegistry;

const ANCHOR_TOKEN_STOPWORDS: &[&str] = &[
    "crates", "src", "lib", "mod", "main", "vox", "docs", "rust", "file", "test", "spec", "code",
    "data", "type", "impl", "with", "from", "this", "that",
];

/// Security allowlist for repository-relative paths permitted to serve as ground-truth evidence
/// (`NLI-01`, `NLI-02`).
pub(crate) fn is_permitted_evidence_rel_path(repo_root: &Path, rel: &str) -> bool {
    crate::claims::resolver::is_permitted_evidence_rel_path(repo_root, rel)
}

/// Safely extract YAML frontmatter `code_anchors:` list, tolerating UTF-8 BOM, CRLF, or missing
/// frontmatter.
#[allow(dead_code)]
pub(crate) fn extract_frontmatter_code_anchors(markdown: &str) -> Vec<String> {
    let stripped_bom = markdown.strip_prefix('\u{feff}').unwrap_or(markdown);
    let normalized = stripped_bom.replace("\r\n", "\n");
    let Some(rest) = normalized.strip_prefix("---\n") else {
        return Vec::new();
    };
    let fm = if let Some((head, _)) = rest.split_once("\n---\n") {
        head
    } else if let Some((head, _)) = rest.split_once("\n---") {
        head
    } else {
        return Vec::new();
    };
    let Ok(val) = serde_yaml::from_str::<serde_yaml::Value>(fm) else {
        return Vec::new();
    };
    let Some(arr) = val.get("code_anchors").and_then(|v| v.as_sequence()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in arr {
        if let Some(s) = item.as_str() {
            let trimmed = s.trim();
            if !trimmed.is_empty() && !out.iter().any(|existing| existing == trimmed) {
                out.push(trimmed.to_string());
            }
        }
    }
    out
}

#[allow(dead_code)]
fn collect_meaningful_tokens(text: &str, out: &mut HashSet<String>) {
    for part in text.split(|c: char| !c.is_ascii_alphanumeric()) {
        let lower = part.to_ascii_lowercase();
        if lower.len() >= 4 && !ANCHOR_TOKEN_STOPWORDS.contains(&lower.as_str()) {
            out.insert(lower);
        }
    }
}

#[allow(dead_code)]
fn anchor_meaningful_tokens(anchor: &str) -> HashSet<String> {
    let mut tokens = HashSet::new();
    let trimmed = anchor.trim();
    if trimmed.is_empty() {
        return tokens;
    }
    let (path_part, sym_opt) = match trimmed.split_once('#') {
        Some((p, s)) => (p.trim(), Some(s.trim())),
        None => (trimmed, None),
    };
    if let Some(sym) = sym_opt {
        collect_meaningful_tokens(sym, &mut tokens);
    }
    if sym_opt.is_none() && path_part.contains("::") && !path_part.contains('/') {
        collect_meaningful_tokens(path_part, &mut tokens);
        return tokens;
    }

    let path_norm = path_part
        .replace('\\', "/")
        .split(':')
        .next()
        .unwrap_or(path_part)
        .trim_end_matches('/')
        .to_string();
    if let Some(crate_name) = path_norm
        .strip_prefix("crates/")
        .and_then(|rest| rest.split('/').next())
    {
        collect_meaningful_tokens(crate_name, &mut tokens);
    } else if path_norm.starts_with("vox-")
        && let Some(crate_name) = path_norm.split('/').next()
    {
        collect_meaningful_tokens(crate_name, &mut tokens);
    }
    if let Some(last_seg) = path_norm.rsplit('/').next() {
        let stem = last_seg.rsplit_once('.').map_or(last_seg, |(s, _)| s);
        collect_meaningful_tokens(stem, &mut tokens);
    }
    tokens
}

/// Return document-level `code_anchors` that share at least one meaningful lexical token
/// (`len >= 4`, non-stopword) with `claim_text`.
#[allow(dead_code)]
pub fn inherit_relevant_doc_anchors(claim_text: &str, doc_code_anchors: &[String]) -> Vec<String> {
    if claim_text.trim().is_empty() || doc_code_anchors.is_empty() {
        return Vec::new();
    }
    let mut claim_tokens = HashSet::new();
    collect_meaningful_tokens(claim_text, &mut claim_tokens);
    if claim_tokens.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for anchor in doc_code_anchors {
        let anchor_tokens = anchor_meaningful_tokens(anchor);
        if anchor_tokens.iter().any(|tok| claim_tokens.contains(tok))
            && !out.iter().any(|existing| existing == anchor)
        {
            out.push(anchor.clone());
        }
    }
    out
}

/// Inline-code tokens (`` `like/this` ``) of a Markdown document, deduplicated.
pub(super) fn inline_code_tokens(markdown: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = markdown;
    while let Some(open) = rest.find('`') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('`') else { break };
        let tok = &after[..close];
        if !tok.is_empty() && !tok.contains('\n') && tok.len() < 200 {
            out.push(tok.to_string());
        }
        rest = &after[close + 1..];
    }
    out.sort();
    out.dedup();
    out
}

/// Head of a real file as an evidence span (`[path:L1-Lk]`, at most 25 lines).
pub(super) fn file_head(repo_root: &Path, rel: &str) -> Option<EvidenceSpan> {
    if !is_permitted_evidence_rel_path(repo_root, rel) {
        return None;
    }
    let full = repo_root.join(rel);
    if !full.is_file() {
        return None;
    }
    let text = vox_bounded_fs::read_utf8_path_capped(&full).ok()?;
    let head: Vec<&str> = text.lines().take(25).collect();
    let end = head.len().max(1);
    Some(EvidenceSpan {
        citation: format!("[{rel}:L1-L{end}]"),
        text: head.join("\n"),
    })
}

const WINDOW_LINES: usize = 24;
const MAX_WINDOWS: usize = 3;
/// What an exact code name from the claim is worth against one ordinary word.
const NAME_WEIGHT: usize = 4;

/// The parts of the files or crates a claim names that talk about what it says: up to
/// [`MAX_WINDOWS`] stretches of non-test code sharing a code name, or several words, with it.
/// The top of a file or a crate's header rarely settles a claim either way.
///
// ponytail: word overlap scanned per claim; build a full inverted index if scans get slow.
pub(super) fn relevant_windows(
    registry: &GroundTruthRegistry,
    claim_anchors: &[String],
    claim_text: &str,
) -> Vec<EvidenceSpan> {
    let mut places: Vec<String> = claim_anchors
        .iter()
        .filter_map(|anchor| {
            let place = anchor.split('#').next()?.trim().trim_end_matches('/');
            if place.contains('/') {
                Some(place.to_string())
            } else {
                place.starts_with("vox-").then(|| format!("crates/{place}"))
            }
        })
        .collect();
    if places.is_empty() {
        // The page names code without saying where it lives.
        for anchor in claim_anchors {
            let name = anchor.rsplit("::").next().unwrap_or(anchor);
            places.extend_from_slice(registry.files_using_code_name(name));
        }
    }
    places.sort();
    places.dedup();

    // Code names the claim gives in backticks, minus the places themselves.
    let names: HashSet<String> = claim_text
        .split('`')
        .skip(1)
        .step_by(2)
        .map(|code| code.trim().trim_end_matches("()"))
        .filter(|code| {
            !places
                .iter()
                .any(|p| p.contains(code.trim_end_matches('/')))
        })
        .filter_map(|code| code.rsplit("::").next())
        .filter(|n| {
            n.len() >= 4
                && n.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        })
        .map(str::to_string)
        .collect();
    let mut words = HashSet::new();
    collect_meaningful_tokens(claim_text, &mut words);
    let mut place_words = HashSet::new();
    for place in &places {
        collect_meaningful_tokens(place, &mut place_words);
    }
    words.retain(|w| !place_words.contains(w));
    if names.is_empty() && words.len() < NAME_WEIGHT {
        return Vec::new();
    }

    let any_of = |terms: &HashSet<String>, whole: bool| {
        let mut alts: Vec<String> = terms.iter().map(|t| regex::escape(t)).collect();
        // Longest first, so a word that starts another word does not hide it.
        alts.sort_by_key(|t| (std::cmp::Reverse(t.len()), t.clone()));
        let b = if whole { r"\b" } else { "" };
        (!alts.is_empty())
            .then(|| regex::Regex::new(&format!("{b}(?:{}){b}", alts.join("|"))).ok())
            .flatten()
    };
    let (name_re, word_re) = (any_of(&names, true), any_of(&words, false));

    let step = WINDOW_LINES / 2;
    let mut scored: Vec<(usize, usize, EvidenceSpan)> = Vec::new();
    for place in &places {
        for source in registry.source_texts(place).iter() {
            // Window `w` covers lines `w * step .. w * step + WINDOW_LINES`.
            let mut hits: BTreeMap<usize, HashSet<(bool, &str)>> = BTreeMap::new();
            for (re, text, is_name) in [
                (&name_re, &source.text, true),
                (&word_re, &source.lower, false),
            ] {
                let Some(re) = re else { continue };
                for m in re.find_iter(text) {
                    let line = source.line_starts.partition_point(|s| *s <= m.start()) - 1;
                    let w = line / step;
                    hits.entry(w).or_default().insert((is_name, m.as_str()));
                    if w > 0 {
                        hits.entry(w - 1).or_default().insert((is_name, m.as_str()));
                    }
                }
            }
            for (w, found) in hits {
                let score: usize = found
                    .iter()
                    .map(|(is_name, _)| if *is_name { NAME_WEIGHT } else { 1 })
                    .sum();
                if score < NAME_WEIGHT {
                    continue;
                }
                let first = w * step;
                let end = (first + WINDOW_LINES).min(source.line_starts.len());
                let stop = source
                    .line_starts
                    .get(end)
                    .copied()
                    .unwrap_or(source.text.len());
                scored.push((
                    score,
                    w,
                    EvidenceSpan {
                        citation: format!("[{}:L{}-L{end}]", source.rel, first + 1),
                        text: source.text[source.line_starts[first]..stop]
                            .trim_end()
                            .to_string(),
                    },
                ));
            }
        }
    }
    // Stable sort: ties keep path and line order, so the same tree always gives the same evidence.
    scored.sort_by_key(|(score, ..)| std::cmp::Reverse(*score));
    let file_of = |span: &EvidenceSpan| span.citation.split(":L").next().map(str::to_string);
    let mut picked: Vec<(Option<String>, usize, EvidenceSpan)> = Vec::new();
    for (_, w, span) in scored {
        let file = file_of(&span);
        // Neighbouring windows share half their lines.
        if picked
            .iter()
            .any(|(f, other, _)| *f == file && other.abs_diff(w) < 2)
        {
            continue;
        }
        picked.push((file, w, span));
        if picked.len() == MAX_WINDOWS {
            break;
        }
    }
    picked.into_iter().map(|(_, _, span)| span).collect()
}

/// Line of `needle` (case-insensitive) in a repo file, as a one-line citation.
pub(crate) fn contract_line_citation(repo_root: &Path, rel: &str, needle: &str) -> Option<String> {
    if !is_permitted_evidence_rel_path(repo_root, rel) {
        return None;
    }
    let text = vox_bounded_fs::read_utf8_path_capped(&repo_root.join(rel)).ok()?;
    let needle = needle.to_ascii_lowercase();
    let idx = text
        .lines()
        .position(|l| l.to_ascii_lowercase().contains(&needle))?;
    Some(format!("[{rel}:L{0}-L{0}]", idx + 1))
}

/// Resolve a `vox <subcmd...>` CLI command mention to its `operations:` entry span in
/// `contracts/cli/command-registry.yaml`.
pub(super) fn cli_command_contract_span(
    repo_root: &Path,
    normalized_target: &str,
) -> Option<EvidenceSpan> {
    let norm = normalized_target.trim();
    if let Some(after_cargo) = norm.strip_prefix("cargo run -p ") {
        let pkg = after_cargo.split_whitespace().next().unwrap_or("");
        if pkg != "vox-cli" && !pkg.is_empty() {
            return file_head(repo_root, &format!("crates/{pkg}/Cargo.toml"));
        }
    }

    let cmd_str = norm
        .strip_prefix("cargo run -p vox-cli")
        .or_else(|| norm.strip_prefix("vox "))
        .unwrap_or(norm)
        .trim();

    let mut tokens = cmd_str.split_whitespace().peekable();
    while let Some(&tok) = tokens.peek() {
        if matches!(
            tok,
            "--" | "--json" | "--quiet" | "-q" | "--release" | "--interp"
        ) {
            tokens.next();
        } else if matches!(tok, "--features" | "--mode" | "--caps") {
            tokens.next();
            tokens.next();
        } else {
            break;
        }
    }

    let subcmds: Vec<&str> = tokens.take_while(|w| !w.starts_with('-')).collect();
    let rel = "contracts/cli/command-registry.yaml";
    if !is_permitted_evidence_rel_path(repo_root, rel) {
        return None;
    }
    if subcmds.is_empty() {
        return file_head(repo_root, rel);
    }

    let text = vox_bounded_fs::read_utf8_path_capped(&repo_root.join(rel)).ok()?;
    let lines: Vec<&str> = text.lines().collect();

    struct OpBlock {
        start_line: usize,
        end_line: usize,
        surface: String,
        path_segs: Vec<String>,
    }

    let mut blocks: Vec<OpBlock> = Vec::new();
    let mut cur: Option<OpBlock> = None;
    let mut in_ops = false;
    let mut in_path = false;

    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if !in_ops {
            if trimmed == "operations:" {
                in_ops = true;
            }
            continue;
        }
        if !line.starts_with(' ')
            && !line.starts_with('-')
            && !trimmed.is_empty()
            && !trimmed.starts_with('#')
        {
            if let Some(mut b) = cur.take() {
                b.end_line = idx;
                blocks.push(b);
            }
            break;
        }
        if let Some(rest) = trimmed.strip_prefix("- surface:") {
            if let Some(mut b) = cur.take() {
                b.end_line = idx;
                blocks.push(b);
            }
            cur = Some(OpBlock {
                start_line: idx + 1,
                end_line: lines.len(),
                surface: rest.trim().trim_matches('"').trim_matches('\'').to_string(),
                path_segs: Vec::new(),
            });
            in_path = false;
            continue;
        }
        if let Some(ref mut b) = cur {
            if trimmed == "path:" {
                in_path = true;
            } else if in_path {
                if let Some(seg) = trimmed.strip_prefix("- ") {
                    b.path_segs
                        .push(seg.trim().trim_matches('"').trim_matches('\'').to_string());
                } else if !trimmed.is_empty() && !trimmed.starts_with('#') {
                    in_path = false;
                }
            }
        }
    }
    if let Some(b) = cur {
        blocks.push(b);
    }

    let best = blocks
        .iter()
        .filter(|b| {
            b.surface == "vox-cli"
                && !b.path_segs.is_empty()
                && b.path_segs.len() <= subcmds.len()
                && b.path_segs
                    .iter()
                    .zip(subcmds.iter())
                    .all(|(seg, tok)| seg == tok)
        })
        .max_by_key(|b| b.path_segs.len())?;

    let start = best.start_line.max(1);
    let end = best.end_line.min(lines.len()).max(start);
    Some(EvidenceSpan {
        citation: format!("[{rel}:L{start}-L{end}]"),
        text: lines[start - 1..end].join("\n"),
    })
}

/// Locate a real AST symbol span in a file or crate as an EvidenceSpan.
pub(super) fn symbol_ast_span(
    repo_root: &Path,
    rel_file: &str,
    symbol: &str,
) -> Option<EvidenceSpan> {
    if !is_permitted_evidence_rel_path(repo_root, rel_file) {
        return None;
    }
    let full = repo_root.join(rel_file);
    if !full.is_file() {
        return None;
    }
    let text = vox_bounded_fs::read_utf8_path_capped(&full).ok()?;
    if let Some((start, end, slice_text)) =
        vox_graph_reader::ast::find_symbol_span_in_file(&full, &text, symbol)
    {
        return Some(EvidenceSpan {
            citation: format!("[{rel_file}:L{start}-L{end}]"),
            text: slice_text,
        });
    }
    None
}

/// Resolve a RustSymbol (e.g. `vox_actor_runtime::llm::infer_with_retry`) to its real AST span.
pub(super) fn resolve_rust_symbol_span(
    repo_root: &Path,
    symbol_path: &str,
) -> Option<EvidenceSpan> {
    let clean = symbol_path.trim();
    let parts: Vec<&str> = clean.split("::").collect();
    if parts.is_empty() {
        return None;
    }
    let root_mod = parts[0];
    let as_crate = root_mod.replace('_', "-");
    let crate_dir = repo_root.join("crates").join(&as_crate);
    if !crate_dir.is_dir() {
        return None;
    }
    let src_dir = crate_dir.join("src");
    if !src_dir.is_dir() {
        return None;
    }
    let symbol_name = parts.last().copied().unwrap_or(clean);
    let container_qualified = (parts.len() >= 2).then(|| parts[parts.len() - 2..].join("::"));
    let has_upper_container = parts.len() >= 2
        && parts[parts.len() - 2]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_uppercase());

    let mut candidate_files = Vec::new();
    if parts.len() > 2 {
        let submod = parts[1];
        let direct_file = src_dir.join(format!("{submod}.rs"));
        if direct_file.is_file() {
            candidate_files.push(direct_file);
        }
        let submod_dir_file = src_dir.join(submod).join("mod.rs");
        if submod_dir_file.is_file() {
            candidate_files.push(submod_dir_file);
        }
    }
    if src_dir.join("lib.rs").is_file() {
        candidate_files.push(src_dir.join("lib.rs"));
    }
    if src_dir.join("main.rs").is_file() {
        candidate_files.push(src_dir.join("main.rs"));
    }
    for entry in walkdir::WalkDir::new(&src_dir)
        .follow_links(false)
        .max_depth(4)
        .into_iter()
        .flatten()
    {
        let p = entry.path();
        if entry.file_type().is_file()
            && p.extension().is_some_and(|e| e == "rs")
            && !candidate_files.contains(&p.to_path_buf())
        {
            candidate_files.push(p.to_path_buf());
        }
    }

    if let Some(ref qual) = container_qualified {
        for fpath in &candidate_files {
            let rel = fpath
                .strip_prefix(repo_root)
                .unwrap_or(fpath)
                .to_string_lossy()
                .replace('\\', "/");
            if is_permitted_evidence_rel_path(repo_root, &rel)
                && let Some(span) = symbol_ast_span(repo_root, &rel, qual)
            {
                return Some(span);
            }
        }
    }
    if !has_upper_container {
        for fpath in &candidate_files {
            let rel = fpath
                .strip_prefix(repo_root)
                .unwrap_or(fpath)
                .to_string_lossy()
                .replace('\\', "/");
            if is_permitted_evidence_rel_path(repo_root, &rel)
                && let Some(span) = symbol_ast_span(repo_root, &rel, symbol_name)
            {
                return Some(span);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn relevant_windows_find_the_code_a_claim_is_about_and_skip_tests() {
        let root = std::env::temp_dir().join(format!("vox-windows-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("crates/vox-w/src")).unwrap();
        let filler = "// nothing here\n".repeat(60);
        fs::write(
            root.join("crates/vox-w/src/lib.rs"),
            format!(
                "//! Header.\n{filler}pub const RETRY_LIMIT: u32 = 7;\n{filler}\n#[cfg(test)]\nmod tests {{\n    const RETRY_LIMIT: u32 = 99;\n}}\n"
            ),
        )
        .unwrap();
        let find = |claim: &str| {
            let registry = GroundTruthRegistry::load(&root).unwrap();
            let anchors = vec!["RETRY_LIMIT".to_string(), "vox-w".to_string()];
            relevant_windows(&registry, &anchors, claim)
        };
        let spans = find("`vox-w` stops after `RETRY_LIMIT` tries.");
        assert!(!spans.is_empty());
        assert!(
            spans.iter().all(|s| s.text.contains("u32 = 7")),
            "{spans:?}"
        );
        assert!(find("`vox-w` is great.").is_empty());

        // A test module counts as one however it is declared.
        let lib = root.join("crates/vox-w/src/lib.rs");
        let text = fs::read_to_string(&lib).unwrap();
        for decl in ["pub(crate) mod tests", "#[allow(dead_code)]\nmod tests"] {
            fs::write(&lib, text.replace("mod tests", decl)).unwrap();
            let spans = find("`vox-w` stops after `RETRY_LIMIT` tries.");
            assert!(
                !spans.is_empty() && spans.iter().all(|s| s.text.contains("u32 = 7")),
                "{decl}: {spans:?}"
            );
        }

        // A code name alone finds the file that uses it.
        let registry = GroundTruthRegistry::load(&root).unwrap();
        let bare = vec!["RETRY_LIMIT".to_string()];
        let spans = relevant_windows(&registry, &bare, "`RETRY_LIMIT` is 9.");
        assert!(
            !spans.is_empty() && spans[0].text.contains("u32 = 7"),
            "{spans:?}"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn evidence_path_security_policy_allows_and_rejects_expected_paths() {
        let root =
            std::env::temp_dir().join(format!("vox-evidence-policy-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join(".gitignore"), "crates/vox-ignored/\n").unwrap();

        for allowed in [
            "crates/vox-doc-pipeline/src/lib.rs",
            "contracts/cli/command-registry.yaml",
            "docs/src/architecture/layers.toml",
            ".github/workflows/ci.yml",
            "Cargo.toml",
            "package.json",
        ] {
            assert!(
                is_permitted_evidence_rel_path(&root, allowed),
                "expected `{allowed}` to be permitted"
            );
        }

        for rejected in [
            "docs/src/other.md",
            "README.md",
            "AGENTS.md",
            "CLAUDE.md",
            "GEMINI.md",
            ".planning/phases/724/PLAN.yaml",
            "contracts/reports/docs-freshness/findings.v1.json",
            ".env",
            "crates/vox-demo/.env.local",
            "keys/a.pem",
            "crates/vox-demo/cert.pem",
            "foo.db",
            "crates/vox-db/local.sqlite3",
            "crates/vox-db/app.db-wal",
            "crates/vox-db/app.sqlite3-shm",
            "../Cargo.toml",
            "/etc/passwd",
            "C:/Windows/win.ini",
            "C:\\Windows\\win.ini",
            ".github/workflows/run.sh",
            "crates/vox-ignored/src/lib.rs",
        ] {
            assert!(
                !is_permitted_evidence_rel_path(&root, rejected),
                "expected `{rejected}` to be rejected"
            );
        }

        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn evidence_path_policy_and_file_head_reject_symlink_exfiltration() {
        let base = std::env::temp_dir().join(format!(
            "vox-evidence-symlink-reject-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let repo = base.join("repo");
        let outside = base.join("outside");
        fs::create_dir_all(repo.join("crates/vox-demo/src")).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(
            outside.join("secret.rs"),
            "pub const SECRET: &str = \"top-secret\";\n",
        )
        .unwrap();
        fs::write(
            repo.join("crates/vox-demo/src/real.rs"),
            "pub const OK: u32 = 1;\n",
        )
        .unwrap();

        let leak_file = repo.join("crates/vox-demo/src/leak.rs");
        std::os::unix::fs::symlink(outside.join("secret.rs"), &leak_file).unwrap();
        let leak_dir = repo.join("crates/vox-link");
        std::os::unix::fs::symlink(&outside, &leak_dir).unwrap();

        assert!(is_permitted_evidence_rel_path(
            &repo,
            "crates/vox-demo/src/real.rs"
        ));
        assert!(file_head(&repo, "crates/vox-demo/src/real.rs").is_some());

        assert!(
            !is_permitted_evidence_rel_path(&repo, "crates/vox-demo/src/leak.rs"),
            "symlink file pointing outside repo must be rejected"
        );
        assert!(
            file_head(&repo, "crates/vox-demo/src/leak.rs").is_none(),
            "file_head must not read symlinked file"
        );
        assert!(
            !is_permitted_evidence_rel_path(&repo, "crates/vox-link/secret.rs"),
            "path traversing symlinked directory must be rejected"
        );
        assert!(
            file_head(&repo, "crates/vox-link/secret.rs").is_none(),
            "file_head must not read through symlinked directory"
        );

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn extract_frontmatter_code_anchors_handles_bom_crlf_and_missing_frontmatter() {
        let md = "\u{feff}---\r\ntitle: \"Demo\"\r\ncode_anchors:\r\n  - \"crates/vox-doc-pipeline/src/lib.rs\"\r\n  - \"crates/vox-db/src/schema.rs#Schema\"\r\n---\r\n# Body\r\n";
        assert_eq!(
            extract_frontmatter_code_anchors(md),
            vec![
                "crates/vox-doc-pipeline/src/lib.rs".to_string(),
                "crates/vox-db/src/schema.rs#Schema".to_string(),
            ]
        );
        assert!(
            extract_frontmatter_code_anchors("# Plain heading without frontmatter\n").is_empty()
        );
    }

    #[test]
    fn inherit_relevant_doc_anchors_requires_meaningful_lexical_overlap() {
        let anchors = vec![
            "crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#apply_heal".to_string(),
            "crates/vox-orchestrator/src/scheduler.rs".to_string(),
        ];

        let matched = inherit_relevant_doc_anchors(
            "The openwiki healing step rewrites drifted prose safely.",
            &anchors,
        );
        assert_eq!(
            matched,
            vec!["crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#apply_heal".to_string()]
        );

        let unrelated = inherit_relevant_doc_anchors(
            "Contributors should follow standard commit message hygiene.",
            &anchors,
        );
        assert!(
            unrelated.is_empty(),
            "unrelated prose must not inherit document anchors, got {unrelated:?}"
        );
    }
}
