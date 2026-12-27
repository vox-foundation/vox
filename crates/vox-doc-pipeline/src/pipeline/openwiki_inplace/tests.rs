use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::pipeline::openwiki_polyglot::extract_openwiki_auto_regions;

use super::{CodeFenceTracker, sync_canonical_docs_auto_regions};

static FIXTURE_COUNTER: AtomicUsize = AtomicUsize::new(0);

pub(super) struct TempDirGuard(PathBuf);

impl TempDirGuard {
    pub(super) fn new(prefix: &str) -> Self {
        let n = FIXTURE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "vox-openwiki-inplace-{prefix}-{}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp fixture dir");
        Self(dir)
    }

    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn malformed_duplicate_unclosed_nested_mismatched_unknown_and_raw_mdx_html_markers_fail_with_file_and_line()
 {
    let cases: &[(&str, &str, &str, usize)] = &[
        (
            "missing-id",
            "docs/src/case.md",
            "# Title\n\n<!-- openwiki:auto:start -->\nbody\n<!-- openwiki:auto:end -->\n",
            3,
        ),
        (
            "empty-id",
            "docs/src/case.md",
            "# Title\n<!-- openwiki:auto:start id=\"\" -->\n<!-- openwiki:auto:end -->\n",
            2,
        ),
        (
            "duplicate-id",
            "docs/src/case.md",
            "# Title\n<!-- openwiki:auto:start id=\"workspace-layer-summary\" -->\n<!-- openwiki:auto:end -->\n<!-- openwiki:auto:start id=\"workspace-layer-summary\" -->\n<!-- openwiki:auto:end -->\n",
            4,
        ),
        (
            "unclosed-start",
            "docs/src/case.md",
            "# Title\n\n<!-- openwiki:auto:start id=\"workspace-layer-summary\" -->\nno end here\n",
            3,
        ),
        (
            "nested-start",
            "docs/src/case.md",
            "# Title\n<!-- openwiki:auto:start id=\"workspace-layer-summary\" -->\n<!-- openwiki:auto:start id=\"compiler-pipeline-inventory\" -->\n<!-- openwiki:auto:end -->\n<!-- openwiki:auto:end -->\n",
            3,
        ),
        (
            "stray-end",
            "docs/src/case.md",
            "# Title\n\n\n<!-- openwiki:auto:end -->\n",
            4,
        ),
        (
            "mismatched-end-id",
            "docs/src/case.md",
            "# Title\n<!-- openwiki:auto:start id=\"workspace-layer-summary\" -->\n<!-- openwiki:auto:end id=\"other-id\" -->\n",
            3,
        ),
        (
            "mismatched-delimiter",
            "docs/src/case.md",
            "# Title\n<!-- openwiki:auto:start id=\"workspace-layer-summary\" -->\n{/* openwiki:auto:end */}\n",
            3,
        ),
        (
            "unknown-region-id",
            "docs/src/case.md",
            "# Title\n<!-- openwiki:auto:start id=\"nonexistent-region-xyz\" -->\n<!-- openwiki:auto:end -->\n",
            2,
        ),
        (
            "raw-html-in-mdx",
            "docs/src/case.mdx",
            "# Title\n\n<!-- openwiki:auto:start id=\"openwiki-canonical-regions-catalog\" -->\n<!-- openwiki:auto:end -->\n",
            3,
        ),
        (
            "file-symbols-traversal",
            "docs/src/case.md",
            "# Title\n<!-- openwiki:auto:start id=\"file-symbols:../outside.rs\" -->\n<!-- openwiki:auto:end -->\n",
            2,
        ),
        (
            "file-symbols-missing",
            "docs/src/case.md",
            "# Title\n<!-- openwiki:auto:start id=\"file-symbols:src/does_not_exist.rs\" -->\n<!-- openwiki:auto:end -->\n",
            2,
        ),
    ];

    for (label, rel_path, content, expected_line) in cases {
        let tmp = TempDirGuard::new(label);
        let full = tmp.path().join(rel_path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(&full, content).unwrap();

        let err = sync_canonical_docs_auto_regions(tmp.path(), false)
            .expect_err(&format!("case `{label}` must fail"));
        assert!(
            err.is_marker_syntax_error(),
            "case `{label}` expected MarkerSyntax, got: {err:?}"
        );
        let expected_prefix = format!("{rel_path}:{expected_line}");
        assert!(
            err.to_string().contains(&expected_prefix),
            "case `{label}` error `{err}` must contain `{expected_prefix}`"
        );
    }
}

#[test]
fn fenced_code_examples_in_md_and_mdx_are_ignored_while_live_regions_sync() {
    let tmp = TempDirGuard::new("fenced-mdx");
    let mdx_rel = "docs/src/tutorials/demo.mdx";
    let mdx_path = tmp.path().join(mdx_rel);
    fs::create_dir_all(mdx_path.parent().unwrap()).unwrap();

    let input = concat!(
        "# Tutorial Demo\n\n",
        "   ```markdown\n",
        "   <!-- openwiki:auto:start id=\"interface-inventory\" -->\n",
        "   | Interface | Kind | Source Anchor |\n",
        "   |---|---|---|\n",
        "   | `complete_task` | MCP Tool | `src/main.vox#L14-L18` |\n",
        "   <!-- openwiki:auto:end -->\n",
        "   ```\n\n",
        "       ```diff\n",
        "        <!-- openwiki:auto:start id=\"interface-inventory\" -->\n",
        "       -| `charge_invoice(id: Id[Invoice])` | MCP Tool | `src/billing.vox#L14-L18` |\n",
        "       +| `charge_invoice(id: Id[Invoice], key: str)` | MCP Tool | `src/billing.vox#L28-L34` |\n",
        "        <!-- openwiki:auto:end -->\n",
        "       ```\n\n",
        "~~~markdown\n",
        "<!-- openwiki:auto:start id=\"unknown-in-tilde-fence\" -->\n",
        "```\n",
        "<!-- openwiki:auto:end -->\n",
        "~~~\n\n",
        "## Live Regions Catalog\n\n",
        "{/* openwiki:auto:start id=\"openwiki-canonical-regions-catalog\" */}\n",
        "stale placeholder\n",
        "{/* openwiki:auto:end */}\n"
    );
    fs::write(&mdx_path, input).unwrap();

    let report =
        sync_canonical_docs_auto_regions(tmp.path(), true).expect("mdx sync should succeed");
    assert_eq!(report.files_with_regions, 1);
    assert_eq!(report.updated_files, vec![mdx_rel.to_string()]);

    let updated = fs::read_to_string(&mdx_path).unwrap();
    assert!(updated.contains("   <!-- openwiki:auto:start id=\"interface-inventory\" -->\n   | Interface | Kind | Source Anchor |\n   |---|---|---|\n   | `complete_task` | MCP Tool | `src/main.vox#L14-L18` |\n   <!-- openwiki:auto:end -->"));
    assert!(updated.contains("        <!-- openwiki:auto:start id=\"interface-inventory\" -->\n       -| `charge_invoice(id: Id[Invoice])` | MCP Tool | `src/billing.vox#L14-L18` |\n       +| `charge_invoice(id: Id[Invoice], key: str)` | MCP Tool | `src/billing.vox#L28-L34` |\n        <!-- openwiki:auto:end -->"));
    assert!(!updated.contains("stale placeholder"));
    assert!(updated.contains("openwiki-canonical-regions-catalog"));

    // Verify extract_openwiki_auto_regions skips fenced blocks and extracts MDX JSX regions.
    let extracted = extract_openwiki_auto_regions(&updated);
    assert_eq!(extracted.len(), 1, "{extracted:?}");
    assert!(extracted.contains_key("openwiki-canonical-regions-catalog"));
    assert!(!extracted.contains_key("interface-inventory"));

    // Second check in read-only mode must pass cleanly (idempotent)
    let verify = sync_canonical_docs_auto_regions(tmp.path(), false)
        .expect("verify after write must succeed");
    assert!(verify.updated_files.is_empty());

    // CodeFenceTracker CommonMark backtick info string & tilde closure checks
    let mut tracker = CodeFenceTracker::default();
    assert!(!tracker.is_in_fence());
    assert!(!tracker.step("```inline`code```"));
    assert!(!tracker.is_in_fence());
    assert!(tracker.step("````markdown"));
    assert!(tracker.is_in_fence());
    assert!(tracker.step("```")); // shorter fence does not close
    assert!(tracker.is_in_fence());
    assert!(tracker.step("```` trailing")); // non-empty trailing text does not close
    assert!(tracker.is_in_fence());
    assert!(tracker.step("````"));
    assert!(!tracker.is_in_fence());
}

#[test]
fn rejects_mdx_jsx_markers_in_md_and_inline_or_prefixed_markers_while_allowing_backticked_prose() {
    let bad_cases: &[(&str, &str, &str, usize, &str)] = &[
        (
            "jsx-in-md",
            "docs/src/case.md",
            "# Title\n\n{/* openwiki:auto:start id=\"workspace-layer-summary\" */}\n{/* openwiki:auto:end */}\n",
            3,
            "<!-- openwiki:auto:... -->",
        ),
        (
            "prefixed-html-marker",
            "docs/src/case.md",
            "# Title\nSome prose <!-- openwiki:auto:start id=\"workspace-layer-summary\" -->\n<!-- openwiki:auto:end -->\n",
            2,
            "inline or prefixed",
        ),
        (
            "blockquote-prefixed-marker",
            "docs/src/case.md",
            "# Title\n> <!-- openwiki:auto:start id=\"workspace-layer-summary\" -->\n<!-- openwiki:auto:end -->\n",
            2,
            "inline or prefixed",
        ),
        (
            "trailing-text-after-html-marker",
            "docs/src/case.md",
            "# Title\n<!-- openwiki:auto:start id=\"workspace-layer-summary\" --> trailing\n<!-- openwiki:auto:end -->\n",
            2,
            "unterminated or trailing-text",
        ),
        (
            "inline-double-marker",
            "docs/src/case.md",
            "# Title\n<!-- openwiki:auto:start id=\"workspace-layer-summary\" --><!-- openwiki:auto:end -->\n",
            2,
            "inline or multiple",
        ),
        (
            "prefixed-jsx-marker-in-mdx",
            "docs/src/case.mdx",
            "# Title\nProse {/* openwiki:auto:start id=\"openwiki-canonical-regions-catalog\" */}\n{/* openwiki:auto:end */}\n",
            2,
            "inline or prefixed",
        ),
    ];

    for (label, rel_path, content, expected_line, expected_msg) in bad_cases {
        let tmp = TempDirGuard::new(label);
        let full = tmp.path().join(rel_path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(&full, content).unwrap();

        let err = sync_canonical_docs_auto_regions(tmp.path(), false)
            .expect_err(&format!("case `{label}` must fail"));
        assert!(err.is_marker_syntax_error(), "{label}: {err:?}");
        let msg = err.to_string();
        assert!(
            msg.contains(&format!("{rel_path}:{expected_line}")),
            "{label}: missing file:line in `{msg}`"
        );
        assert!(
            msg.contains(expected_msg),
            "{label}: expected `{expected_msg}` in `{msg}`"
        );
    }

    // Backticked inline mentions in prose must NOT trigger MarkerSyntax.
    let tmp = TempDirGuard::new("backticked-prose-ok");
    let doc = tmp.path().join("docs/src/prose.md");
    fs::create_dir_all(doc.parent().unwrap()).unwrap();
    fs::write(
        &doc,
        "# Prose\n\nUse `<!-- openwiki:auto:start id=\"foo\" -->` and ``{/* openwiki:auto:end */}`` inside docs.\n",
    )
    .unwrap();
    let rep = sync_canonical_docs_auto_regions(tmp.path(), false)
        .expect("backticked prose mentions must pass");
    assert_eq!(rep.files_with_regions, 0);
}
