use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::pipeline::openwiki_polyglot::extract_openwiki_auto_regions;

use super::region_renderers::{
    escape_region_cell, is_polyglot_region_id, render_canonical_regions_catalog, render_region,
    validate_region_id,
};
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

fn seed_parameterized_contract_fixture(root: &Path) {
    fs::create_dir_all(root.join("docs/src/architecture")).unwrap();
    fs::create_dir_all(root.join("crates/demo-crate/src")).unwrap();
    fs::create_dir_all(root.join("contracts/cli")).unwrap();
    fs::create_dir_all(root.join("contracts/mcp")).unwrap();
    fs::create_dir_all(root.join("contracts/config")).unwrap();

    fs::write(
        root.join("docs/src/architecture/layers.toml"),
        "[crates]\ndemo-crate = { layer = 2, kind = \"library\" }\n",
    )
    .unwrap();
    fs::write(
        root.join("crates/demo-crate/Cargo.toml"),
        "[package]\nname = \"demo-crate\"\ndescription = \"Handles <xml> & {braces} safely.\"\n",
    )
    .unwrap();
    let mut lib_rs = String::new();
    for i in 1..=14 {
        lib_rs.push_str(&format!(
            "pub fn demo_fn_{i:02}() -> usize {{\n    {i}\n}}\n"
        ));
    }
    fs::write(root.join("crates/demo-crate/src/lib.rs"), lib_rs).unwrap();

    fs::write(
        root.join("contracts/cli/command-registry.yaml"),
        concat!(
            "schema_version: 1\n",
            "operations:\n",
            "- surface: vox-cli\n  path: [ci]\n  status: active\n  product_lane: platform\n  feature_gate: null\n",
            "- surface: vox-cli\n  path: [ci, wiki-sync]\n  status: active\n  product_lane: platform\n  feature_gate: docs\n",
            "- surface: vox-cli\n  path: [ci, old]\n  status: deprecated\n  product_lane: platform\n  feature_gate: null\n",
            "- surface: vox-cli\n  path: [cipher]\n  status: active\n  product_lane: security\n  feature_gate: null\n",
            "- surface: mcp\n  path: [ci, ghost]\n  status: active\n  product_lane: null\n  feature_gate: null\n",
        ),
    )
    .unwrap();

    fs::write(
        root.join("contracts/mcp/tool-registry.canonical.yaml"),
        concat!(
            "version: 1\n",
            "tools:\n",
            "- name: vox_db_query\n  description: Run typed query on DB.\n  product_lane: data\n",
            "- name: vox_db_schema\n  description: Inspect <T> schema {json}.\n  product_lane: data\n",
            "- name: vox_other_tool\n  description: Unrelated tool.\n  product_lane: ai\n",
        ),
    )
    .unwrap();

    fs::write(
        root.join("contracts/config/env-vars.v1.yaml"),
        concat!(
            "x-vox-version: 2\n",
            "version: 1\n",
            "variables:\n",
            "  - name: \"VOX_DB_URL\"\n    owner_crate: \"vox-db\"\n    kind: \"string\"\n    required: true\n    description: \"Database URL.\"\n",
            "  - name: \"VOX_DB_POOL_SIZE\"\n    owner_crate: \"vox-db\"\n    kind: \"int\"\n    required: false\n    default: \"8\"\n    description: \"Pool size for <data_dir>/{env}.\"\n",
            "  - name: \"VOX_OTHER_FLAG\"\n    owner_crate: \"vox-cli\"\n    kind: \"bool\"\n    required: false\n    description: \"Other flag.\"\n",
        ),
    )
    .unwrap();
}

