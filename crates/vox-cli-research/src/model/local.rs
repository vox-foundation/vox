//! CLI control surface for local MENS / Ollama model lifecycle (`vox model local`).

use std::path::{Component, Path};
use std::process::Stdio;
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand};
use serde_json::{Value, json};
use vox_cli_core::daemon_ipc::process_supervision::resolve_managed_binary_path;
use vox_config::inference::{local_auto_load, local_keep_alive_policy};
use vox_orchestrator::catalog::MensCatalog;

use crate::daemon_tool::{daemon_client, tool_call};

const PULL_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Parser)]
pub struct LocalArgs {
    #[command(subcommand)]
    pub cmd: LocalCmd,
}

#[derive(Subcommand)]
pub enum LocalCmd {
    /// Inspect supervised serve status and local MENS run readiness (`LADDER-02`).
    Status {
        /// Output JSON instead of human-readable text.
        #[arg(long)]
        json: bool,
    },
    /// Start or ensure the local MENS serve runtime (`vox-ml-cli mens serve`).
    Up {
        /// Optional model / run name or Hugging Face repo id.
        #[arg(long)]
        model: Option<String>,
        /// Optional TCP port override.
        #[arg(long)]
        port: Option<u16>,
        /// Output JSON instead of human-readable text.
        #[arg(long)]
        json: bool,
    },
    /// Stop the active supervised local runtime and evict warmed models.
    Down {
        /// Output JSON instead of human-readable text.
        #[arg(long)]
        json: bool,
    },
    /// Drain active turns, unload current model, and swap to target model.
    Swap {
        /// Target model id or local run name.
        #[arg(long)]
        model: String,
        /// Target backend (`auto`, `mens_serve`, or `ollama`).
        #[arg(long, default_value = "auto")]
        backend: String,
        /// Output JSON instead of human-readable text.
        #[arg(long)]
        json: bool,
    },
    /// Pull an adapter or base model from the Hub into local MENS storage.
    Pull {
        /// Hub repo id, adapter slug, or size selector.
        model: String,
        /// Optional Hub namespace override.
        #[arg(long)]
        namespace: Option<String>,
        /// Require passing evaluation gate receipts before accepting download.
        #[arg(long)]
        require_gates: bool,
        /// Output JSON instead of human-readable text.
        #[arg(long)]
        json: bool,
    },
}

fn validate_safe_model(raw: &str, allow_colon: bool) -> anyhow::Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('-')
        || trimmed.contains('\0')
        || trimmed.contains('\\')
        || trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        anyhow::bail!("invalid model identifier `{trimmed}`");
    }
    if Path::new(trimmed).components().any(|c| {
        matches!(
            c,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        anyhow::bail!("path traversal rejected in `{trimmed}`");
    }
    let valid_seg = |s: &str| {
        !s.is_empty()
            && s != "."
            && s != ".."
            && s.chars().all(|c| {
                c.is_ascii_alphanumeric()
                    || matches!(c, '.' | '_' | '-')
                    || (allow_colon && c == ':')
            })
    };
    let parts: Vec<&str> = trimmed.split('/').collect();
    match parts.as_slice() {
        [single] if valid_seg(single) => Ok((*single).to_string()),
        [org, name] if valid_seg(org) && valid_seg(name) => Ok(trimmed.to_string()),
        _ => anyhow::bail!("model identifier `{trimmed}` must be `<slug>` or `<org>/<repo>`"),
    }
}

fn validate_safe_namespace(raw: &str) -> anyhow::Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('-')
        || trimmed == "."
        || trimmed == ".."
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        anyhow::bail!("invalid namespace `{trimmed}`");
    }
    Ok(trimmed.to_string())
}

fn offline_status_payload(repo_root: &Path) -> Value {
    let runs = MensCatalog::new(repo_root)
        .inspect_readiness()
        .unwrap_or_default();
    json!({
        "running": false,
        "port": Value::Null,
        "active_model": Value::Null,
        "auto_load": local_auto_load(),
        "keep_alive_policy": format!("{:?}", local_keep_alive_policy()),
        "mens_runs": runs,
        "offline": true,
    })
}

fn print_payload(value: &Value, as_json: bool) -> anyhow::Result<()> {
    if as_json {
        println!("{}", serde_json::to_string_pretty(value)?);
        return Ok(());
    }
    let running = value
        .get("running")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let port = value.get("port").and_then(|v| v.as_u64());
    let active = value
        .get("active_model")
        .and_then(|v| v.as_str())
        .unwrap_or("none");
    println!(
        "local_runtime: {}  port: {}  active_model: {}",
        if running { "running" } else { "stopped" },
        port.map_or_else(|| "-".to_string(), |p| p.to_string()),
        active
    );
    if let Some(runs) = value.get("mens_runs").and_then(|v| v.as_array()) {
        println!("mens_runs ({}):", runs.len());
        for row in runs {
            let name = row.get("run_name").and_then(|v| v.as_str()).unwrap_or("?");
            let readiness = row
                .get("readiness")
                .and_then(|v| v.as_str())
                .unwrap_or("Unknown");
            println!("  - {name} [{readiness}]");
        }
    }
    if let Some(local_path) = value.get("local_path").and_then(|v| v.as_str()) {
        println!("local_path: {local_path}");
    }
    Ok(())
}

