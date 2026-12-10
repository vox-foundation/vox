//! `vox import-ui` and `vox import-types` command implementations.

use anyhow::{Context, Result};
use std::path::Path;

/// Lift a TSX, Svelte 5, or HTML template into canonical VUV v2 `.vox` and validate it.
pub fn run_import_ui(
    path: &Path,
    out: Option<&Path>,
    component_name: Option<&str>,
    check: bool,
    json: bool,
) -> Result<()> {
    let source = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read UI source at {}", path.display()))?;
    let report =
        vox_codegen::ui_lifter::lift_ui_source(&source, &path.to_string_lossy(), component_name);

    if check && !report.is_clean() {
        if json {
            println!("{}", serde_json::to_string_pretty(&report)?);
        } else {
            for err in &report.parse_errors {
                eprintln!("parse error: {err}");
            }
            for err in &report.typeck_errors {
                eprintln!("typeck error: {err}");
            }
            for diag in &report.vuv_diagnostics {
                eprintln!("[{}] {}", diag.code, diag.message);
            }
        }
        anyhow::bail!(
            "vox import-ui validation failed for {} ({} parse errors, {} typeck errors, {} VUV diagnostics)",
            path.display(),
            report.parse_errors.len(),
            report.typeck_errors.len(),
            report.vuv_diagnostics.len()
        );
    }

    if let Some(out_path) = out {
        if let Some(parent) = out_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(out_path, &report.vox_source)
            .with_context(|| format!("failed to write lifted .vox to {}", out_path.display()))?;
    }

    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        if out.is_none() {
            print!("{}", report.vox_source);
        } else if let Some(out_path) = out {
            eprintln!(
                "Wrote lifted VUV v2 component `{}` to {}",
                report.component_name,
                out_path.display()
            );
        }
        for err in &report.parse_errors {
            eprintln!("parse error: {err}");
        }
        for err in &report.typeck_errors {
            eprintln!("typeck error: {err}");
        }
        for diag in &report.vuv_diagnostics {
            eprintln!("[{}] {}", diag.code, diag.message);
        }
    }

    Ok(())
}

/// Extract typed `.vox` `extern component` / `extern fn` stubs and `.vox.types.json`.
pub fn run_import_types(
    path: &Path,
    out: Option<&Path>,
    json_out: Option<&Path>,
    module_spec: Option<&str>,
    json: bool,
) -> Result<()> {
    let source = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read TS/Svelte types at {}", path.display()))?;
    let extracted = vox_codegen::type_importer::extract_types_from_source(
        &source,
        &path.to_string_lossy(),
        module_spec,
    )
    .map_err(|errs| {
        let formatted: Vec<String> = errs
            .into_iter()
            .map(|e| format!("[{}] {}: {}", e.code, e.symbol, e.message))
            .collect();
        anyhow::anyhow!("vox import-types failed:\n{}", formatted.join("\n"))
    })?;

    if let Some(out_path) = out {
        if let Some(parent) = out_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(out_path, &extracted.vox_source)?;
    }
    if let Some(json_path) = json_out {
        if let Some(parent) = json_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(json_path, &extracted.vox_types_json)?;
    }

    if json {
        println!("{}", extracted.vox_types_json);
    } else if out.is_none() {
        print!("{}", extracted.vox_source);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_import_ui_writes_clean_vox_and_enforces_check_mode() {
        let dir = tempfile::tempdir().expect("tempdir");
        let tsx_path = dir.path().join("CardPanel.tsx");
        let out_path = dir.path().join("CardPanel.vox");
        std::fs::write(
            &tsx_path,
            r#"
import React, { useState } from "react";
export function CardPanel() {
    const [count, setCount] = useState(0);
    return (
        <main>
            <h1>Metrics</h1>
            <button onClick={() => setCount(1)}>Bump</button>
        </main>
    );
}
"#,
        )
        .expect("write tsx");

        run_import_ui(&tsx_path, Some(&out_path), None, true, false).expect("clean import-ui");
        let generated = std::fs::read_to_string(&out_path).expect("read out");
        assert!(generated.contains("component CardPanel()"));
        assert!(generated.contains("state count: int = 0"));

        let hollow_path = dir.path().join("Hollow.html");
        let hollow_out = dir.path().join("Hollow.vox");
        std::fs::write(&hollow_path, "<main><button>Dead</button></main>").expect("write hollow");
        let err = run_import_ui(&hollow_path, Some(&hollow_out), None, true, false)
            .expect_err("--check must fail on hollow lifted button");
        assert!(err.to_string().contains("validation failed"));
        assert!(
            !hollow_out.exists(),
            "--check failure must not leave broken .vox output file on disk"
        );
    }

    #[test]
    fn cli_import_types_writes_vox_and_json_and_rejects_any() {
        let dir = tempfile::tempdir().expect("tempdir");
        let dts_path = dir.path().join("Widget.d.ts");
        let vox_out = dir.path().join("Widget.vox");
        let json_out = dir.path().join("Widget.vox.types.json");
        std::fs::write(
            &dts_path,
            "export interface WidgetProps { title: string; count?: number; }\n",
        )
        .expect("write dts");

        run_import_types(
            &dts_path,
            Some(&vox_out),
            Some(&json_out),
            Some("./Widget.tsx"),
            false,
        )
        .expect("import-types ok");
        let vox = std::fs::read_to_string(&vox_out).expect("read vox");
        let json = std::fs::read_to_string(&json_out).expect("read json");
        assert!(vox.contains(
            "extern component Widget(title: str, count: Option[float]) = \"./Widget.tsx\""
        ));
        assert!(json.contains("\"schema_version\": 1"));

        let bad_path = dir.path().join("Bad.d.ts");
        std::fs::write(&bad_path, "export interface BadProps { data: any; }\n").expect("write bad");
        let err = run_import_types(&bad_path, None, None, None, false)
            .expect_err("`any` must be rejected");
        assert!(err.to_string().contains("forbidden-any"));
    }
}