#[test]
fn parameterized_contract_and_crate_overview_families_are_non_polyglot_validate_render_and_escape_mdx()
 {
    let tmp = TempDirGuard::new("param-families");
    seed_parameterized_contract_fixture(tmp.path());

    for id in [
        "crate-overview:demo-crate",
        "cli-subcommand:ci",
        "cli-subcommand:ci wiki-sync",
        "mcp-tools:vox_db",
        "env-vars:VOX_DB",
    ] {
        assert!(
            !is_polyglot_region_id(id),
            "`{id}` must stay non-polyglot (needs_polyglot = false)"
        );
        validate_region_id(tmp.path(), id, "docs/src/ref.md", 1)
            .unwrap_or_else(|e| panic!("expected `{id}` to validate: {e}"));
    }
    assert!(is_polyglot_region_id("file-symbols:src/lib.rs"));
    assert!(is_polyglot_region_id("module-inventory"));

    // crate-overview:demo-crate caps at 12 symbols and escapes MDX prose.
    let crate_md = render_region(
        tmp.path(),
        "docs/src/ref.md",
        "crate-overview:demo-crate",
        &[],
        None,
    )
    .expect("render crate-overview md");
    assert!(crate_md.contains("`L2`"), "{crate_md}");
    assert!(crate_md.contains("demo_fn_01"), "{crate_md}");
    assert!(crate_md.contains("demo_fn_12"), "{crate_md}");
    assert!(!crate_md.contains("demo_fn_13"), "{crate_md}");
    assert!(crate_md.contains("#L1-L3"), "{crate_md}");
    assert!(
        crate_md.contains("Showing top 12 of 14 exported symbols"),
        "{crate_md}"
    );

    let crate_mdx = render_region(
        tmp.path(),
        "docs/src/ref.mdx",
        "crate-overview:demo-crate",
        &[],
        None,
    )
    .expect("render crate-overview mdx");
    assert!(
        crate_mdx.contains("Handles &lt;xml&gt; & &#123;braces&#125; safely."),
        "{crate_mdx}"
    );

    // cli-subcommand:ci respects active vox-cli filter and command boundary.
    let cli_md = render_region(
        tmp.path(),
        "docs/src/ref.md",
        "cli-subcommand:ci",
        &[],
        None,
    )
    .expect("render cli-subcommand");
    assert!(
        cli_md.contains("| `vox ci` | `active` | `platform` | — |"),
        "{cli_md}"
    );
    assert!(
        cli_md.contains("| `vox ci wiki-sync` | `active` | `platform` | `docs` |"),
        "{cli_md}"
    );
    assert!(
        !cli_md.contains("cipher"),
        "must respect word boundary:\n{cli_md}"
    );
    assert!(
        !cli_md.contains("ci old"),
        "must exclude deprecated:\n{cli_md}"
    );
    assert!(
        !cli_md.contains("ghost"),
        "must exclude non-vox-cli:\n{cli_md}"
    );

    // mcp-tools:vox_db renders and escapes MDX cells.
    let mcp_mdx = render_region(
        tmp.path(),
        "docs/src/ref.mdx",
        "mcp-tools:vox_db",
        &[],
        None,
    )
    .expect("render mcp-tools mdx");
    assert!(mcp_mdx.contains("`vox_db_query`"), "{mcp_mdx}");
    assert!(
        mcp_mdx.contains("Inspect &lt;T&gt; schema &#123;json&#125;."),
        "{mcp_mdx}"
    );
    assert!(!mcp_mdx.contains("vox_other_tool"), "{mcp_mdx}");

    // env-vars:VOX_DB supports uppercase prefix and escapes MDX cells.
    let env_mdx = render_region(tmp.path(), "docs/src/ref.mdx", "env-vars:VOX_DB", &[], None)
        .expect("render env-vars mdx");
    assert!(env_mdx.contains("`VOX_DB_URL`"), "{env_mdx}");
    assert!(env_mdx.contains("required"), "{env_mdx}");
    assert!(env_mdx.contains("`VOX_DB_POOL_SIZE`"), "{env_mdx}");
    assert!(env_mdx.contains("default: `8`"), "{env_mdx}");
    assert!(
        env_mdx.contains("Pool size for &lt;data_dir&gt;/&#123;env&#125;."),
        "{env_mdx}"
    );
    assert!(!env_mdx.contains("VOX_OTHER_FLAG"), "{env_mdx}");

    // End-to-end sync for lowercase parameterized regions in .md
    let doc = tmp.path().join("docs/src/enrolled.md");
    fs::write(
        &doc,
        concat!(
            "# Enrolled\n\n",
            "<!-- openwiki:auto:start id=\"crate-overview:demo-crate\" -->\nold\n<!-- openwiki:auto:end -->\n\n",
            "<!-- openwiki:auto:start id=\"cli-subcommand:ci\" -->\nold\n<!-- openwiki:auto:end -->\n\n",
            "<!-- openwiki:auto:start id=\"mcp-tools:vox_db\" -->\nold\n<!-- openwiki:auto:end -->\n",
        ),
    )
    .unwrap();
    let rep =
        sync_canonical_docs_auto_regions(tmp.path(), true).expect("sync parameterized regions");
    assert_eq!(rep.files_with_regions, 1);
    assert_eq!(rep.updated_files, vec!["docs/src/enrolled.md".to_string()]);
    let verify = sync_canonical_docs_auto_regions(tmp.path(), false).expect("verify idempotent");
    assert!(verify.updated_files.is_empty());
}

