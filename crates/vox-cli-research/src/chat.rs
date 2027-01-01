//! `vox chat <message>` — send one message through the harness's chat pipeline
//! from the terminal and print the model's reply to stdout.
//!
//! Useful as a live, hermetic-ish-adjacent eval test surface (it makes a real
//! network call by nature, so it is not itself hermetic) and as a
//! quick-and-dirty way to talk to a model without the GUI. Reuses the exact
//! same [`vox_actor_runtime::llm::llm_chat`] durable-activity chat facade the
//! rest of the harness (e.g. `vox model eval`, see
//! `crates/vox-cli/src/commands/model/eval.rs::eval_one_model`) calls — no
//! separate chat implementation.

use anyhow::{Context, Result, bail};
use clap::Parser;
use vox_actor_runtime::ActivityOptions;
use vox_actor_runtime::llm::{LlmChatMessage, LlmConfig, llm_chat};

/// `vox chat` arguments (preserves bare `vox chat "<message>"` while exposing session/posture subcommands).
#[derive(Parser, Debug)]
#[command(args_conflicts_with_subcommands = true, arg_required_else_help = true)]
pub struct ChatArgs {
    #[command(subcommand)]
    pub subcmd: Option<ChatSubcmd>,
    /// The message to send.
    pub message: Option<String>,
    /// Model id or SOTA routing mode to use:
    /// - `auto` (or default `openrouter/auto`): SOTA task-aware selector across all keyed providers
    /// - `free`: zero-cost routing across verified `:free` OpenRouter models and reachable local models
    /// - `efficient` (or `fast`): low-latency, cost-efficient SOTA tier (`CostPreference::Efficiency`)
    /// - `balanced`: optimal quality/cost pareto tier (`CostPreference::Balanced`)
    /// - `genius` (or `sota` / `frontier`): maximum reasoning & coding intelligence (`CostPreference::Performance`)
    /// - `auto-local`: best local MENS/Ollama model for this hardware
    /// - `<provider/model>`: explicit model slug
    #[arg(long, default_value = vox_config::bootstrap_inference::OPENROUTER_AUTO)]
    pub model: String,
    /// Optional system prompt prepended before the user message.
    #[arg(long)]
    pub system: Option<String>,
    /// Optional hard turn/session spend cap in USD (0% Vox markup; auto-reload is permanently disabled).
    /// When set to `<= 0.0`, routing automatically shifts to `--model free` / local MENS.
    #[arg(long)]
    pub budget_usd: Option<f64>,
    /// Session id for multi-turn harness history, compaction, and flight-recorder traces.
    #[arg(long, default_value = "cli-default")]
    pub session: String,
    /// Workspace root for the in-process harness (`@mention` expansion, edits, skills, `.vox/cli-chat.db`).
    #[arg(long)]
    pub workspace: Option<std::path::PathBuf>,
    /// Harness interaction mode (`plan`, `act`, or `verify`).
    #[arg(long)]
    pub mode: Option<String>,
    /// Oversight level (`1`..`5`, `relaxed`, `trusted`, `standard`, `cautious`, `strict`, or `autonomous`).
    #[arg(long)]
    pub oversight: Option<String>,
    /// Optional skill id or name to pin for this turn.
    #[arg(long)]
    pub skill: Option<String>,
    /// Reject side-effecting tool writes during this turn.
    #[arg(long)]
    pub dry_run: bool,
    /// Bypass the full orchestrator/agent harness and send a raw single-shot LLM call.
    #[arg(long)]
    pub raw_llm: bool,
    /// Print the full `HarnessTurnReceiptV1` JSON receipt to stderr instead of the compact footer.
    #[arg(long)]
    pub json_receipt: bool,
}

/// Session and posture subcommands matching Vox Axis Loquela (`REV-04`).
#[derive(clap::Subcommand, Debug, Clone)]
pub enum ChatSubcmd {
    /// List persisted chat sessions.
    Sessions {
        #[arg(long)]
        json: bool,
    },
    /// Show message history for a session id.
    History {
        session_id: String,
        #[arg(long)]
        json: bool,
    },
    /// Fork an existing chat session into a new branch.
    Fork {
        session_id: String,
        #[arg(long)]
        json: bool,
    },
    /// Rewind a session: later messages leave the history and the model's context, and
    /// the file changes their turns made are reversed. Files edited since are left alone.
    Rewind {
        session_id: String,
        /// Id of the last message to keep (see `vox chat history`).
        #[arg(long = "to")]
        message_id: i64,
        /// Rewind the conversation only; leave files as they are.
        #[arg(long)]
        chat_only: bool,
        #[arg(long)]
        json: bool,
    },
    /// Undo the latest rewind, restoring its messages and files.
    Unrewind {
        session_id: String,
        #[arg(long)]
        json: bool,
    },
    /// Show active session chat posture.
    Posture {
        #[arg(long)]
        session_id: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Inspect persisted flight-recorder receipts (`HarnessTurnReceiptV1`) for a session.
    Trace {
        session_id: String,
        #[arg(long)]
        workspace: Option<std::path::PathBuf>,
        #[arg(long)]
        json: bool,
    },
}

/// Canonical Anti-Sycophancy & Craft Directness Preamble (`HUMANE-03`).
pub const ANTI_SYCOPHANCY_PREAMBLE: &str = "\
## Humane & Craft Directness Contract (HUMANE-03)\n\
- Never use hollow sycophantic praise (\"Great question!\", \"You're absolutely right!\", \"Brilliant idea!\").\n\
- Push back concisely with technical evidence when a requested pattern violates architecture, security, or YAGNI.\n\
- Optimize for single-shot verified closure rather than open-ended conversational follow-up bait.\n\
- Ground architectural claims in concrete file paths, symbol names, and compiler/test invariants.";

/// Build the effective system prompt for `vox chat`, weaving in [`ANTI_SYCOPHANCY_PREAMBLE`]
/// and (when `vox_mode` is active) the 2026 `.vox` Script Writer contract.
pub fn build_chat_system_prompt(user_system: Option<&str>, vox_mode: bool) -> String {
    if let Some(custom) = user_system {
        format!("{custom}\n\n{ANTI_SYCOPHANCY_PREAMBLE}")
    } else if vox_mode {
        let base_prompt = vox_corpus::training::generate_system_prompt();
        format!(
            "{base_prompt}\n\n\
             ## Output Contract for `.vox` Script Requests\n\
             - Always enclose `.vox` code in a single ```vox fenced block.\n\
             - Use `fn name(param: Type) to ReturnType {{ ... }}` (NEVER `->` for function return types).\n\
             - Use `return expr` for returns and `//` for comments (NEVER `#`).\n\
             - For scripts, define typed helpers and `fn main() to Unit {{ ... }}` (or `fn main() to Result[Unit] {{ ... }}`).\n\
             - Use `Result[T]` with `Ok(val)` and `Error(msg)` (NEVER `Err(...)`).\n\n\
             {ANTI_SYCOPHANCY_PREAMBLE}"
        )
    } else {
        ANTI_SYCOPHANCY_PREAMBLE.to_string()
    }
}

/// Canonical SOTA routing modes supported by `vox chat --model <mode>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SotaRoutingMode {
    Free,
    Auto,
    Efficient,
    Balanced,
    Genius,
}