pub async fn run(args: LocalArgs) -> anyhow::Result<()> {
    let cwd = std::env::current_dir().unwrap_or_else(|_| Path::new(".").to_path_buf());
    let repo_root = vox_repository::discover_repository(&cwd)
        .map(|r| r.root)
        .unwrap_or(cwd);

    match args.cmd {
        LocalCmd::Status { json } => {
            let val = match daemon_client().await {
                Ok(client) => tool_call(&client, "vox_local_model_status", json!({})).await?,
                Err(_) => offline_status_payload(&repo_root),
            };
            print_payload(&val, json)
        }
        LocalCmd::Up { model, port, json } => {
            let safe_model = model
                .as_deref()
                .map(|m| validate_safe_model(m, true))
                .transpose()?;
            let client = daemon_client().await?;
            let val = tool_call(
                &client,
                "vox_local_model_up",
                json!({ "model": safe_model, "port": port }),
            )
            .await?;
            print_payload(&val, json)
        }
        LocalCmd::Down { json } => {
            let client = daemon_client().await?;
            let val = tool_call(&client, "vox_local_model_down", json!({})).await?;
            print_payload(&val, json)
        }
        LocalCmd::Swap {
            model,
            backend,
            json,
        } => {
            let safe_model = validate_safe_model(&model, true)?;
            let client = daemon_client().await?;
            let val = tool_call(
                &client,
                "vox_local_model_swap",
                json!({ "model": safe_model, "backend": backend }),
            )
            .await?;
            print_payload(&val, json)
        }
        LocalCmd::Pull {
            model,
            namespace,
            require_gates,
            json,
        } => {
            let safe_model = validate_safe_model(&model, false)?;
            let safe_ns = namespace
                .as_deref()
                .map(validate_safe_namespace)
                .transpose()?;
            let val = match daemon_client().await {
                Ok(client) => {
                    tool_call(
                        &client,
                        "vox_local_model_pull",
                        json!({
                            "model": safe_model,
                            "namespace": safe_ns,
                            "require_gates": require_gates,
                        }),
                    )
                    .await?
                }
                Err(_) => {
                    let binary = resolve_managed_binary_path("vox-ml-cli");
                    let model_owned = safe_model.clone();
                    let ns_owned = safe_ns.clone();
                    let root_owned = repo_root.clone();
                    let runs_root = repo_root.join("mens").join("runs");
                    let download_dir = if safe_model.contains('/') {
                        let d = runs_root.join(safe_model.replace('/', "_"));
                        if d.parent() != Some(runs_root.as_path()) {
                            anyhow::bail!("resolved download path escapes mens/runs");
                        }
                        Some(d)
                    } else {
                        None
                    };
                    let dest_arg = download_dir.clone();
                    let out = tokio::task::spawn_blocking(move || {
                        let mut cmd = std::process::Command::new(binary);
                        cmd.current_dir(&root_owned)
                            .stdin(Stdio::null())
                            .stdout(Stdio::piped())
                            .stderr(Stdio::piped());
                        if let Some(ref dest) = dest_arg {
                            cmd.args(["mens", "hub", "download", &format!("--repo={model_owned}")]);
                            cmd.arg("--output-dir");
                            cmd.arg(dest);
                        } else {
                            cmd.args(["mens", "hub", "pull", &format!("--size={model_owned}")]);
                            if let Some(ref ns) = ns_owned {
                                cmd.arg(format!("--namespace={ns}"));
                            }
                            if !require_gates {
                                cmd.arg("--allow-ungated");
                            }
                        }
                        let mut child = cmd.spawn()?;
                        let deadline = Instant::now() + PULL_TIMEOUT;
                        loop {
                            match child.try_wait()? {
                                Some(_) => return child.wait_with_output(),
                                None if Instant::now() >= deadline => {
                                    let _ = child.kill();
                                    let _ = child.wait();
                                    return Err(std::io::Error::new(
                                        std::io::ErrorKind::TimedOut,
                                        "vox-ml-cli pull timed out after 300s",
                                    ));
                                }
                                None => std::thread::sleep(Duration::from_millis(100)),
                            }
                        }
                    })
                    .await??;
                    if !out.status.success() {
                        let stderr = String::from_utf8_lossy(&out.stderr);
                        anyhow::bail!("vox-ml-cli pull failed: {}", stderr.trim());
                    }
                    json!({
                        "model": safe_model,
                        "local_path": download_dir.map(|d| d.display().to_string()),
                    })
                }
            };
            print_payload(&val, json)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ModelArgs, ModelCmd};

    #[test]
    fn model_local_subcommands_parse_cleanly() {
        let status = ModelArgs::try_parse_from(["model", "local", "status", "--json"]).unwrap();
        assert!(matches!(
            status.cmd,
            ModelCmd::Local(LocalArgs {
                cmd: LocalCmd::Status { json: true }
            })
        ));

        let swap = ModelArgs::try_parse_from([
            "model",
            "local",
            "swap",
            "--model",
            "qwen3.5-4b",
            "--backend",
            "ollama",
        ])
        .unwrap();
        assert!(matches!(
            swap.cmd,
            ModelCmd::Local(LocalArgs {
                cmd: LocalCmd::Swap { ref backend, .. }
            }) if backend == "ollama"
        ));
    }

    #[test]
    fn offline_status_payload_returns_valid_structure() {
        let tmp = tempfile::tempdir().unwrap();
        let payload = offline_status_payload(tmp.path());
        assert_eq!(payload["running"], false);
        assert!(payload["mens_runs"].is_array());
    }

    #[test]
    fn validate_safe_model_rejects_traversal_and_flags() {
        assert!(validate_safe_model("Qwen/Qwen3-8B", false).is_ok());
        assert!(validate_safe_model("qwen3:8b", true).is_ok());
        assert!(validate_safe_model("qwen3:8b", false).is_err());
        for bad in ["", "../evil", r"..\..\evil", "--output-dir=/tmp/x", "a\0b"] {
            assert!(
                validate_safe_model(bad, true).is_err(),
                "expected err for {bad:?}"
            );
        }
        assert!(validate_safe_namespace("--private").is_err());
        assert!(validate_safe_namespace("vox-foundation").is_ok());
    }
}
