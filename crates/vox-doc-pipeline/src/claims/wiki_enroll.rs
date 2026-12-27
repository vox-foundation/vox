//! Deterministic enrollment of `code_anchors:` frontmatter on unanchored reader-facing docs.

use super::extractor::extract_mentions;
use super::gate::is_reader_facing_page;
use super::hasher::hash_anchor;
use super::ledger::seed_unverified_enrolled_anchors_in_ledger;
use super::resolver::{GroundTruthRegistry, is_permitted_evidence_rel_path};
use super::types::{MentionKind, ResolutionStatus};
use anyhow::{Context, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::{fs, sync::LazyLock};
use walkdir::WalkDir;

const CLI_CONTRACT: &str = "contracts/cli/command-registry.yaml";
const STOP: &str =
    "guide reference tutorial howto overview getting started using with from into that this";

static RE_MCP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bvox_[a-z][a-z0-9_]*\b").unwrap());
static RE_IDENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"`([A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*)`").unwrap()
});

/// Summary report emitted by [`enroll_reader_code_anchors`].
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct EnrollReport {
    pub scanned_reader_pages: usize,
    pub already_anchored_pages: usize,
    pub enrolled_pages: usize,
    pub skipped_no_high_confidence_anchor: usize,
    pub total_anchors_added: usize,
    pub newly_enrolled: BTreeMap<String, Vec<String>>,
}

/// Splice `code_anchors:` before the closing `---`, preserving BOM, EOL, and YAML comments.
pub fn splice_code_anchors_into_frontmatter(raw: &str, anchors: &[String]) -> Option<String> {
    if anchors.is_empty() {
        return None;
    }
    let bom_len = usize::from(raw.starts_with('\u{feff}')) * '\u{feff}'.len_utf8();
    let (bom, rest) = raw.split_at(bom_len);
    let nl = rest.find('\n')?;
    let eol = if rest[..nl].ends_with('\r') {
        "\r\n"
    } else {
        "\n"
    };
    if rest[..nl].trim_end_matches('\r').trim_end() != "---" {
        return None;
    }
    let (mut pos, mut close_at) = (nl + 1, None);
    while pos < rest.len() {
        let end = rest[pos..].find('\n').map_or(rest.len(), |i| pos + i);
        let line = rest[pos..end].trim_end_matches('\r');
        if line.trim_end() == "---" {
            close_at = Some(pos);
            break;
        }
        if line.trim().starts_with("code_anchors:") {
            return None;
        }
        pos = (end + 1).min(rest.len());
    }
    let close_at = close_at?;
    let mut blk = format!("code_anchors:{eol}");
    for a in anchors {
        let esc = a.replace('\\', "\\\\").replace('"', "\\\"");
        blk.push_str(&format!("  - \"{esc}\"{eol}"));
    }
    let out = format!("{bom}{}{blk}{}", &rest[..close_at], &rest[close_at..]);
    let fm = vox_kb_facets::frontmatter_yaml(&out)?;
    let val: serde_yaml::Value = serde_yaml::from_str(fm).ok()?;
    val.get("code_anchors")?.as_sequence()?;
    Some(out)
}

fn push_valid(root: &Path, out: &mut Vec<String>, cand: String) -> bool {
    let ok = out.len() < 5 && !out.contains(&cand) && hash_anchor(root, &cand).is_ok();
    if ok {
        out.push(cand);
    }
    ok
}

fn resolve_crate_anchor(root: &Path, name: &str, body: &str, rsyms: &[String]) -> Option<String> {
    let lib_rel = format!("crates/{name}/src/lib.rs");
    let lib_path = root.join(&lib_rel);
    if lib_path.is_file() {
        if let Ok(src) = vox_bounded_fs::read_utf8_path_capped(&lib_path) {
            let mut seen = HashSet::new();
            let cands = rsyms
                .iter()
                .flat_map(|s| [s.as_str(), s.rsplit("::").next().unwrap_or(s)])
                .chain(
                    RE_IDENT
                        .captures_iter(body)
                        .filter_map(|c| Some(c.get(1)?.as_str())),
                );
            for sym in cands
                .filter(|t| {
                    t.len() >= 3
                        && !t.starts_with("VOX_")
                        && !t.starts_with("vox_")
                        && (t.starts_with(|c: char| c.is_ascii_uppercase()) || t.contains('_'))
                        && seen.insert(*t)
                })
                .take(32)
            {
                let cand = format!("{lib_rel}#{sym}");
                if vox_graph_reader::ast::find_symbol_span_in_file(&lib_path, &src, sym).is_some()
                    && hash_anchor(root, &cand).is_ok()
                {
                    return Some(cand);
                }
            }
        }
        if hash_anchor(root, &lib_rel).is_ok() {
            return Some(lib_rel);
        }
    }
    let main_rel = format!("crates/{name}/src/main.rs");
    (root.join(&main_rel).is_file() && hash_anchor(root, &main_rel).is_ok()).then_some(main_rel)
}