impl SotaRoutingMode {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "free" | "auto-free" | "zero-cost" => Some(Self::Free),
            "auto" => Some(Self::Auto),
            "efficient" | "efficiency" | "fast" | "economy" => Some(Self::Efficient),
            "balanced" | "standard" => Some(Self::Balanced),
            "genius" | "sota" | "frontier" | "max" | "quality" => Some(Self::Genius),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Auto => "auto",
            Self::Efficient => "efficient",
            Self::Balanced => "balanced",
            Self::Genius => "genius",
        }
    }
}

/// Return true if the string contains a `.vox` file extension reference (e.g. `setup.vox`, `main.vox`),
/// avoiding false positives on `.vox/` or `.vox\` directory paths.
pub fn has_vox_file_extension(lower: &str) -> bool {
    let bytes = lower.as_bytes();
    let ext = b".vox";
    let mut start = 0;
    while let Some(pos) = lower[start..].find(".vox") {
        let abs_pos = start + pos;
        start = abs_pos + ext.len();

        // Must be immediately preceded by an identifier character (alphanumeric, '_', '-')
        if abs_pos == 0 {
            continue;
        }
        let prev_char = bytes[abs_pos - 1] as char;
        let is_valid_prev =
            prev_char.is_ascii_alphanumeric() || prev_char == '_' || prev_char == '-';
        if !is_valid_prev {
            continue;
        }

        // Must be at end-of-string or followed by a non-path / non-ident delimiter
        // (whitespace, quotes, backtick, comma, colon, semicolon, paren, bracket — explicitly NOT '/', '\', or alphanumeric)
        if abs_pos + ext.len() < bytes.len() {
            let next_char = bytes[abs_pos + ext.len()] as char;
            let is_invalid_next = next_char.is_ascii_alphanumeric()
                || next_char == '/'
                || next_char == '\\'
                || next_char == '_'
                || next_char == '-';
            if is_invalid_next {
                continue;
            }
        }

        return true;
    }
    false
}

/// Detect whether the user prompt asks to author `.vox` code or a `.vox` automation script.
pub fn is_vox_script_request(prompt: &str) -> bool {
    let lower = prompt.to_ascii_lowercase();
    has_vox_file_extension(&lower)
        || lower.contains("vox script")
        || lower.contains("voxscript")
        || lower.contains("voxlang")
        || lower.contains("in vox")
        || lower.contains("vox code")
        || lower.contains("vox program")
        || lower.contains("vox function")
        || lower.contains("vox actor")
        || lower.contains("vox workflow")
        || lower.contains("vox component")
}

/// Extract fenced ```vox ... ``` blocks from an LLM reply.
pub fn extract_vox_code_blocks(reply: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut in_vox_block = false;
    let mut current = Vec::new();

    for line in reply.lines() {
        let trimmed = line.trim();
        if !in_vox_block {
            if trimmed.starts_with("```vox") {
                in_vox_block = true;
                current.clear();
            }
        } else if trimmed.starts_with("```") {
            in_vox_block = false;
            let joined = current.join("\n").trim().to_string();
            if !joined.is_empty() {
                blocks.push(joined);
            }
            current.clear();
        } else {
            current.push(line);
        }
    }
    blocks
}

/// Validate `.vox` source using the full compiler frontend (`lex -> parse -> hir -> typeck`).
/// Returns `Ok(())` if 0 errors, or `Err(formatted_diagnostics)` if errors exist.
pub fn verify_vox_snippet(source: &str) -> std::result::Result<(), String> {
    use vox_compiler::typeck::diagnostics::TypeckSeverity;
    match vox_compiler::pipeline::run_frontend_str(source, "chat_script.vox") {
        Ok(result) => {
            let errors: Vec<String> = result
                .diagnostics
                .iter()
                .filter(|d| d.severity == TypeckSeverity::Error)
                .map(|d| {
                    let enriched = d.clone().with_line_col(source);
                    let (line, col) = enriched
                        .line_col
                        .map(|lc| (lc.line_start, lc.col_start))
                        .unwrap_or((1, 1));
                    format!("Line {line}, Col {col}: {}", d.message)
                })
                .collect();
            if errors.is_empty() {
                Ok(())
            } else {
                Err(errors.join("\n"))
            }
        }
        Err(e) => Err(format!("Compiler parse/lex error: {e}")),
    }
}

// Every daemon tool `vox chat` calls; a test checks this file names no tool the registry lacks.
const CHAT_MESSAGE_TOOL: &str = "vox_chat_message";
const LIST_TOOL: &str = "vox_chat_session_list";
const GET_TOOL: &str = "vox_chat_session_get";
const CREATE_TOOL: &str = "vox_chat_session_create";
const APPEND_TOOL: &str = "vox_chat_session_append";
const REWIND_TOOL: &str = "vox_chat_session_rewind";
const UNREWIND_TOOL: &str = "vox_chat_session_unrewind";
const PREF_GET_TOOL: &str = "vox_gui_preference_get";

async fn build_cli_harness_state(
    workspace: Option<&std::path::Path>,
) -> Result<vox_orchestrator_mcp::server_state::ServerState> {
    let ws = match workspace {
        Some(p) => p.to_path_buf(),
        None => std::env::current_dir().context("resolve current dir for vox chat")?,
    };
    let cfg = vox_orchestrator::OrchestratorConfig::default();
    let state = vox_orchestrator_mcp::server_state::ServerState::new_full_at(cfg, Some(&ws));
    let db_dir = ws.join(".vox");
    if let Err(e) = std::fs::create_dir_all(&db_dir) {
        tracing::warn!(error = %e, path = %db_dir.display(), "cli-chat: could not create .vox dir");
    }
    let db_path = db_dir.join("cli-chat.db");
    let state = match vox_db::VoxDb::connect(vox_db::DbConfig::local(
        db_path.to_string_lossy().into_owned(),
    ))
    .await
    {
        Ok(db) => state.with_db_initialized(std::sync::Arc::new(db)).await,
        Err(e) => {
            tracing::warn!(error = %e, path = %db_path.display(), "cli-chat: db attach skipped");
            state
        }
    };
    state.hydrate_workspace_skills_now().await;
    Ok(state)
}

async fn run_trace_subcmd(
    session_id: String,
    workspace: Option<std::path::PathBuf>,
    json: bool,
) -> Result<()> {
    let ws = match workspace.as_deref() {
        Some(p) => p.to_path_buf(),
        None => std::env::current_dir().context("resolve current dir for vox chat trace")?,
    };
    let db_path = ws.join(".vox").join("cli-chat.db");
    if !db_path.is_file() {
        if json {
            println!("[]");
        } else {
            println!(
                "No chat trace database found at {} (session={session_id}).",
                db_path.display()
            );
        }
        return Ok(());
    }
    let state = build_cli_harness_state(Some(&ws)).await?;
    let receipts =
        vox_orchestrator_mcp::chat_tools::chat::flight_recorder::load_session_receipts_with_db(
            &state,
            &session_id,
        )
        .await;
    if json {
        println!("{}", serde_json::to_string_pretty(&receipts)?);
    } else if receipts.is_empty() {
        println!("no flight-recorder receipts found for session `{session_id}`");
    } else {
        for r in &receipts {
            println!("{}", r.format_cli_footer());
            for tc in &r.tool_calls {
                let status = if tc.ok { "ok" } else { "err" };
                println!(
                    "  #{seq} {name} [{status}, {ms}ms, {bytes}B] args={args} -> {prev}",
                    seq = tc.seq,
                    name = tc.name,
                    ms = tc.duration_ms,
                    bytes = tc.result_bytes,
                    args = tc.args_preview,
                    prev = tc.result_preview
                );
            }
        }
    }
    Ok(())
}

