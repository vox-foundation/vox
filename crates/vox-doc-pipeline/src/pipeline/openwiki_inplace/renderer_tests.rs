use std::fs;
use std::path::Path;

use crate::pipeline::openwiki_polyglot::{
    extract_polyglot_wiki_snapshot, openwiki_build_with_snapshot, openwiki_diff_with_snapshot,
};

use super::region_renderers::render_region;
use super::tests::TempDirGuard;
use super::vox_renderers::render_workspace_layer_summary;
use super::{sync_canonical_docs_auto_regions, sync_canonical_docs_auto_regions_with_snapshot};

#[test]
fn inplace_sync_replaces_inner_body_in_full_prunes_removed_items_preserves_prose_and_creates_zero_standalone_wiki_dirs()
 {
    let tmp = TempDirGuard::new("full-replace-prune");
    fs::create_dir_all(tmp.path().join("src")).unwrap();
    fs::create_dir_all(tmp.path().join("docs/src")).unwrap();

    fs::write(
        tmp.path().join("Cargo.toml"),
        "[package]\nname = \"demo-pkg\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        tmp.path().join("src/lib.rs"),
        "pub fn alpha_fn(x: i32) -> i32 {\n    x + 1\n}\n\npub fn beta_removed() -> bool {\n    true\n}\n",
    )
    .unwrap();

    let above = "# Human Guide\r\n\r\nHand-written intro paragraph stays byte-identical.\r\n\r\n";
    let below = "\r\n## Trailing Human Rationale\r\n\r\nDo not touch this closing rationale.\r\n";
    let doc_path = tmp.path().join("docs/src/guide.md");
    fs::write(
        &doc_path,
        format!(
            "{above}<!-- openwiki:auto:start id=\"interface-inventory\" -->\r\nold content\r\n<!-- openwiki:auto:end -->{below}"
        ),
    )
    .unwrap();

    let first = sync_canonical_docs_auto_regions(tmp.path(), true).expect("first sync");
    assert_eq!(first.updated_files, vec!["docs/src/guide.md".to_string()]);
    let after_first = fs::read_to_string(&doc_path).unwrap();
    assert!(after_first.contains("alpha_fn"));
    assert!(after_first.contains("beta_removed"));
    assert!(after_first.starts_with(above));
    assert!(after_first.ends_with(below));
    assert!(after_first.contains("\r\n"), "CRLF line endings preserved");

    // Mutate source: remove beta_removed and update alpha_fn signature + line shift
    fs::write(
        tmp.path().join("src/lib.rs"),
        "// header line 1\n// header line 2\npub fn alpha_fn(x: i32, y: i32) -> i32 {\n    x + y\n}\n",
    )
    .unwrap();

    // Read-only check must fail with StaleRegions (NOT MarkerSyntax) naming docs/src/guide.md
    let stale_err = sync_canonical_docs_auto_regions(tmp.path(), false)
        .expect_err("stale check must fail after source change");
    assert!(!stale_err.is_marker_syntax_error(), "{stale_err:?}");
    assert!(
        stale_err.to_string().contains("docs/src/guide.md"),
        "{stale_err}"
    );

    // Write sync reusing an explicit PolyglotWikiSnapshot prunes beta_removed and updates alpha_fn
    let snap = extract_polyglot_wiki_snapshot(tmp.path());
    let second = sync_canonical_docs_auto_regions_with_snapshot(tmp.path(), Some(&snap), true)
        .expect("second sync");
    assert_eq!(second.updated_files, vec!["docs/src/guide.md".to_string()]);
    let after_second = fs::read_to_string(&doc_path).unwrap();
    assert!(
        !after_second.contains("beta_removed"),
        "removed symbol must be pruned:\n{after_second}"
    );
    assert!(
        after_second.contains("alpha_fn(x: i32, y: i32) -> i32"),
        "updated signature missing:\n{after_second}"
    );
    assert!(
        after_second.contains("#L3-L5"),
        "updated line anchor missing:\n{after_second}"
    );
    assert!(after_second.starts_with(above));
    assert!(after_second.ends_with(below));
    assert!(!tmp.path().join("docs/wiki").exists());
    assert!(!tmp.path().join("docs/src/openwiki").exists());

    // Exercise snapshot-reusing openwiki_build_with_snapshot / openwiki_diff_with_snapshot into out_dir
    let out_dir = tmp.path().join("isolated-out");
    let built = openwiki_build_with_snapshot(tmp.path(), &snap, true, Some(&out_dir))
        .expect("build with snapshot");
    assert_eq!(built.generated_pages.len(), 6);
    let diff =
        openwiki_diff_with_snapshot(tmp.path(), &snap, Some(&out_dir)).expect("diff with snapshot");
    assert!(!diff.has_changes);
}

