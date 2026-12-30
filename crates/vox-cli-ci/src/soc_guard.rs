//! Blocking Separation-of-Concerns (SoC) and privacy leakage guard for the public `vox` repository.
//!
//! All banned marker strings are constructed at runtime from split slices so this file never
//! contains literal banned tokens and always scans cleanly against itself.

use std::path::Path;
use std::sync::OnceLock;

use regex::Regex;

/// Frozen eval snapshots excluded from Step 1 edits so tamper-evident checks (`vox kb eval --gate`
/// and `human:`-stamped `case_sha256` rows in `golden-drift-eval-set.v2.json`) do not fail or
/// require forged agent re-stamps on a PR. Scrubbed at root in Step 2 (`git-filter-repo`) followed
/// by a human-reviewed re-epoch / re-stamp on `main`.
const FROZEN_EVAL_CARVE_OUTS: &[&str] = &[
    "contracts/kb/eval/corpus.jsonl",
    "contracts/reports/docs-freshness/golden-drift-eval-set.v2.json",
];

fn exact_moat_markers() -> Vec<String> {
    vec![
        ["18009", "48598"].concat(),
        ["42704", "65600"].concat(),
        ["BOA_DEFAULT_", "PAYOUT_POLICY"].concat(),
        ["PROJECT_MONETIZATION_", "PROFILES"].concat(),
        ["CLEAN_ROOM_", "LEXICON_MAP"].concat(),
        ["IP_DEPENDENCY_", "LEDGER"].concat(),
        ["\"adult_", "tier2\""].concat(),
    ]
}

fn lower_private_markers() -> Vec<String> {
    vec![
        ["fable", "forge"].concat(),
        ["ff", "script"].concat(),
        ["ngi.", "video"].concat(),
        ["ngi_", "video"].concat(),
        ["br", "financier"].concat(),
        ["br", "video"].concat(),
        ["mcp", "marvin"].concat(),
        ["ram", "ada"].concat(),
        ["gig", "me"].concat(),
        ["tale", "hall"].concat(),
        ["direct", "fail"].concat(),
        ["tail4f", "69a0"].concat(),
        ["helios.", "tail"].concat(),
        ["/", "users/", "brbrainerd"].concat(),
        ["\\", "users\\", "brbrainerd"].concat(),
        ["/", "home/", "brbrainerd"].concat(),
    ]
}

fn combined_soc_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        let mut alts = Vec::new();
        for m in exact_moat_markers() {
            alts.push(regex::escape(&m));
        }
        for m in lower_private_markers() {
            alts.push(format!("(?i:{})", regex::escape(&m)));
        }
        Regex::new(&alts.join("|")).expect("valid soc_guard regex")
    })
}

/// Scan UTF-8 text from `rel_path` for banned SoC, sibling-project, private-infra,
/// and machine-local operator path markers.
///
/// Returns one diagnostic string per offending `(line, marker)` hit.
pub fn scan_text_for_soc_leaks(rel_path: &str, text: &str) -> Vec<String> {
    if !combined_soc_regex().is_match(text) {
        return Vec::new();
    }

    let moat_markers = exact_moat_markers();
    let private_markers = lower_private_markers();
    let mut hits = Vec::new();

    for (idx, line) in text.lines().enumerate() {
        let line_no = idx + 1;
        for marker in &moat_markers {
            if line.contains(marker.as_str()) {
                hits.push(format!(
                    "{rel_path}:{line_no}: banned SoC/privacy marker `{marker}`"
                ));
            }
        }
        let lower = line.to_ascii_lowercase();
        for marker in &private_markers {
            if lower.contains(marker.as_str()) {
                hits.push(format!(
                    "{rel_path}:{line_no}: banned SoC/privacy marker `{marker}`"
                ));
            }
        }
    }

    hits
}

