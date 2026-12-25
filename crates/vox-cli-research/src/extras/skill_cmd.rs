//! Clap surface for `vox skill` (ARS + local registry; requires `--features ars`).

use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;

/// Subcommands for `vox skill`.
#[derive(Parser)]
pub enum SkillCmd {
    /// List installed skills.
    List,
    /// Install from a `.skill.md` path.
    Install {
        #[arg(required = true)]
        path: PathBuf,
    },
    /// Add a skill from a git URL or local path into `.vox/skills`.
    Add {
        #[arg(required = true)]
        source: String,
        /// Install into `~/.vox/skills` instead of the workspace.
        #[arg(long, default_value_t = false)]
        global: bool,
        /// Install only the skill whose `name` matches.
        #[arg(long)]
        skill: Option<String>,
    },
    /// Uninstall by skill id.
    Uninstall {
        #[arg(required = true)]
        id: String,
    },
    /// Search installed skills.
    Search {
        #[arg(required = true)]
        query: String,
    },
    /// Show one skill by id.
    Info {
        #[arg(required = true)]
        id: String,
    },
    /// Scaffold a new `.skill.md` template.
    Create {
        #[arg(required = true)]
        name: String,
    },
    /// Evaluate an ephemeral task body (sandbox harness).
    EvalTask {
        #[arg(required = true)]
        body: String,
        #[arg(long)]
        input_json: Option<String>,
    },
    /// Promote an ephemeral task into `skill_manifests` in Codex.
    Promote {
        #[arg(required = true)]
        session_id: String,
        #[arg(required = true)]
        task_id: String,
        #[arg(required = true)]
        name: String,
    },
    /// Run a skill by id with optional JSON input.
    Run {
        #[arg(required = true)]
        id: String,
        #[arg(long)]
        input_json: Option<String>,
        #[arg(long, default_value_t = false)]
        workflow: bool,
    },
    /// Assemble a context bundle and print it (uses default Codex when needed).
    ContextAssemble {
        #[arg(required = true)]
        tier: String,
        #[arg(long)]
        policy_json: Option<String>,
        #[arg(long)]
        agent_id: Option<String>,
    },
    /// Scan workspace for `.skill.md` files.
    Discover,
    /// Suggest skills from recurring captured operation sequences (advisory).
    Suggest {
        /// Max recent operations to analyze.
        #[arg(long, default_value_t = 5000)]
        limit: i64,
        /// Output format: terminal | json
        #[arg(long, default_value = "terminal")]
        format: String,
    },
    /// Sync portable prompts from a `brPrompts` directory into `.vox/skills/<id>/SKILL.md`.
    Sync {
        /// Root directory containing `brPrompts` Markdown files (e.g. `~/dev/brPrompts/prompts`).
        #[arg(long)]
        source: PathBuf,
        /// Write converted `SKILL.md` files into `.vox/skills/`; defaults to dry-run preview.
        #[arg(long, default_value_t = false)]
        write: bool,
    },
    /// Evaluate skill outcome telemetry JSON offline and emit usefulness metrics + tweak proposals.
    Eval {
        /// Path to a JSON array of `SkillOutcomeRecord` entries.
        #[arg(required = true)]
        outcomes_json: PathBuf,
    },
}

