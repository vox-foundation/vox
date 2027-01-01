# Requirements — Milestone `v13.6`

**Milestone:** Live End-to-End Chat & Orchestrator Harness Overhaul, Flight Recorder Observability & Multi-Model Empirical Proof  
**Workstream:** `live-chat-orchestrator-vetting-v136`  
**Phase Range:** `774–779` (`6` phases, `22` requirements)  
**Base:** `212705d23` (`feat/v13.5-axis-attention-oversight-gui`, stacked on `origin/main` `ea99a1be3`)

## `v13.6` Requirements

### Flight Recorder Observability & Hard `$8.00` Spend Circuit Breaker (`Phase 774`)

- [x] **OBS-01**: `crates/vox-llm-egress/src/spend_guard.rs` enforces a process- and multi-process-safe `LiveSpendLedger` reading `VOX_LIVE_SPEND_CAP_USD` and `VOX_LIVE_SPEND_LEDGER_PATH`, refusing non-loopback paid calls with HTTP `402 LIVE_SPEND_CAP_EXCEEDED` once cumulative USD reaches cap while never blocking loopback/`:free` calls.
- [x] **OBS-02**: `chat_once`, `stream_once`, `stream_events_once`, and `stream_measured_once` invoke `check_spend_cap_before_call` and record `LiveSpendEntry` (extracting inline `usage.cost` / `usage.total_cost` or conservative fallback when omitted).
- [x] **OBS-03**: `HarnessTurnReceiptV1` (`schema: "vox.harness_turn_receipt.v1"`) records `surface`, `model_used`, `provider`, `selection_reason`, `oversight_level`, `mode`, `dry_run`, `active_skill`, `stage_ms`, `token_budget`, `tool_calls`, `pester_auto_replies`, and `repair_interventions` in `ContextStore` (`flight_recorder:{session_id}`) and appends JSONL to `VOX_FLIGHT_RECORDER_PATH` when set.
- [x] **OBS-04**: `vox_chat_message` attaches `data.flight_receipt` on every returned envelope so CLI, tests, and GUI inspect real timings, token budgets, cache-read counts, and tool traces without re-querying logs.

### Unified Full-Harness `vox chat` CLI, Prompt Fidelity, Modes & Ollama Discovery (`Phase 775`)

- [x] **CHAT-ENG-01**: `safety_pass` checks `"system:"` / `"assistant:"` only at non-fenced line starts so identifiers like `operating_system: mac` never false-reject; `message.rs` runs `canonicalize_prompt(&params.prompt, false, true)` **before** `@mention` expansion (no `"Objectives (treat as a single set...)"` shredding); `preamble_and_retrieval.rs` queries retrieval with raw `&params.prompt`.
- [x] **CHAT-ENG-02**: `params.mode` (`plan|act|verify`) and `params.dry_run` are actively enforced in `agent_loop`: `plan` and `dry_run: true` force read-only mode (stripping mutating tools and rejecting mutating calls with `DRY_RUN_OR_PLAN_MODE_READ_ONLY`), and `verify` injects `[VERIFY MODE CONTRACT]`.
- [x] **CHAT-ENG-03**: `OllamaCatalog` parses `/api/show` `model_info["*.context_length"]`, `capabilities`, and `template` to populate `supports_tool_use`/`supports_reasoning`/`supports_vision`; `resolve.rs` resolves prefixed and explicit `ollama/<tag>` / OpenRouter `<vendor>/<model>` slugs as tool-capable `ModelSpec`s so they enter `run_agent_turn` instead of falling back to tool-less `call_llm`; `tier=local` / `auto-local` syncs live Ollama models when `VoxLocal` (`:11435`) is down.
- [x] **CHAT-ENG-04**: `vox chat` CLI defaults to full in-process `chat_message` harness mode (`--session`, `--workspace`, `--mode`, `--oversight`, `--skill`, `--dry-run`, `--json-receipt`, opt-in `--raw-llm`), wires `McpToolDispatcher` on its `Orchestrator`, and adds `vox chat trace <session_id> [--json]`.

### Per-Turn/Session Skills Isolation & `SKILL.md` Parity (`Phase 776`)

