//! SSOT guard ensuring all context compaction and observation-masking logic lives
//! exclusively in `crates/vox-orchestrator/src/compaction.rs`.

use std::path::{Path, PathBuf};

const FORBIDDEN_PATTERNS: &[&str] = &[
    "fn clear_stale_tool_results",
    "fn mask_stale_tool_",
    "fn trim_persisted_history",
    "fn trim_balanced",
    "fn trim_aggressive",
    "fn trim_conservative",
    "[Collapsed tool observation:",
    "[cleared to save context",
    "[INTRA-TURN TOOL OBSERVATION MASKED:",
];

fn should_skip_file(path: &Path, ssot_path: &Path) -> bool {
    if path == ssot_path {
        return true;
    }
    if path.components().any(|c| c.as_os_str() == "tests") {
        return true;
    }
    match path.file_name().and_then(|n| n.to_str()) {
        Some("tests.rs") => true,
        Some(name) if name.ends_with("_test.rs") || name.ends_with("_tests.rs") => true,
        _ => false,
    }
}

fn collect_production_rs_files(dir: &Path, ssot_path: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n == "target")
            {
                continue;
            }
            collect_production_rs_files(&path, ssot_path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs")
            && !should_skip_file(&path, ssot_path)
        {
            out.push(path);
        }
    }
}

#[test]
fn compaction_ssot_gate() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/")
        .parent()
        .expect("repo root");

    let summary_rs = repo_root.join("crates/vox-orchestrator/src/summary.rs");
    assert!(
        !summary_rs.exists(),
        "retired duplicate compaction module still exists: {}",
        summary_rs.display()
    );

    let crates_dir = repo_root.join("crates");
    let ssot_path = crates_dir.join("vox-orchestrator/src/compaction.rs");
    assert!(
        ssot_path.is_file(),
        "expected compaction SSOT file at {}",
        ssot_path.display()
    );

    let mut files = Vec::new();
    collect_production_rs_files(&crates_dir, &ssot_path, &mut files);
    assert!(
        files.len() > 20,
        "sanity check: expected >20 production .rs files under {}, got {}",
        crates_dir.display(),
        files.len()
    );

    let mut violations = Vec::new();
    for path in files {
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        for (idx, line) in content.lines().enumerate() {
            if line.trim_start().starts_with("#[cfg(test)]") {
                break;
            }
            for pattern in FORBIDDEN_PATTERNS {
                if line.contains(pattern) {
                    violations.push(format!(
                        "{}:{}: matched forbidden pattern `{pattern}`",
                        path.display(),
                        idx + 1
                    ));
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "Duplicate compaction helpers or formatting literals found outside compaction.rs:\n{}",
        violations.join("\n")
    );
}