async fn run_harness_turn(args: &ChatArgs, message: &str) -> Result<()> {
    let state = build_cli_harness_state(args.workspace.as_deref()).await?;
    vox_orchestrator::runtime::spawn_agent_fleet_if_enabled_with_dispatcher(
        state.orchestrator.clone(),
        Some(
            vox_orchestrator_mcp::autonomous_tool_dispatch::McpToolDispatcher::new_arc(
                state.clone(),
            ),
        ),
    );

    let model_trimmed = args.model.trim();
    let model_lower = model_trimmed.to_ascii_lowercase();
    let needs_ollama_sync = model_lower == "auto"
        || model_lower == "free"
        || model_lower == "auto-local"
        || model_lower == "efficient"
        || model_lower == "balanced"
        || model_lower == "genius"
        || model_lower.starts_with("ollama/")
        || model_lower == vox_config::bootstrap_inference::OPENROUTER_AUTO;
    if needs_ollama_sync {
        let mut reg = {
            let handle = state.orchestrator.models_handle();
            let guard = vox_orchestrator::sync_lock::rw_read(&*handle);
            guard.clone()
        };
        let _ = vox_orchestrator::catalog::sync_installed_ollama(
            &mut reg,
            vox_config::local_ollama_populi_base_url(),
        )
        .await;
        let handle = state.orchestrator.models_handle();
        let mut guard = vox_orchestrator::sync_lock::rw_write(&*handle);
        *guard = reg;
    }

    let mut payload = serde_json::json!({
        "prompt": message,
        "session_id": args.session,
        "dry_run": args.dry_run,
    });
    if let Some(sys) = args.system.as_deref().filter(|s| !s.trim().is_empty()) {
        payload["prompt"] = serde_json::json!(format!("[SYSTEM INSTRUCTIONS]\n{sys}\n\n{message}"));
    }
    if let Some(mode) = args.mode.as_deref().filter(|s| !s.trim().is_empty()) {
        payload["mode"] = serde_json::json!(mode);
    }
    if let Some(ov) = args.oversight.as_deref().filter(|s| !s.trim().is_empty()) {
        let normalized = if ov.trim().eq_ignore_ascii_case("autonomous") {
            "relaxed"
        } else {
            ov.trim()
        };
        payload["oversight_level"] = serde_json::json!(normalized);
    }
    if let Some(skill) = args.skill.as_deref().filter(|s| !s.trim().is_empty()) {
        payload["skill"] = serde_json::json!(skill);
    }

    let force_free = match args.budget_usd {
        Some(cap) if !cap.is_finite() => bail!("--budget-usd must be a finite number (got {cap})"),
        Some(cap) if cap <= 0.0 => true,
        Some(cap) => bail!(
            "--budget-usd {cap} is not enforced per-turn on the harness path yet; set VOX_LIVE_SPEND_CAP_USD={cap} in the environment (or pass --budget-usd 0 for free-tier only, or --raw-llm)"
        ),
        None => false,
    };
    if force_free {
        payload["clutch"] = serde_json::json!("free");
    } else if model_lower == "auto-local" {
        payload["tier"] = serde_json::json!("local");
    } else if let Some(sota_mode) = SotaRoutingMode::parse(model_trimmed) {
        match sota_mode {
            SotaRoutingMode::Free => payload["clutch"] = serde_json::json!("free"),
            SotaRoutingMode::Efficient => payload["clutch"] = serde_json::json!("efficiency"),
            SotaRoutingMode::Balanced => payload["clutch"] = serde_json::json!("balanced"),
            SotaRoutingMode::Genius => payload["clutch"] = serde_json::json!("genius"),
            SotaRoutingMode::Auto => {}
        }
    } else if model_trimmed != vox_config::bootstrap_inference::OPENROUTER_AUTO
        && !model_trimmed.is_empty()
    {
        payload["model_override"] = serde_json::json!(model_trimmed);
    }

    let raw = vox_orchestrator_mcp::caller_role::with_human_remote_operator(
        vox_orchestrator_mcp::dispatch::handle_tool_call(&state, CHAT_MESSAGE_TOOL, payload),
    )
    .await
    .context("vox chat: harness dispatch failed")?;

    let env: serde_json::Value =
        serde_json::from_str(&raw).context("vox chat: invalid JSON envelope from harness")?;
    if env.get("success").and_then(|v| v.as_bool()) == Some(false) {
        let err = env
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown harness error");
        bail!("vox chat failed: {err}");
    }
    let data = env.get("data").unwrap_or(&env);
    let reply = data
        .pointer("/message/content")
        .and_then(|v| v.as_str())
        .or_else(|| data.get("message").and_then(|v| v.as_str()))
        .unwrap_or("");
    println!("{reply}");

    if let Some(receipt_val) = data.get("flight_receipt") {
        if args.json_receipt {
            eprintln!("{}", serde_json::to_string(receipt_val)?);
        } else if let Ok(receipt) = serde_json::from_value::<
            vox_orchestrator_mcp::chat_tools::chat::flight_recorder::HarnessTurnReceiptV1,
        >(receipt_val.clone())
        {
            eprintln!("{}", receipt.format_cli_footer());
        } else {
            eprintln!("{receipt_val}");
        }
    }
    Ok(())
}

async fn run_subcmd(sub: ChatSubcmd) -> Result<()> {
    if let ChatSubcmd::Trace {
        session_id,
        workspace,
        json,
    } = sub
    {
        return run_trace_subcmd(session_id, workspace, json).await;
    }
    use crate::daemon_tool::{daemon_client, tool_call};
    let client = daemon_client().await?;
    let (data, compact) = match sub {
        ChatSubcmd::Sessions { json } => (
            tool_call(&client, LIST_TOOL, serde_json::json!({})).await?,
            json,
        ),
        ChatSubcmd::History { session_id, json } => (
            tool_call(
                &client,
                GET_TOOL,
                serde_json::json!({ "session_id": session_id }),
            )
            .await?,
            json,
        ),
        // Client-side copy, as the GUI forks (`chat_arena_branch::fork_session_impl`).
        ChatSubcmd::Fork { session_id, json } => {
            // ponytail: one call per message; a server-side copy if long forks are slow.
            let messages = tool_call(
                &client,
                GET_TOOL,
                serde_json::json!({ "session_id": session_id, "limit": u32::MAX }),
            )
            .await?;
            let messages = messages.as_array().context("transcript is not a list")?;
            if messages.is_empty() {
                bail!("no messages in session {session_id}");
            }
            let fork = tool_call(
                &client,
                CREATE_TOOL,
                serde_json::json!({ "title": format!("Fork of {session_id}") }),
            )
            .await?;
            for message in messages {
                tool_call(
                    &client,
                    APPEND_TOOL,
                    forked_append(&fork["session_id"], &session_id, message),
                )
                .await?;
            }
            (fork, json)
        }
        ChatSubcmd::Rewind {
            session_id,
            message_id,
            chat_only,
            json,
        } => (
            tool_call(
                &client,
                REWIND_TOOL,
                serde_json::json!({
                    "session_id": session_id,
                    "message_id": message_id,
                    "restore_files": !chat_only,
                }),
            )
            .await?,
            json,
        ),
        ChatSubcmd::Unrewind { session_id, json } => (
            tool_call(
                &client,
                UNREWIND_TOOL,
                serde_json::json!({ "session_id": session_id }),
            )
            .await?,
            json,
        ),
        ChatSubcmd::Trace { .. } => unreachable!("handled before daemon_client()"),
        ChatSubcmd::Posture { session_id, json } => {
            let mut posture = serde_json::json!({});
            // Session key first, then the default, as the GUI reads it.
            for id in session_id.as_deref().into_iter().chain(["default"]) {
                let raw = tool_call(
                    &client,
                    PREF_GET_TOOL,
                    serde_json::json!({ "key": format!("gui.chat_posture.{id}") }),
                )
                .await?;
                if let Some(raw) = raw.as_str().filter(|s| !s.trim().is_empty()) {
                    posture = serde_json::from_str(raw).context("stored chat posture")?;
                    break;
                }
            }
            (posture, json)
        }
    };
    if compact {
        println!("{}", serde_json::to_string(&data)?);
    } else {
        println!("{}", serde_json::to_string_pretty(&data)?);
    }
    Ok(())
}

