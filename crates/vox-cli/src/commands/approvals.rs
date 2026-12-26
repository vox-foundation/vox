//! `vox approvals` — CLI twin for Vox Axis ApprovalsView (HITL approval queue & allowlist).
//! Routes through the live `vox-orchestrator-d` daemon via `daemon_tool::tool_call`.

use anyhow::Result;
use clap::{Parser, Subcommand};
use serde_json::json;

#[derive(Parser, Debug)]
pub struct ApprovalsArgs {
    #[command(subcommand)]
    pub cmd: ApprovalsCmd,
}

#[derive(Subcommand, Debug)]
pub enum ApprovalsCmd {
    /// List pending HITL approval requests.
    List {
        /// Optional permission mode filter hint displayed by GUI (`ask`, `auto-edit`, etc.).
        #[arg(long)]
        mode: Option<String>,
        /// Emit compact JSON.
        #[arg(long)]
        json: bool,
    },
    /// Show a single pending approval by id.
    Show {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Approve a pending approval request.
    Approve {
        id: String,
        /// Optional session Ask-tier command prefix pattern.
        #[arg(long)]
        allow_pattern: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Reject a pending approval request.
    Reject {
        id: String,
        /// Optional operator steering note.
        #[arg(long)]
        note: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Manage the persisted per-repo tool allowlist.
    Allowlist {
        #[command(subcommand)]
        cmd: AllowlistCmd,
    },
}

#[derive(Subcommand, Debug)]
pub enum AllowlistCmd {
    /// List allowlisted tools for the repository.
    List {
        #[arg(long)]
        repo_id: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Add a canonical MCP tool name to the always-allow list.
    Add {
        tool: String,
        #[arg(long)]
        repo_id: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

pub async fn run(args: ApprovalsArgs) -> Result<()> {
    let client = vox_cli_research::daemon_tool::daemon_client().await?;
    match args.cmd {
        ApprovalsCmd::List { mode, json } => {
            let mut payload = json!({});
            if let Some(m) = mode {
                payload["mode"] = json!(m);
            }
            let data =
                vox_cli_research::daemon_tool::tool_call(&client, "vox_pending_approvals", payload)
                    .await?;
            print_value(&data, json)?;
        }
        ApprovalsCmd::Show { id, json } => {
            let data = vox_cli_research::daemon_tool::tool_call(
                &client,
                "vox_pending_approvals",
                json!({}),
            )
            .await?;
            let found = data
                .get("pending")
                .or_else(|| data.get("approvals"))
                .and_then(|v| v.as_array())
                .and_then(|arr| {
                    arr.iter().find(|item| {
                        item.get("id")
                            .or_else(|| item.get("approval_id"))
                            .and_then(|x| x.as_str())
                            == Some(id.as_str())
                    })
                })
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("approval `{id}` not found"))?;
            print_value(&found, json)?;
        }
        ApprovalsCmd::Approve {
            id,
            allow_pattern,
            json,
        } => {
            let mut payload = json!({ "approval_id": id, "outcome": "approve" });
            if let Some(pat) = allow_pattern {
                payload["allow_pattern"] = json!(pat);
            }
            let data =
                vox_cli_research::daemon_tool::tool_call(&client, "vox_resolve_approval", payload)
                    .await?;
            print_value(&data, json)?;
        }
        ApprovalsCmd::Reject { id, note, json } => {
            let mut payload = json!({ "approval_id": id, "outcome": "reject" });
            if let Some(n) = note {
                payload["steering_note"] = json!(n);
            }
            let data =
                vox_cli_research::daemon_tool::tool_call(&client, "vox_resolve_approval", payload)
                    .await?;
            print_value(&data, json)?;
        }
        ApprovalsCmd::Allowlist { cmd } => match cmd {
            AllowlistCmd::List { repo_id, json } => {
                let mut payload = json!({});
                if let Some(r) = repo_id {
                    payload["repo_id"] = json!(r);
                }
                let data = vox_cli_research::daemon_tool::tool_call(
                    &client,
                    "vox_list_approval_allowlist",
                    payload,
                )
                .await?;
                print_value(&data, json)?;
            }
            AllowlistCmd::Add {
                tool,
                repo_id,
                json,
            } => {
                let mut payload = json!({ "tool": tool });
                if let Some(r) = repo_id {
                    payload["repo_id"] = json!(r);
                }
                let data = vox_cli_research::daemon_tool::tool_call(
                    &client,
                    "vox_add_approval_allowlist_entry",
                    payload,
                )
                .await?;
                print_value(&data, json)?;
            }
        },
    }
    Ok(())
}

fn print_value(v: &serde_json::Value, json_flag: bool) -> Result<()> {
    if json_flag {
        println!("{}", serde_json::to_string(v)?);
    } else {
        println!("{}", serde_json::to_string_pretty(v)?);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approvals_cli_parses_list_approve_reject_and_allowlist() {
        let list = ApprovalsArgs::try_parse_from(["approvals", "list", "--mode", "ask", "--json"])
            .expect("list");
        assert!(matches!(list.cmd, ApprovalsCmd::List { json: true, .. }));
        let approve =
            ApprovalsArgs::try_parse_from(["approvals", "approve", "a-1", "--allow-pattern", "ls"])
                .expect("approve");
        assert!(matches!(approve.cmd, ApprovalsCmd::Approve { .. }));
        let reject =
            ApprovalsArgs::try_parse_from(["approvals", "reject", "a-2", "--note", "stop"])
                .expect("reject");
        assert!(matches!(reject.cmd, ApprovalsCmd::Reject { .. }));
        let allow = ApprovalsArgs::try_parse_from(["approvals", "allowlist", "add", "vox_check"])
            .expect("allowlist add");
        assert!(matches!(
            allow.cmd,
            ApprovalsCmd::Allowlist {
                cmd: AllowlistCmd::Add { .. }
            }
        ));
    }
}