fn find_golden(root: &Path, body: &str, title: &str, rel: &str) -> Option<String> {
    let mut files: Vec<String> = fs::read_dir(root.join("examples/golden"))
        .ok()?
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_str()?.to_string();
            (e.path().is_file() && n.ends_with(".vox")).then_some(n)
        })
        .collect();
    files.sort();
    let text = format!("{title} {rel}").to_lowercase();
    let kws: HashSet<&str> = text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| w.len() >= 4 && !STOP.split_whitespace().any(|s| s == *w))
        .collect();
    let mut kw_hit = None;
    for n in &files {
        let c = format!("examples/golden/{n}");
        if body.contains(&c) && hash_anchor(root, &c).is_ok() {
            return Some(c);
        }
        let low = n.strip_suffix(".vox").unwrap_or(n).to_lowercase();
        let hit = low
            .split(['_', '-'])
            .any(|t| t.len() >= 4 && kws.contains(t));
        if kw_hit.is_none() && hit && hash_anchor(root, &c).is_ok() {
            kw_hit = Some(c);
        }
    }
    kw_hit
}

fn resolve_dir_anchor(root: &Path, b: &str, body: &str, rsyms: &[String]) -> Option<String> {
    if let Some(pkg) = b.strip_prefix("crates/")
        && !pkg.contains('/')
        && !pkg.is_empty()
    {
        return resolve_crate_anchor(root, pkg, body, rsyms);
    }
    let mod_rel = format!("{b}/mod.rs");
    (root.join(&mod_rel).is_file() && hash_anchor(root, &mod_rel).is_ok()).then_some(mod_rel)
}