/// Append arguments that copy `message` (a `ChatMessageDto`) into session `fork_id`.
fn forked_append(
    fork_id: &serde_json::Value,
    source_id: &str,
    message: &serde_json::Value,
) -> serde_json::Value {
    let mut meta = serde_json::json!({ "forked_from_session_id": source_id });
    for key in [
        "model_id",
        "latency_ms",
        "selection_reason",
        "vcs_checkpoint_op_id",
    ] {
        meta[key] = message[key].clone();
    }
    serde_json::json!({
        "session_id": fork_id,
        "role": message["role"],
        "content": message["content"],
        "metadata_json": meta.to_string(),
    })
}

/// Run `vox chat`: send `args.message` through the full in-process orchestrator/agent
/// harness (`vox_chat_message`) by default, or bypass with `--raw-llm`.
pub async fn run(args: ChatArgs) -> Result<()> {
    if let Some(sub) = args.subcmd {
        return run_subcmd(sub).await;
    }
    let message = args.message.clone().unwrap_or_default();
    if message.trim().is_empty() {
        bail!("vox chat: message must not be empty");
    }
    if !args.raw_llm {
        return run_harness_turn(&args, &message).await;
    }
    let args_message = message;

    let vox_mode = is_vox_script_request(&args_message);
    let mut messages = Vec::with_capacity(4);
    let system_prompt = build_chat_system_prompt(args.system.as_deref(), vox_mode);
    messages.push(LlmChatMessage {
        role: "system".to_string(),
        content: system_prompt,
        ..Default::default()
    });
    messages.push(LlmChatMessage {
        role: "user".to_string(),
        content: args_message.clone(),
        ..Default::default()
    });

    let effective_model_arg = if let Some(cap) = args.budget_usd {
        if !cap.is_finite() {
            bail!("--budget-usd must be a finite number (got {cap})");
        }
        if cap <= 0.0 {
            let sig = vox_orchestrator::budget::BudgetSignal::CostExceeded {
                cost_usd: 0.0,
                limit_usd: cap.max(0.0),
            };
            if let Some(note) = sig.cost_exceeded_recommendation() {
                eprintln!("budget-cap: {note}");
            }
            "free".to_string()
        } else {
            args.model.clone()
        }
    } else {
        args.model.clone()
    };

    let selected_tier_label = SotaRoutingMode::parse(&effective_model_arg)
        .map(|m| m.label().to_string())
        .unwrap_or_else(|| "explicit".to_string());

    let candidates: Vec<(LlmConfig, String, String)> =
        if let Some(mode) = SotaRoutingMode::parse(&effective_model_arg) {
            let routed = route_sota_mode(mode, &args_message, args.budget_usd).await?;
            if let Some((_, primary_id, reason)) = routed.first() {
                eprintln!("sota-route[{}]: {primary_id} ({reason})", mode.label());
            }
            routed
        } else {
            let mut cfg = resolve_chat_config(&effective_model_arg)?;
            cfg.telemetry_task_category = Some("cli-chat".to_string());
            vec![(
                cfg,
                effective_model_arg.clone(),
                "explicit model".to_string(),
            )]
        };

    let base_url = vox_config::inference::resolve_vox_local_base_url();

    let opts = ActivityOptions::new();
    let mut last_err = String::new();
    let mut final_response = None;
    let mut active_config = candidates[0].0.clone();
    let original_candidates_count = candidates.len();
    let mut candidates_vec = candidates;
    let mut reroute_hops_used = 0;
    const MAX_404_REROUTE_HOPS: usize = 1;

    let mut idx = 0;
    while idx < candidates_vec.len() {
        let (mut config, model_id, _reason) = candidates_vec[idx].clone();
        idx += 1;
        config.telemetry_task_category = Some(if vox_mode {
            "cli-chat-vox-script".to_string()
        } else {
            "cli-chat".to_string()
        });
        let is_local = config.provider == "voxlocal";
        let chat_result: Result<vox_actor_runtime::llm::LlmResponse, String> =
            match llm_chat(&opts, messages.clone(), config.clone()).await {
                vox_actor_runtime::ActivityResult::Ok(inner) => inner,
                vox_actor_runtime::ActivityResult::Failed(e) => Err(e.to_string()),
                vox_actor_runtime::ActivityResult::Cancelled => {
                    Err("activity cancelled".to_string())
                }
            };

        match chat_result {
            Ok(resp) if !resp.content.trim().is_empty() => {
                if idx > 1 {
                    eprintln!("sota-route[fallback#{idx}]: succeeded with {model_id}");
                }
                active_config = config;
                final_response = Some(resp);
                break;
            }
            Ok(_) => {
                last_err = format!("model {model_id} returned an empty response");
            }
            Err(e) => {
                if is_local && is_connection_error(&e) {
                    last_err = format!(
                        "Error: Local inference server is not running on {}. Start it with 'vox mens serve' or specify a cloud model.",
                        base_url.trim_end_matches('/')
                    );
                } else {
                    last_err = e;
                }
                eprintln!("sota-route[candidate#{idx} {model_id}]: {last_err}");

                // If this is a 404 / model-not-found / no longer available error:
                // 1. Record a disk 404 tombstone so ~/.vox/cache/model-tombstones.v1.json
                //    immediately marks the dead model Deprecated/Outage.
                // 2. If candidates.len() == 1, perform at most 1 automatic re-route hop.
                if is_model_not_found_error(&last_err) {
                    let now_unix = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    let mut registry = vox_orchestrator::models::ModelRegistry::from_cache();
                    let hint = registry.record_404_tombstone(
                        &model_id,
                        &config.provider,
                        &last_err,
                        now_unix,
                    );
                    if let Some(ref h) = hint {
                        eprintln!(
                            "sota-route[404-tombstone]: recorded dead model {model_id}. Replacement hint: {h}"
                        );
                    } else {
                        eprintln!("sota-route[404-tombstone]: recorded dead model {model_id}");
                    }

                    if original_candidates_count == 1 && reroute_hops_used < MAX_404_REROUTE_HOPS {
                        reroute_hops_used += 1;
                        if let Some((rerouted_cfg, rerouted_id, rerouted_reason)) =
                            find_404_failover_candidate_with_hint(
                                &model_id,
                                hint.as_deref(),
                                &args_message,
                                &registry,
                            )
                        {
                            eprintln!(
                                "sota-route[404-reroute]: re-routing to {rerouted_id} ({rerouted_reason})"
                            );
                            candidates_vec.push((rerouted_cfg, rerouted_id, rerouted_reason));
                        }
                    }
                }
            }
        }
    }

    let mut response = match final_response {
        Some(r) => r,
        None => {
            if last_err.starts_with("Error: Local inference server is not running") {
                bail!("{last_err}");
            }
            return Err(anyhow::anyhow!(last_err)).context("vox chat: llm_chat failed");
        }
    };

    let mut cumulative_spend_usd = response.cost_usd.unwrap_or(0.0);

    // Compiler-in-the-loop verification & self-repair for `.vox` script writer requests.
    if vox_mode {
        for attempt in 1..=2 {
            if let Some(cap) = args.budget_usd.filter(|&c| c > 0.0)
                && cumulative_spend_usd >= cap
            {
                eprintln!(
                    "vox-script-verify: skipping paid self-repair retry (cumulative spend ${cumulative_spend_usd:.5} >= --budget-usd ${cap:.5})"
                );
                break;
            }
            let blocks = extract_vox_code_blocks(&response.content);
            if blocks.is_empty() && !response.content.contains("fn ") {
                // Plain Markdown prose with zero `.vox` code blocks and zero `fn ` declarations;
                // do not feed plain English prose to verify_vox_snippet.
                break;
            }
            let target_code = blocks
                .first()
                .cloned()
                .unwrap_or_else(|| response.content.trim().to_string());
            match verify_vox_snippet(&target_code) {
                Ok(()) => {
                    eprintln!("vox-script-verify: PASS (compiler frontend 0 errors)");
                    break;
                }
                Err(diag) => {
                    eprintln!(
                        "vox-script-verify[attempt {attempt}]: repairing compiler diagnostics:\n{diag}"
                    );
                    messages.push(LlmChatMessage {
                        role: "assistant".to_string(),
                        content: response.content.clone(),
                        ..Default::default()
                    });
                    messages.push(LlmChatMessage {
                        role: "user".to_string(),
                        content: format!(
                            "The `.vox` code failed the Vox 2026 compiler check with:\n{diag}\n\n\
                             Fix all compiler errors and reply with the corrected `.vox` program inside a ```vox fenced block. \
                             Remember: use `fn name(...) to RetType {{ ... }}`, `return`, and `Error(msg)` (never `Err`)."
                        ),
                        ..Default::default()
                    });
                    if let vox_actor_runtime::ActivityResult::Ok(Ok(repaired)) =
                        llm_chat(&opts, messages.clone(), active_config.clone()).await
                    {
                        cumulative_spend_usd += repaired.cost_usd.unwrap_or(0.0);
                        if !repaired.content.trim().is_empty() {
                            response = repaired;
                        }
                    }
                }
            }
        }
    }

    println!("{}", response.content);

    let receipt = vox_orchestrator::budget::TurnCostReceipt::new(
        if response.model.is_empty() {
            active_config.model.clone()
        } else {
            response.model.clone()
        },
        selected_tier_label,
        response.prompt_tokens as u64,
        response.cache_read_tokens as u64,
        response.completion_tokens as u64,
        response.cost_usd.unwrap_or(0.0),
    );
    eprintln!("{}", receipt.format_footer());

    Ok(())
}

