//! Ground-truth evidence span resolution for files, contracts, CLI operations, and Rust AST symbols.

use std::fs;
use std::path::Path;

use crate::claims::llm_verifier::EvidenceSpan;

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
    let full = repo_root.join(rel);
    if !full.is_file() {
        return None;
    }
    let text = fs::read_to_string(&full).ok()?;
    let head: Vec<&str> = text.lines().take(25).collect();
    let end = head.len().max(1);
    Some(EvidenceSpan {
        citation: format!("[{rel}:L1-L{end}]"),
        text: head.join("\n"),
    })
}

/// Line of `needle` (case-insensitive) in a repo file, as a one-line citation.
pub(crate) fn contract_line_citation(repo_root: &Path, rel: &str, needle: &str) -> Option<String> {
    let text = fs::read_to_string(repo_root.join(rel)).ok()?;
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
    if subcmds.is_empty() {
        return file_head(repo_root, rel);
    }

    let text = fs::read_to_string(repo_root.join(rel)).ok()?;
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
    let full = repo_root.join(rel_file);
    if !full.is_file() {
        return None;
    }
    let text = fs::read_to_string(&full).ok()?;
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
        .max_depth(4)
        .into_iter()
        .flatten()
    {
        let p = entry.path();
        if p.is_file()
            && p.extension().is_some_and(|e| e == "rs")
            && !candidate_files.contains(&p.to_path_buf())
        {
            candidate_files.push(p.to_path_buf());
        }
    }

    for fpath in candidate_files {
        let rel = fpath
            .strip_prefix(repo_root)
            .unwrap_or(&fpath)
            .to_string_lossy()
            .replace('\\', "/");
        if let Some(span) = symbol_ast_span(repo_root, &rel, symbol_name) {
            return Some(span);
        }
    }
    None
}