#[test]
fn parameterized_region_validation_fails_closed_on_invalid_inputs_and_zero_matches() {
    let tmp = TempDirGuard::new("param-fail-closed");
    seed_parameterized_contract_fixture(tmp.path());

    let bad_ids = [
        "crate-overview:",
        "crate-overview:does-not-exist",
        "crate-overview:../escape",
        "crate-overview:BadCase",
        "cli-subcommand:",
        "cli-subcommand:UPPER",
        "cli-subcommand: ci",
        "cli-subcommand:nonexistent",
        "mcp-tools:",
        "mcp-tools:bad/slash",
        "mcp-tools:vox_nonexistent",
        "env-vars:",
        "env-vars:bad space",
        "env-vars:VOX_NONEXISTENT",
    ];
    for id in bad_ids {
        let err = validate_region_id(tmp.path(), id, "docs/src/case.md", 7)
            .expect_err(&format!("expected `{id}` to fail validation"));
        assert!(err.is_marker_syntax_error(), "`{id}` -> {err:?}");
        assert!(
            err.to_string().contains("docs/src/case.md:7"),
            "`{id}` missing file:line: {err}"
        );
    }
}

#[test]
fn escape_region_cell_escapes_mdx_delimiters_only_for_mdx_files() {
    let sample = "a | {b} <c>\nd";
    assert_eq!(
        escape_region_cell(sample, "docs/src/page.mdx"),
        "a \\| &#123;b&#125; &lt;c&gt; d"
    );
    assert_eq!(
        escape_region_cell(sample, "docs/src/page.md"),
        "a \\| {b} <c> d"
    );
}

#[test]
fn canonical_regions_catalog_summarizes_above_25_and_lists_per_doc_at_or_below_25() {
    let entries_25: Vec<(String, String)> = (1..=25)
        .map(|i| {
            (
                format!("docs/src/reference/doc-{i:02}.md"),
                format!("crate-overview:crate-{i:02}"),
            )
        })
        .collect();
    let full = render_canonical_regions_catalog("docs/src/tutorials/hub.mdx", &entries_25);
    assert!(
        full.contains("| Document | Region ID | SSOT Input |"),
        "{full}"
    );
    assert!(!full.contains("| Region Family |"), "{full}");
    assert_eq!(
        full.lines()
            .filter(|l| l.starts_with("| [`docs/src/"))
            .count(),
        25
    );

    let mut entries_26 = Vec::new();
    for i in 1..=10 {
        entries_26.push((
            format!("docs/src/ref/crate-{i:02}.md"),
            format!("crate-overview:vox-c{i:02}"),
        ));
    }
    for i in 1..=6 {
        entries_26.push((
            "docs/src/ref/cli.md".to_string(),
            format!("cli-subcommand:cmd{i}"),
        ));
    }
    for i in 1..=5 {
        entries_26.push((
            "docs/src/ref/mcp.md".to_string(),
            format!("mcp-tools:vox_m{i}"),
        ));
    }
    for i in 1..=4 {
        entries_26.push((
            "docs/src/ref/env.md".to_string(),
            format!("env-vars:VOX_E{i}"),
        ));
    }
    entries_26.push((
        "docs/src/architecture/where-things-live.md".to_string(),
        "workspace-layer-summary".to_string(),
    ));
    assert_eq!(entries_26.len(), 26);

    let summary = render_canonical_regions_catalog("docs/src/tutorials/hub.mdx", &entries_26);
    assert!(
        summary.contains(
            "Active in-place `openwiki:auto` regions: **26** across **14** canonical documents"
        ),
        "{summary}"
    );
    assert!(
        summary.contains("| Region Family | Region Count | Hosting Pages | SSOT Input |"),
        "{summary}"
    );
    assert!(!summary.contains("| Document | Region ID |"), "{summary}");
    assert!(
        summary.contains("| `crate-overview:*` | 10 | 10 |"),
        "{summary}"
    );
    assert!(
        summary.contains("| `cli-subcommand:*` | 6 | 1 |"),
        "{summary}"
    );
    assert!(summary.contains("| `mcp-tools:*` | 5 | 1 |"), "{summary}");
    assert!(summary.contains("| `env-vars:*` | 4 | 1 |"), "{summary}");
    assert!(
        summary.contains("| `workspace-layer-summary` | 1 | 1 |"),
        "{summary}"
    );
    // MDX escaping applies to `<crate>` in describe_region_ssot for `.mdx` hosting doc.
    assert!(summary.contains("crates/&lt;crate&gt;/"), "{summary}");
}