- [x] **SKILL-01**: `vox_skill_use` inside an agent turn scopes `active_skill_id` to the current turn (task-local scope with RAII cleanup) instead of mutating process-global `ServerState::active_skill_id` across unrelated sessions and subsequent turns.
- [x] **SKILL-02**: `vox_skill_use` is pinned in `agent_loop` `turn_ctx.pin_names` so every chat turn can activate Tier-2 skills; high-confidence lexical skill matches emit a concise `[MATCHING SKILL HINT]` without requiring `VOX_TURN_DECISION_PACKS=1`.
- [x] **SKILL-03**: `McpToolDispatcher::load_skill_body` loads real `SKILL.md` bodies from `SkillRegistry` for `AiTaskProcessor` tasks carrying `task.active_skill` (falling back to `GSD_FRAMEWORK_PROMPT` only when missing).

### Model-Window-Accurate Compaction & Live `vox_context_fetch` CAS Recall (`Phase 777`)

- [x] **CTX-01**: `resolve_session_compaction_config` honors per-session `gui.chat_posture.<session_id>` `compaction_strategy` and optional `VOX_COMPACTION_MAX_CONTEXT_TOKENS`; `try_agent_turn` re-compacts `prior_conversation` when the resolved model's `max_tokens` is smaller than the pre-routing budget.
- [x] **CTX-02**: Compacted `AnchoredSummary` / `SessionWorkingMemory` system turns embed `[ARCHIVED TURN HANDLES]` listing archived CAS `digest` (`blake3_short`) and `turn_id` handles for verbatim recovery.
- [x] **CTX-03**: Whenever `prior_conversation` contains compaction/CAS markers, `agent_loop` automatically pins `"vox_context_fetch"` into `turn_ctx.pin_names`.

### Structured Tool-Calling `AiTaskProcessor` & Chat <-> Task Handback (`Phase 778`)

- [x] **TASK-01**: `ToolDispatcher` gains defaulted `select_tool_defs`, `load_skill_body`, and `notify_session_task_completed` methods implemented on `McpToolDispatcher` (excluding `vox_chat_*`, `vox_submit_task`, and `vox_spawn_agent` to prevent runaway background fork bombs).
- [x] **TASK-02**: `AiTaskProcessor::process` executes a bounded structured tool-calling loop (`MAX_TASK_TOOL_ITERATIONS = 8`) via `vox_actor_runtime::llm::llm_chat` with cancellation polling, real `resp.tool_calls` (plus `@tool` / `<tool_call>` fallback), early completion exit, and real wire `prompt_tokens`/`completion_tokens`/`cost_usd` accumulation.
- [x] **TASK-03**: Completed background tasks persist `task_outcome:{session_id}:{task_id}` and push `[BACKGROUND TASK #<id> COMPLETED]` into `steered_prompts` so follow-up chat turns synthesize completed task results; `run_phase_stream` fallback executes all `@tool` lines per phase instead of `.find(...)`.

### Live Multi-Model Gauntlet (`Ollama` + `OpenRouter <= $8.00`) & Verbatim Proof (`Phase 779`)

- [x] **LIVE-VET-01**: Scenario A (`@file` + `#` attributes + `operating_system: mac` + read -> edit -> verify + `mode: "plan"` / `dry_run: true` write refusal) verified live against Ollama and OpenRouter models inside an isolated temp git workspace.
- [x] **LIVE-VET-02**: Scenario B (Tier-1 -> Tier-2 `vox_skill_use` activation, `SKILL.md` compliance, and zero cross-session tool poisoning) verified live.
- [x] **LIVE-VET-03**: Scenario C (10+ turn tight-window compaction, `compacted == true`, CAS archival, and live `vox_context_fetch` verbatim recovery) verified live.
- [x] **LIVE-VET-04**: Scenario D (`vox_submit_task` -> upgraded `AiTaskProcessor` structured tool calls -> anti-pester autonomy -> session handback) and Scenario E (compiled `vox chat --session` + `vox chat trace`) verified live with verbatim stdout/stderr captured.
- [x] **LIVE-VET-05**: Pre/post `https://openrouter.ai/api/v1/key` usage delta confirms spend `< $10.00` (and circuit breaker capped at `$8.00`), fresh-context `code-reviewer` closes all `Critical`/`Warning` findings (`0 open`), 5-crate `clippy -D warnings` exits `0`, and `DOUBT-RECONCILIATION.md` records full verbatim evidence matrix.

## Traceability

| Requirement | Phase | Status |
|---|---|---|
| `OBS-01..04` | Phase 774 | Verified |
| `CHAT-ENG-01..04` | Phase 775 | Verified |
| `SKILL-01..03` | Phase 776 | Verified |
| `CTX-01..03` | Phase 777 | Verified |
| `TASK-01..03` | Phase 778 | Verified |
| `LIVE-VET-01..05` | Phase 779 | Verified |