fn is_safe_skill_slug(id: &str) -> bool {
    !id.is_empty()
        && id != "."
        && id != ".."
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Convert `brPrompts` Markdown documents under `source` into `agentskills.io` `SKILL.md`
/// bundles under `dest_skills_root`, composing any matching `overlays/<id>.md` layer cleanly.
pub fn sync_from_dir(
    source: &std::path::Path,
    dest_skills_root: &std::path::Path,
    write: bool,
) -> Result<serde_json::Value> {
    use vox_orchestrator_mcp::brprompts_sync::{
        brprompt_to_skill_md, compose_with_overlay, parse_brprompt_markdown,
    };

    let mut synced = Vec::new();
    let mut skipped = Vec::new();
    let mut rejected = Vec::new();
    let overlays_dir = dest_skills_root.join("overlays");

    for entry in walkdir::WalkDir::new(source)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !(e.depth() > 0
                && (name.starts_with('.') || name == "_templates" || name == "_archive"))
        })
        .filter_map(std::result::Result::ok)
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("md") {
            continue;
        }
        if path
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("README.md"))
        {
            continue;
        }
        let raw = std::fs::read_to_string(path)?;
        let mut doc = match parse_brprompt_markdown(&raw) {
            Ok(d) => d,
            Err(reason) => {
                skipped.push(serde_json::json!({
                    "path": path.display().to_string(),
                    "reason": reason,
                }));
                continue;
            }
        };
        if !is_safe_skill_slug(&doc.id) {
            rejected.push(serde_json::json!({
                "path": path.display().to_string(),
                "id": doc.id,
                "reason": "unsafe skill id rejected to prevent path traversal",
            }));
            continue;
        }
        let overlay_path = overlays_dir.join(format!("{}.md", doc.id));
        let has_overlay = overlay_path.is_file();
        if has_overlay {
            let overlay = std::fs::read_to_string(&overlay_path)?;
            doc.body = compose_with_overlay(&doc.body, &overlay);
        }
        let target = dest_skills_root.join(&doc.id).join("SKILL.md");
        let rendered = brprompt_to_skill_md(&doc);
        if write {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&target, rendered)?;
        }
        synced.push(serde_json::json!({
            "id": doc.id,
            "version": doc.version,
            "target": target.display().to_string(),
            "has_overlay": has_overlay,
            "written": write,
        }));
    }

    Ok(serde_json::json!({
        "source": source.display().to_string(),
        "dest": dest_skills_root.display().to_string(),
        "write": write,
        "synced_count": synced.len(),
        "skipped_count": skipped.len(),
        "rejected_count": rejected.len(),
        "synced": synced,
        "skipped": skipped,
        "rejected": rejected,
    }))
}

/// Evaluate a JSON file containing [`vox_orchestrator_mcp::spoke_telemetry_coordinator::SkillOutcomeRecord`]
/// rows and return usefulness summaries plus tweak proposals (100% offline).
pub fn eval_outcomes_file(outcomes_json: &std::path::Path) -> Result<serde_json::Value> {
    use vox_orchestrator_mcp::spoke_telemetry_coordinator::{
        SkillOutcomeRecord, propose_tweaks, summarize_outcomes,
    };

    let raw = std::fs::read_to_string(outcomes_json)?;
    let records: Vec<SkillOutcomeRecord> = serde_json::from_str(&raw)?;
    let metrics = summarize_outcomes(&records);
    let tweaks = propose_tweaks(&metrics);
    Ok(serde_json::json!({
        "record_count": records.len(),
        "metrics": metrics,
        "tweak_proposals": tweaks,
    }))
}

