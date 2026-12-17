//! MCP tools for managing the local MENS / Ollama model lifecycle (`vox_local_model_*`).

use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use vox_cli_core::daemon_ipc::process_supervision::resolve_managed_binary_path;
use vox_config::inference::{
    InferenceLocalKeepAlivePolicy, local_auto_load, local_keep_alive_policy,
};
use vox_orchestrator::catalog::MensCatalog;

use crate::local_supervisor::{validate_model_arg, validate_namespace_arg};
use crate::params::ToolResult;
use crate::server_state::ServerState;

const REM_MODEL_REQUIRED: &str = "Pass a valid model id (`<slug>` or `<org>/<repo>`, no `..` or leading `-`; check `vox_local_model_status` first).";
const PULL_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct LocalModelUpParams {
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub port: Option<u16>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct LocalModelSwapParams {
    pub model: String,
    #[serde(default)]
    pub backend: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct LocalModelPullParams {
    pub model: String,
    #[serde(default)]
    pub namespace: Option<String>,
    #[serde(default)]
    pub require_gates: Option<bool>,
}

fn keep_alive_label(policy: &InferenceLocalKeepAlivePolicy) -> String {
    match policy {
        InferenceLocalKeepAlivePolicy::UnloadOnLastLease => "0".to_string(),
        InferenceLocalKeepAlivePolicy::Forever => "forever".to_string(),
        InferenceLocalKeepAlivePolicy::Duration(dur) => format!("{}s", dur.as_secs()),
    }
}

fn repo_root_for(state: &ServerState) -> &Path {
    state
        .workspace_root
        .as_deref()
        .unwrap_or(state.repository.root.as_path())
}

fn status_payload(state: &ServerState) -> serde_json::Value {
    let (running, port, active_model) = state.local_supervisor.serve_status();
    let runs = MensCatalog::new(repo_root_for(state))
        .inspect_readiness()
        .unwrap_or_default();
    json!({
        "running": running,
        "port": port,
        "active_model": active_model,
        "auto_load": local_auto_load(),
        "keep_alive_policy": keep_alive_label(&local_keep_alive_policy()),
        "mens_runs": runs,
    })
}

pub async fn local_model_status(state: &ServerState) -> String {
    ToolResult::ok(status_payload(state)).to_json()
}

pub async fn local_model_up(state: &ServerState, params: LocalModelUpParams) -> String {
    let explicit = params
        .model
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(raw_model) = explicit {
        let model = match validate_model_arg(raw_model) {
            Ok(v) => v,
            Err(err) => {
                return ToolResult::<String>::err_with_remediation(
                    err.to_string(),
                    REM_MODEL_REQUIRED,
                )
                .to_json();
            }
        };
        return match state
            .local_supervisor
            .start_explicit(&model, params.port)
            .await
        {
            Ok(bound_port) => {
                let (running, _, active_model) = state.local_supervisor.serve_status();
                ToolResult::ok(json!({
                    "running": running,
                    "port": bound_port,
                    "active_model": active_model.unwrap_or(model),
                }))
                .to_json()
            }
            Err(err) => ToolResult::<String>::err_with_remediation(
                err.to_string(),
                "Verify `vox-ml-cli` is built and stop any existing local server with `vox_local_model_down`.",
            )
            .to_json(),
        };
    }

    match state
        .local_supervisor
        .start_best_available(params.port)
        .await
    {
        Ok(_) => ToolResult::ok(status_payload(state)).to_json(),
        Err(err) => ToolResult::<String>::err_with_remediation(
            err.to_string(),
            "Pull or train a gate-passed local MENS model first, or pass `model` explicitly.",
        )
        .to_json(),
    }
}

pub async fn local_model_down(state: &ServerState) -> String {
    state.local_supervisor.stop_serve().await;
    ToolResult::ok(json!({
        "running": false,
        "port": serde_json::Value::Null,
        "active_model": serde_json::Value::Null,
    }))
    .to_json()
}

pub async fn local_model_swap(state: &ServerState, params: LocalModelSwapParams) -> String {
    let model = match validate_model_arg(&params.model) {
        Ok(v) => v,
        Err(err) => {
            return ToolResult::<String>::err_with_remediation(err.to_string(), REM_MODEL_REQUIRED)
                .to_json();
        }
    };
    let backend = params
        .backend
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("auto");
    match state.local_supervisor.hot_swap(&model, backend).await {
        Ok(()) => ToolResult::ok(status_payload(state)).to_json(),
        Err(err) => ToolResult::<String>::err_with_remediation(
            err.to_string(),
            "Verify the target model id, backend (`auto|mens_serve|ollama`), and local runtime binary before retrying `vox_local_model_swap`.",
        )
        .to_json(),
    }
}

fn validate_hub_pull_arg(raw: &str) -> anyhow::Result<String> {
    let valid = validate_model_arg(raw)?;
    if valid.contains(':') {
        anyhow::bail!("Hub pull identifier `{valid}` must not contain `:`");
    }
    Ok(valid)
}

pub async fn local_model_pull(state: &ServerState, params: LocalModelPullParams) -> String {
    let model_owned = match validate_hub_pull_arg(&params.model) {
        Ok(v) => v,
        Err(err) => {
            return ToolResult::<String>::err_with_remediation(err.to_string(), REM_MODEL_REQUIRED)
                .to_json();
        }
    };
    let namespace_owned = match params
        .namespace
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(validate_namespace_arg)
        .transpose()
    {
        Ok(v) => v,
        Err(err) => {
            return ToolResult::<String>::err_with_remediation(
                err.to_string(),
                "Pass a valid Hugging Face namespace (`[A-Za-z0-9._-]+`, no leading `-`).",
            )
            .to_json();
        }
    };

    let root = repo_root_for(state).to_path_buf();
    let runs_root = root.join("mens").join("runs");
    let download_dir = if model_owned.contains('/') {
        let slug = model_owned.replace('/', "_");
        let dest = runs_root.join(&slug);
        if dest.parent() != Some(runs_root.as_path()) {
            return ToolResult::<String>::err_with_remediation(
                "Resolved download directory escapes mens/runs",
                REM_MODEL_REQUIRED,
            )
            .to_json();
        }
        Some(dest)
    } else {
        None
    };

    let binary = resolve_managed_binary_path("vox-ml-cli");
    let require_gates = params.require_gates.unwrap_or(false);
    let model_for_cmd = model_owned.clone();
    let dest_for_cmd = download_dir.clone();

    let output = tokio::task::spawn_blocking(move || {
        let mut cmd = std::process::Command::new(binary);
        cmd.current_dir(&root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(ref dest) = dest_for_cmd {
            cmd.args([
                "mens",
                "hub",
                "download",
                &format!("--repo={model_for_cmd}"),
            ]);
            cmd.arg("--output-dir");
            cmd.arg(dest);
        } else {
            cmd.args(["mens", "hub", "pull", &format!("--size={model_for_cmd}")]);
            if let Some(ref ns) = namespace_owned {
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
                        "vox-ml-cli hub pull timed out after 300s",
                    ));
                }
                None => std::thread::sleep(Duration::from_millis(100)),
            }
        }
    })
    .await;

    match output {
        Ok(Ok(out)) if out.status.success() => {
            state.local_supervisor.poll_mens_runs_promotion().await;
            ToolResult::ok(json!({
                "model": model_owned,
                "local_path": download_dir.map(|d| d.display().to_string()),
                "stdout": String::from_utf8_lossy(&out.stdout).trim(),
            }))
            .to_json()
        }
        Ok(Ok(out)) => {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let detail = if stderr.is_empty() { stdout } else { stderr };
            ToolResult::<String>::err_with_remediation(
                format!("vox-ml-cli hub pull failed: {detail}"),
                "Ensure `vox-ml-cli` is built with `mens-hf-hub`/`gpu` and verify network or HF credentials.",
            )
            .to_json()
        }
        Ok(Err(err)) => ToolResult::<String>::err_with_remediation(
            err.to_string(),
            "Verify `vox-ml-cli` is built or on PATH before calling `vox_local_model_pull`.",
        )
        .to_json(),
        Err(join_err) => ToolResult::<String>::err_with_remediation(
            join_err.to_string(),
            "Retry `vox_local_model_pull`.",
        )
        .to_json(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn local_model_status_and_down_return_ok_envelope() {
        let state = ServerState::new_test().await;
        let status_raw = local_model_status(&state).await;
        let status: serde_json::Value = serde_json::from_str(&status_raw).expect("status json");
        assert_eq!(status["success"], true);
        assert_eq!(status["data"]["running"], false);
        assert!(status["data"]["mens_runs"].is_array());

        let down_raw = local_model_down(&state).await;
        let down: serde_json::Value = serde_json::from_str(&down_raw).expect("down json");
        assert_eq!(down["success"], true);
        assert_eq!(down["data"]["running"], false);
    }

    #[tokio::test]
    async fn local_model_swap_and_pull_reject_blank_traversal_and_flag_injection() {
        let state = ServerState::new_test().await;
        for bad in [
            "   ",
            "../evil",
            r"..\..\evil",
            "--output-dir=/tmp/pwn",
            "a\0b",
        ] {
            let swap_raw = local_model_swap(
                &state,
                LocalModelSwapParams {
                    model: bad.into(),
                    backend: None,
                },
            )
            .await;
            let swap: serde_json::Value = serde_json::from_str(&swap_raw).expect("swap json");
            assert_eq!(swap["success"], false, "swap should reject {bad:?}");

            let pull_raw = local_model_pull(
                &state,
                LocalModelPullParams {
                    model: bad.into(),
                    namespace: None,
                    require_gates: None,
                },
            )
            .await;
            let pull: serde_json::Value = serde_json::from_str(&pull_raw).expect("pull json");
            assert_eq!(pull["success"], false, "pull should reject {bad:?}");
        }

        let bad_ns_raw = local_model_pull(
            &state,
            LocalModelPullParams {
                model: "4B".into(),
                namespace: Some("--private".into()),
                require_gates: None,
            },
        )
        .await;
        let bad_ns: serde_json::Value = serde_json::from_str(&bad_ns_raw).expect("ns json");
        assert_eq!(bad_ns["success"], false);
    }
}
