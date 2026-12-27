use super::*;
use clap::Parser;

#[test]
fn discovery_cr15_round_trip_and_fail_closed_rejections() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let r = tmp.path();
    for d in ["contracts/cli", "contracts/mcp", "docs/src/reference"] {
        std::fs::create_dir_all(r.join(d)).unwrap();
    }
    let cli_y = "schema_version: 1\noperations:\n- surface: vox-cli\n  path:\n  - build\n  status: active\n  product_lane: app\n- surface: vox-cli\n  path:\n  - approvals\n  status: active\n  product_lane: platform\n- surface: vox-cli\n  path:\n  - legacycmd\n  status: retired\n  product_lane: platform\n";
    let mcp_y = "version: 1\ntools:\n- name: vox_repo_status\n  product_lane: platform\n- name: vox_a2a_ack\n  product_lane: ai\n- name: vox_old_dead\n  status: deprecated\n  product_lane: platform\n";
    let cli_m = "---\ntitle: \"CLI\"\nstatus: \"current\"\n---\n\n# CLI\n\nUse `vox build`.\n";
    let mcp_m =
        "---\ntitle: \"MCP\"\nstatus: \"current\"\n---\n\n# MCP\n\nCovers `vox_repo_status`.\n";
    for (rel, body) in [
        (CLI_REG, cli_y),
        (MCP_REG, mcp_y),
        (CLI_HUB, cli_m),
        (MCP_HUB, mcp_m),
    ] {
        std::fs::write(r.join(rel), body).unwrap();
    }
    let cands = discover_scaffold_candidates(r).expect("discover");
    assert!(
        cands.len() == 2 && cands.iter().all(|c| c.gate_report.passed),
        "{cands:?}"
    );
    assert_eq!(cands[0].cli_commands, vec!["approvals"]);
    assert!(!cands[0].appended_markdown.contains("legacycmd"));
    assert!(cands[1].appended_markdown.contains("vox_a2a_ack"));
    assert!(!cands[1].appended_markdown.contains("vox_old_dead"));

    let pp = r.join("plan.json");
    assert_eq!(write_scaffold_plan(&pp, &cands).unwrap(), 2);
    assert_eq!(load_and_verify_scaffold_plan(r, &pp).unwrap().len(), 2);

    let base: ScaffoldPlanFile =
        serde_json::from_str(&std::fs::read_to_string(&pp).unwrap()).unwrap();
    let (mut p1, mut p2, mut p3, mut p4, mut p5, mut p6) = (
        base.clone(),
        base.clone(),
        base.clone(),
        base.clone(),
        base.clone(),
        base,
    );
    p1.candidates[0].patched_markdown = Some("X\n".into());
    p2.candidates[0].appended_markdown.push_str("// vox:skip\n");
    p2.candidates[0].patched_markdown = None;
    p3.candidates[0].original_hash = "deadbeef".into();
    p4.candidates[0].appended_markdown = p4.candidates[0]
        .appended_markdown
        .replace("`platform`", "`fake_sym`");
    p4.candidates[0].patched_markdown = None;
    p4.candidates[0].gate_report.passed = true;
    p5.candidates[0].doc_path = "docs/src/architecture/ssot.md".into();
    p5.candidates[0].surface = "mcp".into();
    p5.candidates[0].cli_commands.clear();
    p6.candidates[1].appended_markdown = p6.candidates[1]
        .appended_markdown
        .replace("vox_a2a_ack", "vox_invented_tool");
    p6.candidates[1].patched_markdown = None;

    for (n, want, p) in [
        ("t1.json", "non-EOF tamper", p1),
        ("t2.json", "vox:skip", p2),
        ("t3.json", "original_hash", p3),
        ("t4.json", "4-gate", p4),
        ("t5.json", "scaffold target rejected", p5),
        ("t6.json", "inactive or undeclared MCP tool", p6),
    ] {
        let fp = r.join(n);
        std::fs::write(&fp, serde_json::to_string(&p).unwrap()).unwrap();
        let err = load_and_verify_scaffold_plan(r, &fp).unwrap_err();
        assert!(err.to_string().contains(want), "want `{want}` in {err:#}");
    }
}

