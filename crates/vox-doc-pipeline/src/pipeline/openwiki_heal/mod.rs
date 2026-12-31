//! Tiered Self-Updating & Self-Fixing OpenWiki Engine (`WIKI-03`, `WIKI-04`):
//! - Tier 1: Zero-LLM AST Blast-Radius Auto-Heal (`<!-- openwiki:auto:start -->` + shifted `#Lstart-Lend`)
//! - Tier 2: Grounded Narrative Heal Synthesis + Four-Gate Deterministic Verification

mod anchor_matching;
mod anchor_repair;
mod blast_radius;
mod evidence_numbers;
mod git_helpers;
mod prose_slice;
mod retired_fixes;
mod tier1_heal;
mod tier2_gates;
mod tier2_patch;

pub use anchor_repair::{
    AnchorIndex, repair_shifted_line_anchors_in_markdown, repair_shifted_line_anchors_with_index,
};
pub use blast_radius::{
    BlastRadiusReport, ImpactedDocTarget, resolve_blast_radius, resolve_blast_radius_with_snapshot,
};
pub use evidence_numbers::extract_cited_numbers_from_evidence;
pub use git_helpers::{
    GitRangeResolution, check_or_heal_git_diff_anchors,
    check_or_heal_git_diff_anchors_with_snapshot, resolve_git_changed_files_since,
};
pub use prose_slice::{
    ProseSectionSlice, SectionProseRewriter, extract_enclosing_prose_section,
    synthesize_section_scoped_prose_heal, synthesize_section_scoped_prose_heal_from_markdown,
};
pub use retired_fixes::{
    apply_retired_symbol_fixes, index_repo_files, is_autofix_eligible_path, plan_moved_file_fixes,
    plan_retired_symbol_fixes, synthesize_line_scoped_fix,
};
pub use tier1_heal::{
    Tier1HealReport, heal_tier1_deterministic, heal_tier1_deterministic_with_range,
};
pub use tier2_gates::{
    Tier2GateReport, Tier2ProseHealCandidate, Tier2SectionEdit, render_unified_diff,
    verify_tier2_candidate_four_gates,
};
pub use tier2_patch::{
    apply_heal_patch_to_file, demote_doc_to_legacy, demote_doc_to_legacy_with_target,
    derive_doc_area, derive_doc_subsystem, synthesize_grounded_prose_patch,
};

#[cfg(test)]
use std::fs;
#[cfg(test)]
use std::path::Path;

#[cfg(test)]
use crate::claims::self_heal_bot::BotMetricsLedger;
#[cfg(test)]
use crate::pipeline::openwiki_polyglot::{PolyglotWikiSnapshot, extract_polyglot_wiki_snapshot};
#[cfg(test)]
pub(crate) use git_helpers::sanitized_git_command;

#[cfg(test)]
#[path = "../openwiki_heal_tests.rs"]
mod tests;

#[cfg(test)]
mod blast_radius_scan_tests {
    use super::resolve_blast_radius;

    #[test]
    fn multi_pattern_scan_matches_plain_substring_semantics() {
        let root = std::env::temp_dir().join(format!("vox-blast-radius-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let root = root.as_path();
        std::fs::create_dir_all(root.join("docs/src")).unwrap();
        std::fs::write(
            root.join("docs/src/a.md"),
            "Mentions crates/foo/src/lib.rs directly.\n",
        )
        .unwrap();
        std::fs::write(
            root.join("docs/src/b.md"),
            "Only the basename helper.rs here.\n",
        )
        .unwrap();
        std::fs::write(root.join("docs/src/c.md"), "Nothing relevant.\n").unwrap();
        let report = resolve_blast_radius(
            root,
            &[
                "crates/foo/src/lib.rs".to_string(),
                "crates/bar/src/helper.rs".to_string(),
            ],
        );
        let docs: Vec<&str> = report
            .impacted_docs
            .iter()
            .map(|d| d.doc_path.as_str())
            .collect();
        assert!(docs.contains(&"docs/src/a.md"), "{docs:?}");
        assert!(docs.contains(&"docs/src/b.md"), "{docs:?}");
        assert!(!docs.contains(&"docs/src/c.md"), "{docs:?}");
        let a = report
            .impacted_docs
            .iter()
            .find(|d| d.doc_path == "docs/src/a.md")
            .unwrap();
        assert!(
            a.reasons
                .iter()
                .any(|r| r == "documented_in:crates/foo/src/lib.rs")
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn plan_retired_symbol_fixes_skips_negative_historical_and_planned_framing() {
        let root =
            std::env::temp_dir().join(format!("vox-heal-retired-framing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs/src/architecture")).unwrap();
        std::fs::create_dir_all(root.join("contracts/documentation")).unwrap();
        std::fs::write(
            root.join("contracts/documentation/retired-symbols.v1.yaml"),
            concat!(
                "schema_version: 1\n",
                "symbols:\n",
                "  - name: vox-ludus\n",
                "    replacement: vox-gamify\n",
                "    kind: crate\n",
            ),
        )
        .unwrap();
        std::fs::create_dir_all(root.join("crates/vox-gamify")).unwrap();
        std::fs::write(
            root.join("crates/vox-gamify/Cargo.toml"),
            "[package]\nname = \"vox-gamify\"\n",
        )
        .unwrap();
        std::fs::write(
            root.join("docs/src/architecture/guide.md"),
            concat!(
                "---\n",
                "title: \"Guide\"\n",
                "status: \"current\"\n",
                "---\n\n",
                "Wait for / contribute to `vox-ludus` later.\n",
                "No separate `vox-ludus` package exists.\n",
                "There is no `vox-ludus` crate.\n",
                "Planned crate `vox-ludus` is not ready.\n",
                "Planned — not yet landed: `vox-ludus`.\n",
                "Historical note on `vox-ludus`.\n",
                "Legacy note on `vox-ludus`.\n",
                "Deleted crate `vox-ludus`.\n",
                "Retired crate `vox-ludus`.\n",
                "Import `vox-ludus` directly in Cargo.toml.\n",
            ),
        )
        .unwrap();

        let registry = crate::claims::GroundTruthRegistry::load(&root).expect("load registry");
        let fixes =
            super::plan_retired_symbol_fixes(&root, &registry, "docs/src/architecture/guide.md")
                .expect("plan fixes");
        assert_eq!(
            fixes.len(),
            1,
            "only the positive prescriptive line should produce a fix: {fixes:?}"
        );
        assert!(
            fixes[0].summary.contains(":15:")
                || fixes[0]
                    .patched_markdown
                    .contains("Import `vox-gamify` directly"),
            "unexpected fix: {}",
            fixes[0].summary
        );
        assert!(
            fixes[0]
                .patched_markdown
                .contains("Wait for / contribute to `vox-ludus` later."),
            "negative/planned framing lines must remain untouched"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