#[test]
fn all_five_vox_canonical_region_renderers_emit_valid_diagrams_and_on_disk_targets_in_real_repo() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root");

    let specs = [
        (
            "docs/src/explanation/expl-architecture.md",
            "compiler-pipeline-inventory",
        ),
        (
            "docs/src/architecture/where-things-live.md",
            "workspace-layer-summary",
        ),
        (
            "docs/src/architecture/docs-system-ssot.md",
            "docs-ssot-generator-inventory",
        ),
        (
            "docs/src/architecture/openwiki-self-healing-docs-ssot-2026.md",
            "openwiki-engine-anchors",
        ),
        (
            "docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx",
            "openwiki-canonical-regions-catalog",
        ),
    ];

    let catalog: Vec<(String, String)> = specs
        .iter()
        .map(|(doc, id)| ((*doc).to_string(), (*id).to_string()))
        .collect();

    let link_re = regex::Regex::new(r"\]\(([^)#\s]+)(?:#[^)\s]*)?\)").unwrap();

    for (doc_rel, region_id) in specs {
        let rendered_1 = render_region(&repo_root, doc_rel, region_id, &catalog, None)
            .unwrap_or_else(|e| panic!("render {region_id} failed: {e}"));
        let rendered_2 = render_region(&repo_root, doc_rel, region_id, &catalog, None)
            .unwrap_or_else(|e| panic!("render {region_id} second pass failed: {e}"));
        assert!(
            !rendered_1.trim().is_empty(),
            "region `{region_id}` rendered empty"
        );
        assert_eq!(
            rendered_1, rendered_2,
            "region `{region_id}` must be deterministic"
        );
        assert!(
            !rendered_1.contains("```mermaid"),
            "region `{region_id}` must never emit legacy mermaid"
        );
        for fence in vox_diagram::fence::extract(&rendered_1, "vox-diagram") {
            let report = vox_diagram::check(&fence.body);
            assert!(
                report.valid,
                "region `{region_id}` emitted invalid vox-diagram: {:?}\n{}",
                report.diagnostics, fence.body
            );
        }
        let doc_dir = repo_root.join(doc_rel).parent().unwrap().to_path_buf();
        for cap in link_re.captures_iter(&rendered_1) {
            let href = &cap[1];
            if href.starts_with("http://") || href.starts_with("https://") {
                continue;
            }
            let target = doc_dir.join(href);
            assert!(
                target.exists(),
                "region `{region_id}` in `{doc_rel}` emitted broken link `{href}` -> {}",
                target.display()
            );
        }
    }
}

#[test]
fn workspace_layer_summary_counts_test_only_and_other_kinds_so_rows_sum_to_total() {
    let tmp = TempDirGuard::new("layer-summary-math");
    fs::create_dir_all(tmp.path().join("docs/src/architecture")).unwrap();
    fs::write(
        tmp.path().join("docs/src/architecture/layers.toml"),
        concat!(
            "[crates]\n",
            "core-types = { layer = 0, kind = \"library\" }\n",
            "runtime-a = { layer = 3, kind = \"library\" }\n",
            "runtime-bin = { layer = 3, kind = \"binary\" }\n",
            "runtime-harness = { layer = 3, kind = \"test-only\" }\n",
            "plugin-a = { layer = 4, kind = \"plugin\" }\n",
            "cli-bin = { layer = 5, kind = \"binary\" }\n",
            "cli-tests = { layer = 5, kind = \"test-only\" }\n",
            "cli-custom = { layer = 5, kind = \"experimental\" }\n",
        ),
    )
    .unwrap();

    let rendered =
        render_workspace_layer_summary(tmp.path(), "docs/src/architecture/where-things-live.md")
            .expect("render workspace layer summary");
    assert!(
        rendered.contains("| Test / Other | Total Crates |"),
        "{rendered}"
    );

    let mut parsed_rows = 0usize;
    let mut grand_sum = 0usize;
    for line in rendered.lines() {
        if !line.starts_with("| `L") {
            continue;
        }
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        // ["", "`L0`", hub, libs, bins, plugins, other, total, ""]
        let libs: usize = cells[3].parse().unwrap();
        let bins: usize = cells[4].parse().unwrap();
        let plugins: usize = cells[5].parse().unwrap();
        let other: usize = cells[6].parse().unwrap();
        let total: usize = cells[7].parse().unwrap();
        assert_eq!(
            libs + bins + plugins + other,
            total,
            "row math mismatch on line: {line}"
        );
        grand_sum += total;
        parsed_rows += 1;
    }
    assert_eq!(parsed_rows, 6);
    assert_eq!(grand_sum, 8);
    assert!(rendered.contains("| `L3` |"), "{rendered}");
    assert!(rendered.contains("| 1 | 1 | 0 | 1 | 3 |"), "{rendered}");
    assert!(rendered.contains("| 0 | 1 | 0 | 2 | 3 |"), "{rendered}");
}

#[test]
fn file_symbols_normalizes_dot_slash_and_double_slash_targets() {
    let tmp = TempDirGuard::new("file-symbols-norm");
    fs::create_dir_all(tmp.path().join("src")).unwrap();
    fs::create_dir_all(tmp.path().join("docs/src")).unwrap();
    fs::write(
        tmp.path().join("Cargo.toml"),
        "[package]\nname = \"norm-demo\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        tmp.path().join("src/lib.rs"),
        "pub fn normalized_target_fn() -> u32 {\n    9\n}\n",
    )
    .unwrap();
    let doc = tmp.path().join("docs/src/ref.md");
    fs::write(
        &doc,
        "# Ref\n\n<!-- openwiki:auto:start id=\"file-symbols:./src//lib.rs\" -->\nold\n<!-- openwiki:auto:end -->\n",
    )
    .unwrap();

    let rep = sync_canonical_docs_auto_regions(tmp.path(), true)
        .expect("normalized file-symbols target must sync");
    assert_eq!(rep.updated_files, vec!["docs/src/ref.md".to_string()]);
    let updated = fs::read_to_string(&doc).unwrap();
    assert!(
        updated.contains("normalized_target_fn"),
        "expected extracted symbol after path normalization:\n{updated}"
    );
}