#[allow(dead_code)]
fn is_local_mens_server_reachable() -> bool {
    use std::net::{SocketAddr, TcpStream};
    use std::time::Duration;

    let endpoint = std::env::var("VOX_LOCAL_ENDPOINT")
        .or_else(|_| std::env::var("VOX_LOCAL_LLM_URL"))
        .unwrap_or_else(|_| "http://127.0.0.1:11435".to_string());
    let host_port = endpoint
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .split('/')
        .next()
        .unwrap_or("127.0.0.1:11435");
    if let Ok(addr) = host_port.parse::<SocketAddr>() {
        TcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_ok()
    } else {
        false
    }
}

/// Build the SOTA routing request for a given [`SotaRoutingMode`] and user prompt.
pub fn build_sota_selection_request(
    mode: SotaRoutingMode,
    prompt: &str,
) -> vox_orchestrator::models::ModelSelectionRequest {
    use vox_orchestrator::models::{ModelSelectionRequest, SelectionAxes, SelectionIntent};
    use vox_orchestrator::types::TaskCategory;

    let is_code = is_vox_script_request(prompt)
        || prompt.to_ascii_lowercase().contains("write a ")
        || prompt.to_ascii_lowercase().contains("implement ")
        || prompt.to_ascii_lowercase().contains("function ")
        || prompt.to_ascii_lowercase().contains("script");
    let task_category = if is_code {
        TaskCategory::CodeGen
    } else {
        TaskCategory::Chat
    };

    let (intent, clutch) = match mode {
        SotaRoutingMode::Free => (
            SelectionIntent {
                task: task_category,
                axes: SelectionAxes::FREE,
                complexity: 4,
                context_size_hint: None,
                caller_hint: Some("chat-free"),
                prefer_local: false,
                max_cost_usd_per_call: Some(0.0),
                cacheable_workload: false,
                allow_free_in_performance_mode: true,
                context_fill_ratio: None,
                required_param: None,
                workspace_context: None,
            },
            Some(vox_orchestrator::mode::ClutchProfile::Free),
        ),
        SotaRoutingMode::Efficient => (
            SelectionIntent {
                task: task_category,
                axes: SelectionAxes::EFFICIENCY,
                complexity: 3,
                context_size_hint: None,
                caller_hint: Some("chat-efficient"),
                prefer_local: false,
                max_cost_usd_per_call: None,
                cacheable_workload: false,
                allow_free_in_performance_mode: false,
                context_fill_ratio: None,
                required_param: None,
                workspace_context: None,
            },
            Some(vox_orchestrator::mode::ClutchProfile::Efficiency),
        ),
        SotaRoutingMode::Balanced => (
            SelectionIntent {
                task: task_category,
                axes: SelectionAxes::BALANCED,
                complexity: 6,
                context_size_hint: None,
                caller_hint: Some("chat-balanced"),
                prefer_local: false,
                max_cost_usd_per_call: None,
                cacheable_workload: false,
                allow_free_in_performance_mode: false,
                context_fill_ratio: None,
                required_param: None,
                workspace_context: None,
            },
            Some(vox_orchestrator::mode::ClutchProfile::Balanced),
        ),
        SotaRoutingMode::Genius => (
            SelectionIntent {
                task: if is_code {
                    TaskCategory::CodeGen
                } else {
                    TaskCategory::Chat
                },
                axes: SelectionAxes::QUALITY_FIRST,
                complexity: 9,
                context_size_hint: None,
                caller_hint: Some("chat-genius"),
                prefer_local: false,
                max_cost_usd_per_call: None,
                cacheable_workload: false,
                allow_free_in_performance_mode: false,
                context_fill_ratio: None,
                required_param: None,
                workspace_context: None,
            },
            Some(vox_orchestrator::mode::ClutchProfile::Genius),
        ),
        SotaRoutingMode::Auto => (
            SelectionIntent {
                task: task_category,
                axes: if is_code {
                    SelectionAxes::QUALITY_FIRST
                } else {
                    SelectionAxes::BALANCED
                },
                complexity: if is_code { 7 } else { 5 },
                context_size_hint: None,
                caller_hint: Some("chat-auto"),
                prefer_local: false,
                max_cost_usd_per_call: None,
                cacheable_workload: false,
                allow_free_in_performance_mode: false,
                context_fill_ratio: None,
                required_param: None,
                workspace_context: None,
            },
            None,
        ),
    };
    ModelSelectionRequest::from_intent(intent).with_clutch(clutch)
}