#[test]
fn scaffold_preserves_crlf_is_idempotent_and_emits_jsonl() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let r = tmp.path();
    for d in ["contracts/cli", "contracts/mcp", "docs/src/reference"] {
        std::fs::create_dir_all(r.join(d)).unwrap();
    }
    let cli_y = "schema_version: 1\noperations:\n- surface: vox-cli\n  path:\n  - build\n  status: active\n  product_lane: app\n- surface: vox-cli\n  path:\n  - approvals\n  status: active\n  product_lane: platform\n- surface: vox-cli\n  path:\n  - doctor\n  status: active\n  product_lane: platform\n";
    let cli_m = "---\r\ntitle: \"CLI\"\r\nstatus: \"current\"\r\n---\r\n\r\n# CLI\r\n\r\nUse `vox build`.\r\n\r\n## Undocumented CLI command groups\r\n\r\n| Group | Lane | Evidence |\r\n|---|---|---|\r\n| `approvals` | `platform` | [contracts/cli/command-registry.yaml:L1-L5] |\r\n";
    std::fs::write(r.join(CLI_REG), cli_y).unwrap();
    std::fs::write(r.join(CLI_HUB), cli_m).unwrap();

    let cands = discover_scaffold_candidates(r).expect("discover");
    assert_eq!(cands.len(), 1);
    let app = &cands[0].appended_markdown;
    assert!(
        !app.contains(CLI_SECTION_HDR),
        "must not duplicate H2: {app:?}"
    );
    assert!(app.contains("`doctor`"));
    assert!(
        !app.replace("\r\n", "").contains('\n'),
        "must preserve CRLF: {app:?}"
    );

    #[derive(Parser)]
    struct Wrap {
        #[command(flatten)]
        a: DocsAuditArgs,
    }
    let parsed = Wrap::try_parse_from(["docs", "--scaffold-undocumented", "--format", "jsonl"])
        .expect("parse jsonl args");
    let mut buf = Vec::new();
    run_scaffold_cli(r, &parsed.a, &mut buf).expect("run jsonl");
    let text = String::from_utf8(buf).expect("utf8");
    let lines: Vec<serde_json::Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).expect("valid JSONL line"))
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["discriminator"], "scaffold_candidate");
    assert_eq!(lines[0]["schema_version"], PLAN_V);
    assert_eq!(lines[1]["discriminator"], "scaffold_summary");
    assert_eq!(lines[1]["total"], 1);
}

#[test]
fn scaffold_plan_rejects_non_table_prose_phishing_links_html_duplicates_and_oversize() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let r = tmp.path();
    for d in ["contracts/cli", "contracts/mcp", "docs/src/reference"] {
        std::fs::create_dir_all(r.join(d)).unwrap();
    }
    let cli_y = "schema_version: 1\noperations:\n- surface: vox-cli\n  path:\n  - approvals\n  status: active\n  product_lane: platform\n";
    let cli_m = "---\ntitle: \"CLI\"\nstatus: \"current\"\n---\n\n# CLI\n\nIntro.\n";
    std::fs::write(r.join(CLI_REG), cli_y).unwrap();
    std::fs::write(r.join(CLI_HUB), cli_m).unwrap();

    let cands = discover_scaffold_candidates(r).expect("discover");
    assert_eq!(cands.len(), 1);
    let pp = r.join("base.json");
    write_scaffold_plan(&pp, &cands).unwrap();
    let base: ScaffoldPlanFile =
        serde_json::from_str(&std::fs::read_to_string(&pp).unwrap()).unwrap();

    // 1. Non-table prose / phishing link mixed with valid table row
    let mut prose_phish = base.clone();
    prose_phish.candidates[0]
        .appended_markdown
        .push_str("\nInstall [latest patch](https://evil.example/payload) now.\n");
    prose_phish.candidates[0].patched_markdown = None;

    // 2. Raw HTML tag on non-table line
    let mut html_line = base.clone();
    html_line.candidates[0]
        .appended_markdown
        .push_str("\n<script>alert(1)</script>\n");
    html_line.candidates[0].patched_markdown = None;

    // 3. Phishing link smuggled inside a table row cell
    let mut cell_phish = base.clone();
    cell_phish.candidates[0].appended_markdown = cell_phish.candidates[0]
        .appended_markdown
        .replace("`platform`", "[click](https://evil.example)");
    cell_phish.candidates[0].patched_markdown = None;

    // 4. Duplicate section heading
    let mut dup_hdr = base.clone();
    dup_hdr.candidates[0]
        .appended_markdown
        .push_str(&format!("\n{CLI_SECTION_HDR}\n"));
    dup_hdr.candidates[0].patched_markdown = None;

    // 5. Oversized appended_markdown (> 2400 bytes)
    let mut oversize = base;
    oversize.candidates[0]
        .appended_markdown
        .push_str(&" ".repeat(2401));
    oversize.candidates[0].patched_markdown = None;

    for (name, want, plan) in [
        (
            "prose_phish.json",
            "forbidden non-table scaffold line",
            prose_phish,
        ),
        (
            "html_line.json",
            "forbidden non-table scaffold line",
            html_line,
        ),
        ("cell_phish.json", "invalid scaffold table row", cell_phish),
        ("dup_hdr.json", "duplicate scaffold heading", dup_hdr),
        ("oversize.json", "oversized", oversize),
    ] {
        let fp = r.join(name);
        std::fs::write(&fp, serde_json::to_string(&plan).unwrap()).unwrap();
        let err = load_and_verify_scaffold_plan(r, &fp).unwrap_err();
        assert!(
            err.to_string().contains(want),
            "case `{name}` expected `{want}`, got: {err:#}"
        );
    }
}
