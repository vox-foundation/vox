use anyhow::Result;

/// README written by `vox_codegen::tauri_codegen::emit_tauri_packaging_hints` next to `tauri.conf.json`
/// (project root — not under `target/`).
pub const TAURI_PACKAGING_HINT_README_REL: &str = "tauri-packaging/README.md";

/// `vox init` — scaffold a new Vox project with a `Vox.toml` manifest.
pub async fn run(name: Option<&str>, kind: Option<&str>, template: Option<&str>) -> Result<()> {
    run_with_options(name, kind, template, false).await
}

/// `vox init` with optional hybrid repository harness onboarding (`--harness`).
pub async fn run_with_options(
    name: Option<&str>,
    kind: Option<&str>,
    template: Option<&str>,
    harness: bool,
) -> Result<()> {
    let project_name = name.unwrap_or_else(|| {
        std::env::current_dir()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .as_deref()
            .unwrap_or("my-project")
            .to_string()
            .leak()
    });
    let package_kind = kind.unwrap_or("application");

    let cwd = std::env::current_dir()?;
    let scaffold_path = cwd.join(project_name);
    let summary = vox_project_scaffold::scaffold_vox_project_with_options(
        &scaffold_path,
        project_name,
        package_kind,
        template,
        harness,
    )?;

    if matches!(template, Some("mobile-pwa") | Some("tauri-mobile")) {
        let slug = project_name.to_lowercase().replace('-', "");
        let params = vox_codegen::tauri_codegen::TauriEmitParams {
            identifier: &format!("com.vox.{slug}"),
            display_name: project_name,
            frontend_dist_relative: "dist",
        };
        let contracts_repo = vox_codegen::tauri_codegen::find_contracts_repo_root(&scaffold_path);
        vox_codegen::tauri_codegen::emit_tauri_packaging_hints(
            &scaffold_path,
            &params,
            contracts_repo.as_deref(),
            None,
        )?;
    }

    if summary.package_kind == "skill" {
        let skill_file_name = vox_repository::skill_markdown_filename(project_name);
        println!("✓ Initialized Vox skill `{}`", project_name);
        println!("  Created {}", skill_file_name);
        println!();
        println!("  Next steps:");
        println!("    1. Edit {}", skill_file_name);
        println!("    2. Install with: vox skill install {}", skill_file_name);
        return Ok(());
    }

    let template_note = if let Some(ref t) = template {
        format!(" (template: {t})")
    } else {
        String::new()
    };

    println!(
        "✓ Initialized Vox {} `{}`{}",
        summary.package_kind, summary.project_name, template_note
    );
    println!("  Created Vox.toml");
    println!("  Created src/main.vox");
    println!("  Created .vox_modules/");
    if harness {
        let docs_root = vox_doc_pipeline::pipeline::openwiki::openwiki_pages_rel(&scaffold_path);
        println!("  Initialized hybrid Vox harness (VOX.md, AGENTS.md, {docs_root}/, .vox/)");
    }
    println!();
    match (package_kind, template) {
        (_, Some("chatbot")) | ("chatbot", _) => {
            println!("  Next steps:");
            println!("    1. Add OPENROUTER_API_KEY to .env");
            println!("    2. vox build src/main.vox -o dist");
            println!("    3. POST to http://localhost:3001/api/chat");
        }
        (_, Some("dashboard")) | (_, Some("web")) => {
            println!("  Next steps:");
            println!("    1. vox build src/main.vox -o dist");
            println!("    2. Open http://localhost:3000");
        }
        (_, Some("api")) => {
            println!("  Next steps:");
            println!("    1. vox build src/main.vox -o dist");
            println!("    2. curl http://localhost:3001/health");
        }
        ("application", _) => {
            println!("  Next steps:");
            println!("    1. vox build src/main.vox -o dist");
            println!("    2. vox run src/main.vox");
            println!("    3. Open http://localhost:3000");
        }
        ("workflow", _) => {
            println!("  Next steps:");
            println!("    1. vox build src/main.vox -o dist");
            println!("    2. Edit activities and workflow steps");
        }
        (_, Some("mobile-pwa")) | (_, Some("tauri-mobile")) => {
            println!("  Next steps:");
            println!("    1. pnpm install");
            // Native mobile is the React Native + Expo target, NOT Tauri: ADR
            // "scope-tauri-desktop-only" keeps Tauri for desktop packaging only.
            println!("    2. Native mobile: vox build src/main.vox --target mobile -o dist");
            println!(
                "    3. Desktop packaging (optional): follow `{}` (Tauri 2 hints from `vox init`)",
                TAURI_PACKAGING_HINT_README_REL
            );
        }
        _ => {
            println!("  Get started with: vox build src/main.vox");
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harness_docs_root_aligns_with_canonical_openwiki_discovery() {
        assert_eq!(TAURI_PACKAGING_HINT_README_REL, "tauri-packaging/README.md");
        let tmp = tempfile::tempdir().expect("tempdir");

        let greenfield = tmp.path().join("greenfield-app");
        vox_project_scaffold::scaffold_vox_project_with_options(
            &greenfield,
            "greenfield-app",
            "application",
            None,
            true,
        )
        .expect("scaffold greenfield with harness");
        assert_eq!(
            vox_doc_pipeline::pipeline::openwiki::openwiki_pages_rel(&greenfield),
            "docs/wiki"
        );

        let existing_docs = tmp.path().join("existing-docs-app");
        std::fs::create_dir_all(existing_docs.join("docs")).expect("create docs/");
        std::fs::write(existing_docs.join("docs/README.md"), "# Existing\n").expect("write doc");
        vox_project_scaffold::scaffold_vox_project_with_options(
            &existing_docs,
            "existing-docs-app",
            "application",
            None,
            true,
        )
        .expect("scaffold existing docs repo with harness");
        assert_eq!(
            vox_doc_pipeline::pipeline::openwiki::openwiki_pages_rel(&existing_docs),
            "docs/openwiki"
        );
        assert!(!existing_docs.join("docs/wiki").exists());
    }
}