/// Vox's canonical selection for a chat turn: the cached catalog plus every persisted
/// routing signal, through `decide()`, returning a ranked cascade of `(LlmConfig, id, reason)`.
async fn route_sota_mode(
    mode: SotaRoutingMode,
    prompt: &str,
    budget_usd: Option<f64>,
) -> Result<Vec<(LlmConfig, String, String)>> {
    use vox_orchestrator::models::{ModelRegistry, decide, llm_config_for_spec};

    let mut registry = ModelRegistry::from_cache();
    vox_orchestrator::catalog::sync_installed_ollama(
        &mut registry,
        vox_config::local_ollama_populi_base_url(),
    )
    .await;
    if let Some(db) =
        vox_db::connect_workspace_journey_optional(vox_db::DbConnectSurface::CliWorkspace, true)
            .await
    {
        registry.inject_evidence_from_db(&db).await;
    }

    let mut request = build_sota_selection_request(mode, prompt);
    if let Some(cap) = budget_usd.filter(|&c| c > 0.0 && c.is_finite()) {
        request.intent.max_cost_usd_per_call = Some(cap);
    }
    let task_category = request.intent.task;
    let decision = decide(&request, &registry).with_context(|| {
        format!(
            "vox chat --model {}: no routable model (no provider key resolves, or no candidate is \
             confirmed — run `vox model discover --force` or set a provider key)",
            mode.label()
        )
    })?;

    let mut cascade = Vec::new();
    let primary_reason = decision.outcome.reason.to_string();
    let primary_cfg = llm_config_for_spec(&decision.outcome.model_spec, task_category);
    cascade.push((
        primary_cfg,
        decision.selected_model.clone(),
        primary_reason.clone(),
    ));

    for cand_id in &decision.alternatives {
        if *cand_id == decision.selected_model {
            continue;
        }
        if let Some(spec) = registry.get(cand_id) {
            let cfg = llm_config_for_spec(&spec, task_category);
            cascade.push((cfg, cand_id.clone(), "alternative candidate".to_string()));
        }
        if cascade.len() >= 4 {
            break;
        }
    }

    if mode == SotaRoutingMode::Free {
        let free_slug = vox_config::OPENROUTER_FREE_FALLBACK_MODELS
            .first()
            .copied()
            .unwrap_or(vox_config::OPENROUTER_FREE);
        let mut or_free = LlmConfig::openrouter(free_slug);
        or_free.cost_per_1k = Some(0.0);
        cascade.push((
            or_free,
            free_slug.to_string(),
            "openrouter verified :free fallback".to_string(),
        ));
    } else if cascade.len() < 2 {
        let or_auto = LlmConfig::openrouter(vox_config::bootstrap_inference::OPENROUTER_AUTO);
        cascade.push((
            or_auto,
            vox_config::bootstrap_inference::OPENROUTER_AUTO.to_string(),
            "openrouter/auto router fallback".to_string(),
        ));
    }

    Ok(cascade)
}

/// Return true if the error message indicates an HTTP 404 / model not found / no longer available failure.
pub fn is_model_not_found_error(err_str: &str) -> bool {
    let lower = err_str.to_ascii_lowercase();
    err_str.contains("MODEL_NOT_FOUND")
        || lower.contains("status 404")
        || lower.contains("404 not found")
        || lower.contains("(404)")
        || lower.contains("http 404")
        || lower.contains("model not found")
        || lower.contains("not_found")
        || lower.contains("no longer available")
}

/// Helper to select at most 1 automatic failover candidate when a model hits a 404 tombstone.
pub fn find_404_failover_candidate(
    failed_model_id: &str,
    prompt: &str,
    registry: &vox_orchestrator::models::ModelRegistry,
) -> Option<(LlmConfig, String, String)> {
    find_404_failover_candidate_with_hint(failed_model_id, None, prompt, registry)
}

/// Prefer an extracted upstream replacement hint when routable, else fall back to canonical `decide()`.
pub fn find_404_failover_candidate_with_hint(
    failed_model_id: &str,
    replacement_hint: Option<&str>,
    prompt: &str,
    registry: &vox_orchestrator::models::ModelRegistry,
) -> Option<(LlmConfig, String, String)> {
    use vox_orchestrator::models::{decide, llm_config_for_spec};

    let request = build_sota_selection_request(SotaRoutingMode::Auto, prompt);
    let task_category = request.intent.task;
    if let Some(hint) = replacement_hint
        && let Some(spec) = registry.get(hint)
        && spec.id != failed_model_id
        && registry.operational_status(&spec.id).is_routable()
    {
        let cfg = llm_config_for_spec(&spec, task_category);
        return Some((
            cfg,
            spec.id.clone(),
            format!("404 replacement hint `{hint}`"),
        ));
    }
    if let Some(decision) = decide(&request, registry) {
        if decision.selected_model != failed_model_id {
            let cfg = llm_config_for_spec(&decision.outcome.model_spec, task_category);
            return Some((
                cfg,
                decision.selected_model.clone(),
                format!("404 failover reroute: {}", decision.outcome.reason),
            ));
        }
        for alt_id in &decision.alternatives {
            if alt_id != failed_model_id {
                if let Some(spec) = registry.get(alt_id) {
                    let cfg = llm_config_for_spec(&spec, task_category);
                    return Some((cfg, alt_id.clone(), "404 failover alternative".to_string()));
                }
            }
        }
    }
    None
}

fn is_connection_error(err: &str) -> bool {
    let lower = err.to_ascii_lowercase();
    // HTTP status errors indicate the server IS running and replied; do not treat as connection failures.
    if lower.contains("status code")
        || lower.contains("status client error")
        || lower.contains("status server error")
        || lower.contains("404 not found")
        || lower.contains("500 internal server error")
        || lower.contains("400 bad request")
    {
        return false;
    }

    lower.contains("connection refused")
        || lower.contains("failed to connect")
        || lower.contains("error sending request")
        || lower.contains("tcp connect error")
        || lower.contains("connection error")
        || lower.contains("connect error")
        || lower.contains("network unreachable")
        || lower.contains("host unreachable")
        || lower.contains("os error 61")
        || lower.contains("os error 111")
        || lower.contains("os error 10061")
}

pub(crate) fn resolve_chat_config(model: &str) -> anyhow::Result<LlmConfig> {
    resolve_chat_config_with_auto_pick(model, None)
}