/// Dispatch `vox skill …`.
pub async fn run(cmd: SkillCmd) -> Result<()> {
    use super::ars;
    match cmd {
        SkillCmd::List => ars::list().await,
        SkillCmd::Install { path } => ars::install(&path).await,
        SkillCmd::Add {
            source,
            global,
            skill,
        } => ars::add(&source, global, skill.as_deref()).await,
        SkillCmd::Uninstall { id } => ars::uninstall(&id).await,
        SkillCmd::Search { query } => ars::search(&query).await,
        SkillCmd::Info { id } => ars::info(&id).await,
        SkillCmd::Create { name } => ars::create(&name).await,
        SkillCmd::EvalTask { body, input_json } => {
            ars::eval_task(&body, input_json.as_deref()).await
        }
        SkillCmd::Promote {
            session_id,
            task_id,
            name,
        } => ars::promote_skill(&session_id, &task_id, &name).await,
        SkillCmd::Run {
            id,
            input_json,
            workflow,
        } => ars::run(&id, input_json.as_deref(), workflow).await,
        SkillCmd::ContextAssemble {
            tier,
            policy_json,
            agent_id,
        } => ars::context_assemble(&tier, policy_json.as_deref(), agent_id.as_deref()).await,
        SkillCmd::Discover => ars::discover().await,
        SkillCmd::Suggest { limit, format } => ars::skill_suggest(limit, &format).await,
        SkillCmd::Sync { source, write } => {
            let dest = std::env::current_dir()?.join(".vox").join("skills");
            let report = sync_from_dir(&source, &dest, write)?;
            println!("{}", serde_json::to_string_pretty(&report)?);
            Ok(())
        }
        SkillCmd::Eval { outcomes_json } => {
            let report = eval_outcomes_file(&outcomes_json)?;
            println!("{}", serde_json::to_string_pretty(&report)?);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_from_dir_supports_dry_run_write_overlays_and_rejects_traversal() {
        let src = tempfile::tempdir().expect("src tempdir");
        let dst = tempfile::tempdir().expect("dst tempdir");
        let plan_dir = src.path().join("planning");
        let tmpl_dir = src.path().join("_templates");
        std::fs::create_dir_all(&plan_dir).expect("mkdir planning");
        std::fs::create_dir_all(&tmpl_dir).expect("mkdir _templates");
        std::fs::create_dir_all(dst.path().join("overlays")).expect("mkdir overlays");

        std::fs::write(
            plan_dir.join("good-plan.md"),
            "---\nid: good-plan\nname: Good Plan\nversion: \"1.0.0\"\ncategory: planning\nwhen_to_use:\n  - \"Before edits\"\n---\n\nPortable body.\n",
        )
        .expect("write good prompt");
        std::fs::write(
            plan_dir.join("evil.md"),
            "---\nid: ../escape\nname: Evil\nversion: \"1.0.0\"\ncategory: planning\n---\n\nBad.\n",
        )
        .expect("write evil prompt");
        std::fs::write(
            tmpl_dir.join("ignored.md"),
            "---\nid: ignored\nname: Ignored\nversion: \"1.0.0\"\ncategory: planning\n---\n\nIgnore.\n",
        )
        .expect("write template");
        std::fs::write(
            dst.path().join("overlays").join("good-plan.md"),
            "Use vox-crypto only.",
        )
        .expect("write overlay");

        // Dry run writes nothing.
        let dry = sync_from_dir(src.path(), dst.path(), false).expect("dry run");
        assert_eq!(dry["synced_count"], 1);
        assert_eq!(dry["rejected_count"], 1);
        assert!(!dst.path().join("good-plan").join("SKILL.md").exists());

        // Write mode materializes SKILL.md with composed overlay and rejects traversal.
        let wrote = sync_from_dir(src.path(), dst.path(), true).expect("write run");
        assert_eq!(wrote["synced_count"], 1);
        let body =
            std::fs::read_to_string(dst.path().join("good-plan").join("SKILL.md")).expect("read");
        assert!(body.contains("Portable body."));
        assert!(body.contains("Use vox-crypto only."));
        assert!(!dst.path().join("ignored").exists());
    }

    #[test]
    fn eval_outcomes_file_summarizes_metrics_and_emits_tweaks() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("outcomes.json");
        std::fs::write(
            &path,
            r#"[
              {
                "skill_id": "noisy",
                "triggered": true,
                "false_trigger": true,
                "missed_trigger": false,
                "token_overhead": 2400,
                "first_try_pass": false,
                "retries": 2,
                "reverted": true,
                "wall_clock_ms": 3500
              }
            ]"#,
        )
        .expect("write outcomes");
        let report = eval_outcomes_file(&path).expect("eval");
        assert_eq!(report["record_count"], 1);
        assert_eq!(report["metrics"][0]["skill_id"], "noisy");
        assert_eq!(report["tweak_proposals"].as_array().unwrap().len(), 3);
    }
}