fn normalize_dir_anchors_in_frontmatter(
    root: &Path,
    raw: &str,
    body: &str,
) -> Option<(String, Vec<String>)> {
    let bom_len = usize::from(raw.starts_with('\u{feff}')) * '\u{feff}'.len_utf8();
    let (bom, rest) = raw.split_at(bom_len);
    let nl = rest.find('\n')?;
    let eol = if rest[..nl].ends_with('\r') {
        "\r\n"
    } else {
        "\n"
    };
    if rest[..nl].trim_end_matches('\r').trim_end() != "---" {
        return None;
    }
    let (mut pos, mut close_at) = (nl + 1, None);
    while pos < rest.len() {
        let end = rest[pos..].find('\n').map_or(rest.len(), |i| pos + i);
        if rest[pos..end].trim_end_matches('\r').trim_end() == "---" {
            close_at = Some(pos);
            break;
        }
        pos = (end + 1).min(rest.len());
    }
    let close_at = close_at?;
    let fm_slice = &rest[..close_at];
    let (mut out, mut upgraded, mut in_ca, mut changed) = (String::new(), Vec::new(), false, false);
    let (mut ca_buf, mut ca_has_items) = (String::new(), false);
    for seg in fm_slice.split_inclusive('\n') {
        let line = seg.trim_end_matches(['\r', '\n']);
        let trimmed = line.trim();
        let line_eol = if seg.ends_with("\r\n") {
            "\r\n"
        } else if seg.ends_with('\n') {
            "\n"
        } else {
            eol
        };
        if trimmed.starts_with("code_anchors:") {
            in_ca = true;
            ca_buf.clear();
            ca_has_items = false;
            ca_buf.push_str(seg);
            continue;
        }
        if in_ca {
            if let Some(after_dash) = trimmed.strip_prefix('-') {
                let val_part = after_dash.trim();
                let (item, rest_comment) = match val_part.as_bytes().first() {
                    Some(q @ (b'"' | b'\'')) => {
                        let qch = *q as char;
                        if let Some(end_q) = val_part[1..].find(qch) {
                            (&val_part[1..1 + end_q], &val_part[1 + end_q + 1..])
                        } else {
                            ca_has_items = true;
                            ca_buf.push_str(seg);
                            continue;
                        }
                    }
                    _ => match val_part.find(" #") {
                        Some(idx) => (val_part[..idx].trim(), &val_part[idx..]),
                        None => (val_part, ""),
                    },
                };
                let (base, frag) = match item.split_once('#') {
                    Some((b, f)) => (b.trim_end_matches('/'), Some(f)),
                    None => (item.trim_end_matches('/'), None),
                };
                if super::resolver::is_permitted_evidence_rel_path(root, base)
                    && root.join(base).is_dir()
                {
                    changed = true;
                    if let Some(file_target) = resolve_dir_anchor(root, base, body, &[]) {
                        let final_target = if let Some(f) = frag
                            && !file_target.contains('#')
                        {
                            let with_f = format!("{file_target}#{f}");
                            if hash_anchor(root, &with_f).is_ok() {
                                with_f
                            } else {
                                file_target
                            }
                        } else {
                            file_target
                        };
                        let indent = &line[..line.len() - line.trim_start().len()];
                        let esc = final_target.replace('\\', "\\\\").replace('"', "\\\"");
                        ca_buf.push_str(&format!("{indent}- \"{esc}\"{rest_comment}{line_eol}"));
                        ca_has_items = true;
                        upgraded.push(final_target);
                    }
                    continue;
                }
                ca_has_items = true;
                ca_buf.push_str(seg);
                continue;
            } else if trimmed.is_empty() || trimmed.starts_with('#') {
                ca_buf.push_str(seg);
                continue;
            } else {
                if ca_has_items || !changed {
                    out.push_str(&ca_buf);
                }
                ca_buf.clear();
                in_ca = false;
            }
        }
        out.push_str(seg);
    }
    if in_ca && (ca_has_items || !changed) {
        out.push_str(&ca_buf);
    }
    if !changed {
        return None;
    }
    let result = format!("{bom}{out}{}", &rest[close_at..]);
    let fm = vox_kb_facets::frontmatter_yaml(&result)?;
    let parsed: serde_yaml::Value = serde_yaml::from_str(fm).ok()?;
    if parsed
        .get("code_anchors")
        .is_some_and(|v| v.as_sequence().is_none_or(Vec::is_empty))
    {
        return None;
    }
    Some((result, upgraded))
}

fn infer(root: &Path, rel: &str, title: &str, raw: &str, reg: &GroundTruthRegistry) -> Vec<String> {
    let body = vox_kb_facets::frontmatter_range(raw).map_or(raw, |r| &raw[r.end..]);
    let (mut out, mut crates, mut rsyms) = (Vec::new(), Vec::new(), Vec::new());
    let (mut has_code, mut cli, mut env, mut mcp) = (false, false, false, false);
    for m in extract_mentions(Path::new(rel), raw) {
        if reg.resolve_mention(&m).status != ResolutionStatus::Resolved {
            continue;
        }
        match m.kind {
            MentionKind::FilePath => {
                let t = m.normalized_target.trim_end_matches('/').to_string();
                let (b, frag) = match t.split_once('#') {
                    Some((base, f)) => (base, Some(f)),
                    None => (t.as_str(), None),
                };
                let in_scope = b.starts_with("crates/")
                    || (b.starts_with("contracts/") && !b.starts_with("contracts/reports/"))
                    || ((b.starts_with("scripts/") || b.starts_with("examples/"))
                        && b.ends_with(".vox"));
                if in_scope && is_permitted_evidence_rel_path(root, b) {
                    let target_path = root.join(b);
                    let resolved = if target_path.is_dir() {
                        resolve_dir_anchor(root, b, body, &rsyms)
                    } else if target_path.is_file() {
                        Some(match frag {
                            Some(f) => format!("{b}#{f}"),
                            None => b.to_string(),
                        })
                    } else {
                        None
                    };
                    if let Some(cand) = resolved {
                        let base_check = cand.split('#').next().unwrap_or(&cand);
                        if root.join(base_check).is_file() {
                            has_code |= push_valid(root, &mut out, cand);
                        }
                    }
                }
            }
            MentionKind::CrateName if !crates.contains(&m.normalized_target) => {
                crates.push(m.normalized_target)
            }
            MentionKind::CliCommand => cli = true,
            MentionKind::EnvVar if m.normalized_target.starts_with("VOX_") => env = true,
            MentionKind::RustSymbol
                if reg.resolve_mcp_tool_span(&m.normalized_target).is_some() =>
            {
                mcp = true
            }
            MentionKind::RustSymbol => rsyms.push(m.normalized_target),
            _ => {}
        }
    }
    for c in crates {
        if let Some(cand) = resolve_crate_anchor(root, &c, body, &rsyms) {
            has_code |= push_valid(root, &mut out, cand);
        }
    }
    let has_mcp = mcp
        || RE_MCP
            .find_iter(body)
            .any(|m| reg.resolve_mcp_tool_span(m.as_str()).is_some());
    for (flag, contract) in [
        (cli, CLI_CONTRACT),
        (has_mcp, "contracts/mcp/tool-registry.canonical.yaml"),
        (env, "contracts/config/env-vars.v1.yaml"),
    ] {
        if flag {
            push_valid(root, &mut out, contract.into());
        }
    }
    let has_vox = body.lines().any(|l| {
        l.trim_start()
            .strip_prefix("```vox")
            .is_some_and(|r| r.is_empty() || r.starts_with([' ', '\t']))
    });
    if !has_code && has_vox {
        push_valid(root, &mut out, "crates/vox-compiler/src/lib.rs".into());
        if let Some(g) = find_golden(root, body, title, rel) {
            push_valid(root, &mut out, g);
        }
    }
    out
}