pub(crate) fn resolve_chat_config_with_auto_pick(
    model: &str,
    auto_pick: Option<Result<vox_orchestrator::models::auto_select::AutoModelSelection, String>>,
) -> anyhow::Result<LlmConfig> {
    if model == "auto-local"
        || model.starts_with("vox-mens-")
        || model.starts_with("mens/")
        || model.starts_with("voxlocal")
        || model.starts_with("populi_local")
        || (model.starts_with("qwen/") && model.ends_with("-8b") && !model.contains(':'))
    {
        let effective_model = if model == "auto-local" {
            let selection = if let Some(picked) = auto_pick {
                picked
            } else {
                // Discrete-GPU VRAM comes from the nvml-probe plugin, if installed.
                vox_orchestrator_mcp::server_state::vram_probe::register_nvml_vram_probe();
                vox_orchestrator::models::auto_select::select_optimal_local_model_for_host()
            };
            selection.map_err(anyhow::Error::msg)?.selected_model_id
        } else {
            model.to_string()
        };

        let base_url = vox_config::inference::resolve_vox_local_base_url();
        let chat_url = format!("{}/v1/chat/completions", base_url.trim_end_matches('/'));
        Ok(LlmConfig {
            provider: "voxlocal".to_string(),
            model: effective_model,
            cost_per_1k: None,
            base_url: Some(chat_url),
            api_key: None,
            temperature: None,
            top_p: None,
            max_tokens: Some(2048),
            reasoning_max_tokens: None,
            response_format: None,
            tools: None,
            tool_choice: None,
            timeout_ms: None,
            telemetry_session_id: None,
            telemetry_user_id: None,
            telemetry_task_category: None,
            telemetry_strength_tag: None,
            telemetry_trace_id: None,
            telemetry_attempt_number: None,
            telemetry_skip_interaction: false,
            seed: None,
        })
    } else if model.starts_with("ollama")
        || (model.contains("qwen3") && !model.contains('/'))
        // vox-deprecated-since="0.6.0" retire-by="0.8.0" reason="Retired in favor of Qwen 3 (Qwen/Qwen3-8B)" canonical="qwen3"
        || (model.contains("qwen2.5-coder") && !model.contains('/'))
        || model.starts_with("local")
    {
        Ok(LlmConfig::ollama(model))
    } else if model.starts_with("google-direct/") {
        Ok(LlmConfig::direct("gemini", model))
    } else if model.starts_with("anthropic-direct/") {
        Ok(LlmConfig::direct("anthropic", model))
    } else {
        Ok(LlmConfig::openrouter(model))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `vox chat` arg parsing: the message is positional and required, `--model`
    /// defaults to `openrouter/auto`, and both are overridable. Mirrors the
    /// `cli-harness-eval-arg-parsing` golden-task pattern
    /// (`crates/vox-cli/src/commands/harness/eval.rs`) of exercising clap-derive
    /// dispatch directly, without a live backend.
    #[test]
    fn chat_args_parse_defaults_and_overrides() {
        let default_args = ChatArgs::try_parse_from(["chat", "hello there"])
            .expect("default parse should succeed");
        assert_eq!(default_args.message.as_deref(), Some("hello there"));
        assert_eq!(default_args.model, "openrouter/auto");
        assert_eq!(default_args.system, None);

        let explicit_args = ChatArgs::try_parse_from([
            "chat",
            "hi",
            "--model",
            "anthropic/claude-3-7-sonnet",
            "--system",
            "be terse",
        ])
        .expect("explicit parse should succeed");
        assert_eq!(explicit_args.message.as_deref(), Some("hi"));
        assert_eq!(explicit_args.model, "anthropic/claude-3-7-sonnet");
        assert_eq!(explicit_args.system.as_deref(), Some("be terse"));
    }

    #[test]
    fn chat_routing_ollama_vs_openrouter() {
        let local_qwen = resolve_chat_config("qwen3:8b").expect("chat config");
        assert_eq!(local_qwen.provider, "ollama");

        let openrouter_qwen = resolve_chat_config("qwen/qwen3-32b-instruct").expect("chat config");
        assert_eq!(openrouter_qwen.provider, "openrouter");

        let catalog_local_qwen = resolve_chat_config("qwen/qwen-3-8b").expect("chat config");
        assert_eq!(catalog_local_qwen.provider, "voxlocal");

        let local_qwen25 = resolve_chat_config("qwen2.5-coder:7b").expect("chat config");
        assert_eq!(local_qwen25.provider, "ollama");

        let openrouter_qwen25 =
            resolve_chat_config("qwen/qwen2.5-coder-32b-instruct").expect("chat config");
        assert_eq!(openrouter_qwen25.provider, "openrouter");
    }

    #[test]
    fn chat_args_require_message() {
        assert!(ChatArgs::try_parse_from(["chat"]).is_err());
    }

    #[test]
    fn chat_routing_auto_and_mens() {
        let pin = "Qwen/Qwen3-14B@40c069824f4251a91eefaf281ebe4c544efd3e18";
        let auto_cfg = resolve_chat_config_with_auto_pick(
            "auto-local",
            Some(Ok(
                vox_orchestrator::models::auto_select::AutoModelSelection {
                    selected_model_id: pin.to_string(),
                    size: "14B".to_string(),
                    free_mb: 25_000,
                    floor_mb: 20_000,
                    reason: "14B QLoRA floor_mb 20000 fits free_mb 25000".to_string(),
                    detected_vram_gb: 25_000_f64 / 1024.0,
                    tier_reason: "14B QLoRA floor_mb 20000 fits free_mb 25000".to_string(),
                },
            )),
        )
        .expect("injected pick");
        assert_eq!(auto_cfg.provider, "voxlocal");
        assert_eq!(auto_cfg.model, pin);
        assert!(auto_cfg.base_url.unwrap().contains("11435"));

        let refused =
            resolve_chat_config_with_auto_pick("auto-local", Some(Err("unreadable".into())));
        assert!(
            refused.is_err(),
            "an unreadable reading must not invent a model"
        );

        let mens_cfg =
            resolve_chat_config("mens/runs/qwen3_27b_metal_check/quant_q8_0").expect("chat config");
        assert_eq!(mens_cfg.provider, "voxlocal");
        assert_eq!(mens_cfg.model, "mens/runs/qwen3_27b_metal_check/quant_q8_0");

        let vox_mens_cfg = resolve_chat_config("vox-mens-8b-v0.6").expect("chat config");
        assert_eq!(vox_mens_cfg.provider, "voxlocal");
        assert_eq!(vox_mens_cfg.model, "vox-mens-8b-v0.6");
    }

    #[test]
    fn test_is_connection_error_detection() {
        assert!(is_connection_error("tcp connect error: Connection refused"));
        assert!(is_connection_error(
            "error sending request for url (http://127.0.0.1:11434/v1/chat/completions): connection refused"
        ));
        assert!(is_connection_error("os error 61"));
        assert!(is_connection_error("failed to connect to host"));

        // HTTP status errors from running local server must NOT be classified as connection errors:
        assert!(!is_connection_error(
            "HTTP status client error (404 Not Found) for url (http://127.0.0.1:11434/v1/chat/completions)"
        ));
        assert!(!is_connection_error("status code: 400 Bad Request"));
        assert!(!is_connection_error(
            "status code: 500 Internal Server Error"
        ));
        assert!(!is_connection_error("status code: 404 Not Found"));
    }

    #[test]
    fn sota_routing_modes_parse_and_configure_intents() {
        use vox_orchestrator::types::TaskCategory;

        assert_eq!(SotaRoutingMode::parse("free"), Some(SotaRoutingMode::Free));
        assert_eq!(SotaRoutingMode::parse("auto"), Some(SotaRoutingMode::Auto));
        assert_eq!(
            SotaRoutingMode::parse("efficient"),
            Some(SotaRoutingMode::Efficient)
        );
        assert_eq!(
            SotaRoutingMode::parse("balanced"),
            Some(SotaRoutingMode::Balanced)
        );
        assert_eq!(
            SotaRoutingMode::parse("genius"),
            Some(SotaRoutingMode::Genius)
        );
        assert_eq!(SotaRoutingMode::parse("anthropic/claude-sonnet-4"), None);

        let free_req = build_sota_selection_request(SotaRoutingMode::Free, "Write a .vox script");
        assert!(free_req.intent.allow_free_in_performance_mode);
        assert_eq!(free_req.intent.task, TaskCategory::CodeGen);

        let genius_req =
            build_sota_selection_request(SotaRoutingMode::Genius, "Analyze distributed consensus");
        assert!(!genius_req.intent.allow_free_in_performance_mode);
        assert_eq!(genius_req.intent.task, TaskCategory::Chat);
        assert_eq!(genius_req.intent.complexity, 9);
    }

    #[test]
    fn vox_script_extractor_and_compiler_verifier_work() {
        assert!(is_vox_script_request(
            "Write a .vox script that formats files"
        ));
        assert!(!is_vox_script_request("What is the capital of France?"));
        assert!(!is_vox_script_request(
            "Review .vox/store.sqlite and ~/.vox/clavis_vault.db lock contention"
        ));
        assert!(!is_vox_script_request(
            "Inspect /Users/me/.vox/cache/model-catalog.v1.json"
        ));
        assert!(is_vox_script_request(
            "Write scripts/setup.vox to check env"
        ));
        assert!(is_vox_script_request(
            "Implement a vox script for migrations"
        ));

        let sample_reply = "Here is your script:\n```vox\nfn add(a: int, b: int) to int {\n    return a + b\n}\n\nfn main() to Unit {\n    print(str(add(2, 3)))\n}\n```\n";
        let blocks = extract_vox_code_blocks(sample_reply);
        assert_eq!(blocks.len(), 1);
        assert!(
            verify_vox_snippet(&blocks[0]).is_ok(),
            "valid 2026 .vox script must pass compiler verification"
        );
    }

    #[test]
    fn humane_anti_sycophancy_prompt_and_budget_usd_flag_work() {
        let prompt = build_chat_system_prompt(None, false);
        assert!(prompt.contains("HUMANE-03"));
        assert!(prompt.contains("Never use hollow sycophantic praise"));
        assert!(prompt.contains("single-shot verified closure"));

        let vox_prompt = build_chat_system_prompt(None, true);
        assert!(vox_prompt.contains("Output Contract for `.vox` Script Requests"));
        assert!(vox_prompt.contains("HUMANE-03"));

        let args = ChatArgs::try_parse_from(["chat", "check budget", "--budget-usd", "0.0"])
            .expect("budget_usd flag should parse");
        assert_eq!(args.budget_usd, Some(0.0));
        assert_eq!(args.message.as_deref(), Some("check budget"));
        let sessions = ChatArgs::try_parse_from(["chat", "sessions", "--json"])
            .expect("sessions subcommand should parse");
        assert!(matches!(
            sessions.subcmd,
            Some(ChatSubcmd::Sessions { json: true })
        ));
        let rewind = ChatArgs::try_parse_from(["chat", "rewind", "s1", "--to", "42"])
            .expect("rewind subcommand should parse");
        assert!(matches!(
            rewind.subcmd,
            Some(ChatSubcmd::Rewind { message_id: 42, .. })
        ));
        let trace = ChatArgs::try_parse_from(["chat", "trace", "s1", "--json"])
            .expect("trace subcommand should parse");
        assert!(matches!(
            trace.subcmd,
            Some(ChatSubcmd::Trace {
                session_id,
                json: true,
                ..
            }) if session_id == "s1"
        ));
        let harness = ChatArgs::try_parse_from([
            "chat",
            "fix it",
            "--session",
            "cli-1",
            "--mode",
            "plan",
            "--dry-run",
            "--skill",
            "audit",
            "--json-receipt",
        ])
        .expect("harness flags should parse");
        assert_eq!(harness.session, "cli-1");
        assert_eq!(harness.mode.as_deref(), Some("plan"));
        assert!(harness.dry_run);
        assert_eq!(harness.skill.as_deref(), Some("audit"));
        assert!(harness.json_receipt);
        assert!(!harness.raw_llm);
    }

    #[test]
    fn every_tool_name_in_chat_is_in_the_mcp_registry() {
        let names: Vec<&str> = include_str!("chat.rs")
            .split('"')
            .filter(|s| {
                s.strip_prefix("vox_").is_some_and(|r| {
                    !r.is_empty() && r.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
                })
            })
            .collect();
        assert!(names.contains(&LIST_TOOL), "scan found nothing: {names:?}");
        for name in names {
            assert!(
                vox_mcp_registry::registry_entry(name).is_some(),
                "`{name}` is not in contracts/mcp/tool-registry.canonical.yaml"
            );
        }
    }

    #[test]
    fn forked_append_keeps_content_and_records_the_source() {
        let message = serde_json::json!({"role": "user", "content": "hi", "model_id": "m/x"});
        let args = forked_append(&serde_json::json!("new"), "old", &message);
        assert_eq!(args["session_id"], "new");
        assert_eq!(args["content"], "hi");
        let meta: serde_json::Value =
            serde_json::from_str(args["metadata_json"].as_str().unwrap()).unwrap();
        assert_eq!(meta["model_id"], "m/x");
        assert_eq!(meta["forked_from_session_id"], "old");
    }

    #[test]
    fn test_is_model_not_found_error_and_failover_candidate() {
        assert!(is_model_not_found_error(
            "MODEL_NOT_FOUND: LLM API returned error (404)"
        ));
        assert!(is_model_not_found_error(
            "LLM API returned error (404): Not Found"
        ));
        assert!(is_model_not_found_error("provider returned status 404"));
        assert!(is_model_not_found_error(
            "The model `mistral/7b` is no longer available"
        ));
        assert!(is_model_not_found_error(
            "model not found in upstream registry"
        ));
        assert!(!is_model_not_found_error(
            "rate limit exceeded, try again in 5s"
        ));
        assert!(!is_model_not_found_error(
            "HTTP request failed: connection refused"
        ));

        let registry = vox_orchestrator::models::ModelRegistry::from_cache();
        // If the failed model is excluded, the failover helper should return an alternative or None
        let candidate = find_404_failover_candidate("nonexistent/dead-model", "hello", &registry);
        if let Some((cfg, id, _)) = candidate {
            assert_ne!(id, "nonexistent/dead-model");
            assert_ne!(cfg.model, "nonexistent/dead-model");
        }
    }

    #[tokio::test]
    async fn run_trace_subcmd_does_not_create_db_when_missing() {
        let dir = tempfile::tempdir().expect("tempdir");
        run_trace_subcmd(
            "missing-session".to_string(),
            Some(dir.path().to_path_buf()),
            true,
        )
        .await
        .expect("trace should succeed cleanly when db missing");
        assert!(
            !dir.path().join(".vox").exists(),
            "vox chat trace must not create .vox dir when db is absent"
        );
    }
}
