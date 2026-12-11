//! Doubt-driven mutation & drift tests for VoxAxis self-hosting (`AXIS-01`, `AXIS-02`, `AXIS-03`).

use std::path::{Path, PathBuf};

use vox_codegen::gui_vuv_sync::{compile_vox_vuv_component_strict, run_gui_vuv_sync};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn inject_into_view_column(src: &str, snippet: &str) -> String {
    let needle = "view: column(gap=\"2\") {";
    let pos = src
        .find(needle)
        .unwrap_or_else(|| panic!("missing `{needle}` in .vox source"));
    let insert_at = pos + needle.len();
    format!(
        "{}\n        {snippet}\n{}",
        &src[..insert_at],
        &src[insert_at..]
    )
}

#[test]
fn axis_01_02_gui_vuv_sync_check_and_zero_warnings() {
    let root = repo_root();
    let count = run_gui_vuv_sync(&root, false)
        .expect("all 7 VoxAxis .vox surfaces must compile with 0 warnings, match generated TSX byte-for-byte, and be wired into hosts");
    assert_eq!(count, 7, "expected 7 self-hosted VoxAxis surfaces");
}

#[test]
fn axis_03_historical_voxaxis_defect_mutations_fail_compile() {
    let root = repo_root();

    let read_vox = |name: &str| {
        std::fs::read_to_string(root.join("crates/vox-gui/vox_src").join(name))
            .unwrap_or_else(|e| panic!("read {name}: {e}"))
    };

    let policies = read_vox("PoliciesView.vox");
    let approvals = read_vox("ApprovalsView.vox");
    let models = read_vox("ModelsView.vox");
    let skills = read_vox("SkillsPluginsView.vox");
    let harness = read_vox("HarnessHealthView.vox");
    let gsd = read_vox("GsdStudioView.vox");
    let catalog = read_vox("CommandCatalogForm.vox");

    let cases: [(&str, String, &str, &str); 7] = [
        (
            "paper_button_without_handler",
            inject_into_view_column(&policies, "button(radius=\"md\") { \"Orphan Action\" }"),
            "PoliciesView.vox",
            "PoliciesVuvDeck",
        ),
        (
            "hollow_on_click_handler",
            inject_into_view_column(
                &approvals,
                "button(attr_type=\"button\", on_click={fn() {}}) { \"Hollow Action\" }",
            ),
            "ApprovalsView.vox",
            "ApprovalsVuvDeck",
        ),
        (
            "digital_sky_hue_leak",
            inject_into_view_column(&models, "panel(bg=\"sky.500\") { text() { \"Leak\" } }"),
            "ModelsView.vox",
            "ModelsVuvDeck",
        ),
        (
            "untyped_raw_invoke_ipc",
            inject_into_view_column(
                &skills,
                "button(attr_type=\"button\", on_click={fn() { invoke(\"policy_list\") }}) { \"Untyped IPC\" }",
            ),
            "SkillsPluginsView.vox",
            "SkillsPluginsVuvDeck",
        ),
        (
            "mobile_nowrap_row_overflow",
            inject_into_view_column(
                &harness,
                "row(wrap=false, safe_area=\"true\") {\n            button(attr_type=\"button\", on_click=on_toggle_runs) { \"Run Full Workspace Audit Gate\" }\n            button(attr_type=\"button\", on_click=on_toggle_runs) { \"Architecture Layer Verification\" }\n            button(attr_type=\"button\", on_click=on_toggle_runs) { \"Contract Drift Enforcement\" }\n            button(attr_type=\"button\", on_click=on_toggle_runs) { \"Trajectory Compaction Pass\" }\n        }",
            ),
            "HarnessHealthView.vox",
            "HarnessHealthVuvDeck",
        ),
        (
            "extern_component_any_prop_smuggling",
            format!("extern component UnsafeBridge(payload: any) = \"./UnsafeBridge.tsx\"\n{gsd}"),
            "GsdStudioView.vox",
            "GsdStudioVuvDeck",
        ),
        (
            "sub_11px_unreadable_font",
            inject_into_view_column(&catalog, "text(size=\"9px\") { \"tiny\" }"),
            "CommandCatalogForm.vox",
            "CommandCatalogVuvDeck",
        ),
    ];

    for (defect_name, mutated_src, file_name, component_name) in cases {
        let rel = format!("crates/vox-gui/vox_src/{file_name}");
        let res = compile_vox_vuv_component_strict(&rel, &mutated_src, component_name);
        assert!(
            res.is_err(),
            "historical VoxAxis defect `{defect_name}` MUST be rejected by strict VUV v2 compilation"
        );
    }
}
