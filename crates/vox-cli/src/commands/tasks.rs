//! `vox tasks` (visible alias `hopper`) — CLI twin for Vox Axis TasksView / Hopper queue.
//! Routes through the live `vox-orchestrator-d` daemon via `daemon_tool::tool_call`.

use anyhow::Result;
use clap::{Parser, Subcommand};
use serde_json::json;

#[derive(Parser, Debug)]
pub struct TasksArgs {
    #[command(subcommand)]
    pub cmd: TasksCmd,
}

#[derive(Subcommand, Debug)]
pub enum TasksCmd {
    /// List tasks currently in the Hopper queue.
    List {
        #[arg(long)]
        json: bool,
    },
    /// Submit a new task intent into the Hopper queue.
    Submit {
        intent: String,
        /// Optional affinity tags (repeatable).
        #[arg(long)]
        affinity: Vec<String>,
        #[arg(long)]
        json: bool,
    },
    /// Change priority of a Hopper task (`0` background, `1` normal, `2` urgent).
    Reprioritize {
        item_id: String,
        priority: u8,
        #[arg(long)]
        json: bool,
    },
    /// Rename a Hopper task (via `hopper_rename` tool if supported by the daemon).
    Rename {
        item_id: String,
        title: String,
        #[arg(long)]
        json: bool,
    },
    /// Cancel a Hopper task by id.
    Cancel {
        item_id: String,
        #[arg(long)]
        json: bool,
    },
    /// Mark a Hopper task done by id.
    Done {
        item_id: String,
        #[arg(long)]
        json: bool,
    },
}

pub async fn run(args: TasksArgs) -> Result<()> {
    let client = vox_cli_research::daemon_tool::daemon_client().await?;
    match args.cmd {
        TasksCmd::List { json } => {
            let data = client
                .call("orch.hopper.list", json!({}))
                .await
                .map_err(|e| anyhow::anyhow!("orch.hopper.list failed: {e}"))?;
            print_value(&data, json)?;
        }
        TasksCmd::Submit {
            intent,
            affinity,
            json,
        } => {
            let data = vox_cli_research::daemon_tool::tool_call(
                &client,
                "vox_hopper_submit",
                json!({ "intent": intent, "affinity": affinity }),
            )
            .await?;
            print_value(&data, json)?;
        }
        TasksCmd::Reprioritize {
            item_id,
            priority,
            json,
        } => {
            let data = vox_cli_research::daemon_tool::tool_call(
                &client,
                "vox_hopper_reprioritize",
                json!({ "item_id": item_id, "priority": priority }),
            )
            .await?;
            print_value(&data, json)?;
        }
        TasksCmd::Rename {
            item_id,
            title,
            json,
        } => {
            let data = vox_cli_research::daemon_tool::tool_call(
                &client,
                "vox_hopper_rename",
                json!({ "item_id": item_id, "title": title }),
            )
            .await?;
            print_value(&data, json)?;
        }
        TasksCmd::Cancel { item_id, json } => {
            let data = vox_cli_research::daemon_tool::tool_call(
                &client,
                "vox_hopper_cancel",
                json!({ "item_id": item_id }),
            )
            .await?;
            print_value(&data, json)?;
        }
        TasksCmd::Done { item_id, json } => {
            let data = vox_cli_research::daemon_tool::tool_call(
                &client,
                "vox_hopper_mark_done",
                json!({ "item_id": item_id }),
            )
            .await?;
            print_value(&data, json)?;
        }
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
    fn tasks_cli_parses_all_verbs() {
        assert!(TasksArgs::try_parse_from(["tasks", "list", "--json"]).is_ok());
        assert!(TasksArgs::try_parse_from(["tasks", "submit", "fix drift"]).is_ok());
        assert!(TasksArgs::try_parse_from(["tasks", "reprioritize", "t-1", "2"]).is_ok());
        assert!(TasksArgs::try_parse_from(["tasks", "rename", "t-1", "new title"]).is_ok());
        assert!(TasksArgs::try_parse_from(["tasks", "cancel", "t-1"]).is_ok());
        assert!(TasksArgs::try_parse_from(["tasks", "done", "t-1"]).is_ok());
    }
}