/// Walk current reader-facing docs under `docs/src/` and enroll unanchored pages with
/// `1..=5` high-confidence `code_anchors:` verified against repository ground truth.
pub fn enroll_reader_code_anchors(repo_root: &Path, write: bool) -> Result<EnrollReport> {
    let reg = GroundTruthRegistry::load(repo_root).context("load GroundTruthRegistry")?;
    let mut report = EnrollReport::default();
    let mut paths: Vec<PathBuf> = WalkDir::new(repo_root.join("docs/src"))
        .follow_links(false)
        .into_iter()
        .flatten()
        .filter(|e| {
            e.file_type().is_file()
                && e.path()
                    .extension()
                    .is_some_and(|ext| ext == "md" || ext == "mdx")
        })
        .map(|e| e.into_path())
        .collect();
    paths.sort();

    for path in paths {
        let rel = path
            .strip_prefix(repo_root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if !is_reader_facing_page(&rel)
            || rel.contains("/archive/")
            || rel.contains("/.well-known/")
        {
            continue;
        }
        if let Ok(raw) = vox_bounded_fs::read_utf8_path_capped(&path)
            && let Some(fm) = vox_kb_facets::frontmatter_yaml(&raw)
            && let Ok(val) = serde_yaml::from_str::<serde_yaml::Value>(fm)
            && val
                .get("status")
                .and_then(|v| v.as_str())
                .is_none_or(|s| s == "current")
        {
            report.scanned_reader_pages += 1;
            if val.get("code_anchors").is_some()
                || fm.lines().any(|l| l.trim().starts_with("code_anchors:"))
            {
                let body =
                    vox_kb_facets::frontmatter_range(&raw).map_or(raw.as_str(), |r| &raw[r.end..]);
                if let Some((normalized, upgraded)) =
                    normalize_dir_anchors_in_frontmatter(repo_root, &raw, body)
                {
                    if write {
                        let jailed = super::llm_verifier::validate_jailed_doc_path(repo_root, &rel)
                            .map_err(|e| anyhow::anyhow!("refusing to write {rel}: {e}"))?;
                        fs::write(&jailed, &normalized).with_context(|| format!("write {rel}"))?;
                    }
                    if !upgraded.is_empty() {
                        report.total_anchors_added += upgraded.len();
                        report.newly_enrolled.insert(rel, upgraded);
                    }
                }
                report.already_anchored_pages += 1;
                continue;
            }
            let title = val.get("title").and_then(|v| v.as_str()).unwrap_or("");
            let anchors = infer(repo_root, &rel, title, &raw, &reg);
            if let Some(spliced) = splice_code_anchors_into_frontmatter(&raw, &anchors) {
                if write {
                    let jailed = super::llm_verifier::validate_jailed_doc_path(repo_root, &rel)
                        .map_err(|e| anyhow::anyhow!("refusing to write {rel}: {e}"))?;
                    fs::write(&jailed, &spliced).with_context(|| format!("write {rel}"))?;
                }
                report.enrolled_pages += 1;
                report.total_anchors_added += anchors.len();
                report.newly_enrolled.insert(rel, anchors);
            } else {
                report.skipped_no_high_confidence_anchor += 1;
            }
        }
    }
    if write && !report.newly_enrolled.is_empty() {
        let lp = repo_root.join("contracts/reports/docs-freshness/ledger.v1.json");
        let _ = seed_unverified_enrolled_anchors_in_ledger(&lp, repo_root, &report.newly_enrolled)?;
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::claims::ledger::{
        DocState, FreshnessLedger, UNVERIFIED_ENROLLED_HASH, generate_freshness_ledger,
    };

    #[test]
    fn splice_preserves_bom_crlf_comments_and_skips_existing() {
        let raw = "\u{feff}---\r\ntitle: \"G\" # keep\r\nstatus: \"current\"\r\n---\r\n# B\r\n";
        let a = ["crates/vox-cli/src/main.rs".to_string()];
        let out = splice_code_anchors_into_frontmatter(raw, &a).unwrap();
        assert!(out.starts_with('\u{feff}') && out.contains("# keep\r\n"));
        assert!(out.contains("code_anchors:\r\n  - \"crates/vox-cli/src/main.rs\"\r\n---\r\n"));
        assert!(!out.replace("\r\n", "").contains('\n'));
        assert!(splice_code_anchors_into_frontmatter(&out, &a).is_none());
        assert!(splice_code_anchors_into_frontmatter("---\ntitle: A\n---\n", &[]).is_none());
    }

    #[test]
    fn enroll_dry_run_vs_write_and_rejects_invalid_anchors() {
        let ns = std::time::SystemTime::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("vox-enroll-{}-{ns}", std::process::id()));
        let toml = "[package]\nname = \"vox-demo\"\nversion = \"0.1.0\"\n";
        let cli = "operations:\n  - surface: vox-cli\n    path: [check]\n";
        let raw = "---\ntitle: \"Demo\"\nstatus: \"current\"\n---\nUse `vox-demo` with `DemoEngine`, run `vox check`, ignore `crates/vox-demo/src/missing.rs`.\n";
        let clean = "---\ntitle: \"Clean\"\nstatus: \"current\"\n---\nUse `vox-demo` with `DemoEngine`, run `vox check`.\n";
        let anchored = "---\ntitle: \"A\"\nstatus: \"current\"\ncode_anchors:\n  - \"crates/vox-demo/src/lib.rs\"\n---\n# A\n";
        let legacy = "---\ntitle: \"L\"\nstatus: \"legacy\"\n---\n`vox-demo`\n";
        for (rel, body) in [
            ("crates/vox-demo/Cargo.toml", toml),
            ("crates/vox-demo/src/lib.rs", "pub struct DemoEngine;\n"),
            ("contracts/cli/command-registry.yaml", cli),
            ("docs/src/tutorials/guide.md", raw),
            ("docs/src/tutorials/clean.md", clean),
            ("docs/src/reference/already.md", anchored),
            ("docs/src/reference/old.md", legacy),
        ] {
            let p = root.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, body).unwrap();
        }
        let lp = root.join("contracts/reports/docs-freshness/ledger.v1.json");
        generate_freshness_ledger(&root, "h1", None)
            .save_to_file(&lp)
            .unwrap();

        let dry = enroll_reader_code_anchors(&root, false).unwrap();
        assert_eq!(dry.scanned_reader_pages, 3);
        assert_eq!(dry.already_anchored_pages, 1);
        assert_eq!(dry.enrolled_pages, 2);
        let got = &dry.newly_enrolled["docs/src/tutorials/guide.md"];
        assert!(got.contains(&"crates/vox-demo/src/lib.rs#DemoEngine".to_string()));
        assert!(got.contains(&CLI_CONTRACT.to_string()));
        assert!(!got.iter().any(|x| x.contains("missing.rs")));
        let guide = root.join("docs/src/tutorials/guide.md");
        assert_eq!(fs::read_to_string(&guide).unwrap(), raw);
        let wr = enroll_reader_code_anchors(&root, true).unwrap();
        assert_eq!(wr.enrolled_pages, 2);
        let after = fs::read_to_string(&guide).unwrap();
        assert!(after.contains("code_anchors:"));
        let l = FreshnessLedger::load_from_file(&lp).unwrap();
        let rec_clean = &l.pages["docs/src/tutorials/clean.md"];
        assert_eq!(rec_clean.state, DocState::Drifting);
        let u = UNVERIFIED_ENROLLED_HASH;
        assert!(rec_clean.anchors.iter().any(|x| x.verified_hash == u));
        let rec_broken = &l.pages["docs/src/tutorials/guide.md"];
        assert_eq!(rec_broken.state, DocState::Broken);
        assert!(rec_broken.anchors.iter().any(|x| x.verified_hash == u));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn normalizes_directory_code_anchors_to_files_preserving_bom_crlf_comments_and_eof() {
        let ns = std::time::SystemTime::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("vox-enroll-dir-{}-{ns}", std::process::id()));
        for (rel, body) in [
            (
                "crates/vox-lsp/Cargo.toml",
                "[package]\nname = \"vox-lsp\"\nversion = \"0.1.0\"\n",
            ),
            ("crates/vox-lsp/src/lib.rs", "pub struct LspServer;\n"),
            (
                "crates/vox-compiler/src/parser/descent/mod.rs",
                "pub fn parse_root() {}\n",
            ),
            (
                "docs/src/reference/lsp.md",
                "\u{feff}---\r\ntitle: \"LSP\" # keep\r\nstatus: \"current\"\r\ncode_anchors:\r\n  - \"crates/vox-lsp\" # dir\r\n  - \"crates/vox-compiler/src/parser/descent\"\r\n  - \"crates/vox-empty-dir\"\r\n---\r\nBody with `LspServer`.\r\n<!-- openwiki:auto:start id=\"crate-overview:vox-lsp\" -->\r\n<!-- openwiki:auto:end -->\r\n",
            ),
        ] {
            let p = root.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, body).unwrap();
        }
        fs::create_dir_all(root.join("crates/vox-empty-dir")).unwrap();
        let lp = root.join("contracts/reports/docs-freshness/ledger.v1.json");
        generate_freshness_ledger(&root, "h1", None)
            .save_to_file(&lp)
            .unwrap();

        let wr = enroll_reader_code_anchors(&root, true).unwrap();
        assert_eq!(wr.already_anchored_pages, 1);
        let after = fs::read_to_string(root.join("docs/src/reference/lsp.md")).unwrap();
        assert!(after.starts_with('\u{feff}'));
        assert!(after.contains("title: \"LSP\" # keep\r\n"));
        assert!(after.contains("  - \"crates/vox-lsp/src/lib.rs#LspServer\" # dir\r\n"));
        assert!(after.contains("  - \"crates/vox-compiler/src/parser/descent/mod.rs\"\r\n"));
        assert!(!after.contains("vox-empty-dir"));
        assert!(after.contains("<!-- openwiki:auto:start id=\"crate-overview:vox-lsp\" -->"));
        assert!(!after.replace("\r\n", "").contains('\n'));
        let l = FreshnessLedger::load_from_file(&lp).unwrap();
        let u = UNVERIFIED_ENROLLED_HASH;
        assert!(
            l.pages["docs/src/reference/lsp.md"]
                .anchors
                .iter()
                .any(|x| x.target == "crates/vox-lsp/src/lib.rs#LspServer" && x.verified_hash == u)
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn omits_empty_code_anchors_instead_of_null_and_rejects_traversal() {
        let ns = std::time::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("vox-enroll-null-{}-{ns}", std::process::id()));
        fs::create_dir_all(root.join("crates/vox-empty-dir")).unwrap();
        let md_empty = "---\ntitle: \"Empty\"\nstatus: \"current\"\ncode_anchors:\n  - \"crates/vox-empty-dir\"\n---\nBody.\n";
        let (rewritten, _) = normalize_dir_anchors_in_frontmatter(&root, md_empty, "Body.\n")
            .expect("empty dir anchor removed cleanly");
        assert!(!rewritten.contains("code_anchors:"), "{rewritten}");
        let fm = vox_kb_facets::frontmatter_yaml(&rewritten).unwrap();
        let val: serde_yaml::Value = serde_yaml::from_str(fm).unwrap();
        assert!(val.get("code_anchors").is_none());

        let md_trav =
            "---\ntitle: \"Trav\"\nstatus: \"current\"\ncode_anchors:\n  - \"../\"\n---\nBody.\n";
        assert!(
            normalize_dir_anchors_in_frontmatter(&root, md_trav, "Body.\n").is_none(),
            "parent traversal must not be probed or rewritten"
        );
        let _ = fs::remove_dir_all(&root);
    }
}