fn collect_candidate_files(root: &Path) -> Vec<String> {
    if root.join(".git").exists()
        && let Ok(raw) = vox_git::read_only(root, &["ls-files", "-z"])
    {
        return raw
            .split('\0')
            .filter(|s| !s.is_empty())
            .map(|s| s.replace('\\', "/"))
            .collect();
    }

    let mut out = Vec::new();
    for entry in walkdir::WalkDir::new(root)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !matches!(name.as_ref(), ".git" | "target" | "node_modules")
        })
        .flatten()
    {
        if entry.file_type().is_file()
            && let Ok(rel) = entry.path().strip_prefix(root)
        {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
    out.sort();
    out
}

/// Verify that no tracked file under `root` (excluding binary blobs and the documented
/// Step 1 frozen BEIR snapshot) contains banned SoC or privacy leakage markers.
pub fn run(root: &Path) -> anyhow::Result<()> {
    let mut violations = Vec::new();
    for rel in collect_candidate_files(root) {
        if FROZEN_EVAL_CARVE_OUTS.contains(&rel.as_str()) {
            continue;
        }
        let full = root.join(&rel);
        let Ok(bytes) = std::fs::read(&full) else {
            continue;
        };
        if bytes.contains(&0) {
            continue;
        }
        let text = String::from_utf8_lossy(&bytes);
        violations.extend(scan_text_for_soc_leaks(&rel, &text));
    }

    if !violations.is_empty() {
        let total = violations.len();
        let preview = violations
            .iter()
            .take(50)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n  ");
        anyhow::bail!(
            "soc-guard failed: {total} banned SoC/privacy marker hit(s) found:\n  {preview}"
        );
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_text_reports_no_hits() {
        let hits = scan_text_for_soc_leaks("README.md", "Vox is an Apache-2.0 language.\n");
        assert!(hits.is_empty(), "unexpected hits: {hits:?}");
    }

    #[test]
    fn detects_sibling_project_marker_case_insensitively() {
        let sample = format!("migrated from {} engine\n", ["Fable", "Forge"].concat());
        let hits = scan_text_for_soc_leaks("docs/sample.md", &sample);
        assert_eq!(hits.len(), 1, "expected 1 hit, got: {hits:?}");
        assert!(hits[0].contains("docs/sample.md:1:"), "got: {}", hits[0]);
    }

    #[test]
    fn detects_tailnet_and_local_path_markers() {
        let host = format!(
            "ssh ops@{}.ts.net\n",
            ["helios.", "tail4f", "69a0"].concat()
        );
        let host_hits = scan_text_for_soc_leaks("docs/ops.md", &host);
        assert!(!host_hits.is_empty(), "expected tailnet hit");

        let home = format!("cwd: {}/dev/vox\n", ["/Users/", "brbrainerd"].concat());
        let home_hits = scan_text_for_soc_leaks("tests/path.ts", &home);
        assert!(!home_hits.is_empty(), "expected local path hit");

        let linux_home = format!("cwd: {}/dev/vox\n", ["/home/", "brbrainerd"].concat());
        let linux_hits = scan_text_for_soc_leaks("tests/linux.ts", &linux_home);
        assert!(!linux_hits.is_empty(), "expected linux local path hit");
    }

    #[test]
    fn detects_exact_moat_markers() {
        let sample = format!(
            "const K = {};\n",
            ["BOA_DEFAULT_", "PAYOUT_POLICY"].concat()
        );
        let hits = scan_text_for_soc_leaks("src/policy.ts", &sample);
        assert_eq!(hits.len(), 1, "expected moat hit, got: {hits:?}");
    }

    #[test]
    fn guard_source_contains_zero_self_matches() {
        let src = include_str!("soc_guard.rs");
        let hits = scan_text_for_soc_leaks("crates/vox-cli-ci/src/soc_guard.rs", src);
        assert!(hits.is_empty(), "self-match in soc_guard.rs: {hits:?}");
    }

    #[test]
    fn run_fails_on_dirty_tempdir_and_passes_when_clean() {
        let tmp = tempfile::tempdir().expect("tempdir");
        std::fs::write(tmp.path().join("clean.txt"), "hello world\n").expect("write clean");
        run(tmp.path()).expect("clean tempdir should pass");

        let leak = format!("leak: {}\n", ["tail4f", "69a0"].concat());
        std::fs::write(tmp.path().join("leak.txt"), leak).expect("write leak");
        let err = run(tmp.path()).expect_err("dirty tempdir must fail");
        assert!(err.to_string().contains("leak.txt"), "got: {err}");
    }
}
