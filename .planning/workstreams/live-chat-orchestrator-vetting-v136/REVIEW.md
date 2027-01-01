# Code Review — `v13.5` + `v13.6` Shippable Stack (`ea99a1be3..ce469716c`)

- **Scope:** Full stack covering `v13.5` (Axis Attention Inbox, Live Oversight/Calibrator Loop, `REV-<task_id>` Review UX) and `v13.6` (Live End-to-End Chat & Orchestrator Harness Overhaul, Flight Recorder Observability, Multi-Model Empirical Proof).
- **Mode:** `/gsd-code-review --fix`
- **Reviewer:** Fresh-context `code-reviewer` subagent (`ea99a1be3..ce469716c`, 71 files, +5883 / -676)

## Contract & Repo Hygiene Checks

- Zero `Cargo.toml` / `Cargo.lock` changes and zero new crate edges.
- Zero new MCP tool names added to `contracts/operations/catalog.v1.yaml`; `contracts/gui/turn-event-kinds.v1.json` has one additive entry (`pester_auto_steered`).
- Zero banned crypto imports, zero retired symbols, zero hardcoded vendor URLs, zero personal filesystem paths in tracked source/docs.

## Fixed Findings

### Critical
1. **`crates/vox-orchestrator/src/runtime.rs` — Structured task loop anti-pester gate bypass**
   - Replaced bare `!matches!(classify_pester_reply(...), NotPestering)` with the shared `evaluate_pester_gate` path so `PesterKind::HighRiskConfirmation` and `Strict`/`Cautious` oversight policies escalate instead of auto-continuing, and recorded `AttentionEvent` + `FeedbackKind::Clarification` (`Withheld`).
2. **`crates/vox-gui/ui/src/components/surfaces/Approvals/ApprovalsInspectorPane.tsx` & `NeedsYouSurface.tsx` — Bulk-approve default-allow risk classification**
   - Flipped `classifyApprovalRisk` to fail safe: only explicitly read-only prefixes match `read_only`, and unknown/mutating/external tools default to `writes_files`.
   - Changed floor guard check in `NeedsYouSurface.tsx` from `!a.summary.startsWith('[floor:')` to `!a.summary.includes('[floor:')`.
3. **`crates/vox-cli-research/src/chat.rs` — Positive `--budget-usd` silently ignored on harness path**
   - Rejected positive `--budget-usd` explicitly with guidance to set `VOX_LIVE_SPEND_CAP_USD`, pass `--budget-usd 0` for free-tier only, or use `--raw-llm`.

### Warning
4. **`crates/vox-llm-egress/src/wire.rs` — `stream_events_once_with_timeouts` unrecorded drop/error spend**
   - Reused `StreamSpendGuard` and recorded spend/error entries on header timeout, send failure, 429, and non-2xx responses.
5. **`crates/vox-llm-egress/src/spend_guard.rs` — Fail-open corrupt ledger & incomplete error redaction**
   - Changed `sum_ledger_file` to return `Result<f64, String>` so existing unreadable/corrupt JSONL ledgers fail closed with HTTP 402 in `check_spend_cap_before_call`.
   - Extended `redact_spend_error` to scrub `Bearer `, `bearer `, `x-api-key`, `gsk_`, `xai-`, `?key=`, and `&key=`.
   - Added unit tests for `Bearer`/`?key=` redaction and corrupt-ledger fail-closed behavior.
6. **`crates/vox-orchestrator/src/runtime.rs` — Iteration-cap false `Ok`, cancel state leak, guard helper, override pricing**
   - Tracked `completed_with_final_answer`; hitting `MAX_TASK_TOOL_ITERATIONS` without a final answer now aborts and returns an error instead of synthesizing a completion message.
   - Called `abort_interrupted_task` before bailing on cancellation inside the structured tool batch and added cancellation check inside the legacy `@tool` loop.
   - Extracted shared `is_terminal_guard_rejection` helper covering `SYSTEM_INTERVENTION`, `SCOPE_VIOLATION`, `Rule of Two`, and `DRY_RUN_OR_PLAN_MODE_READ_ONLY`.
   - Scoped fallback `cost_usd` and `pricing_source` to `routed_matches_executed` so `task.model_override` never bills under an unrelated routed model's rate.
7. **`crates/vox-orchestrator/src/catalog.rs` — `ollama_family_supports_tools` embedding false positives & `/api/show` precedence**
   - Excluded embedding models (`embed`, `bge`, `nomic`, `mxbai`, `e5`) and treated non-empty `/api/show` `capabilities` arrays as authoritative.
   - Added `ollama_family_supports_tools_excludes_embedding_models` unit test.
8. **`crates/vox-orchestrator-mcp/src/llm_bridge/model_route_policy/resolve.rs` — Zeroed synthetic OpenRouter costs**
   - Assigned conservative non-zero fallback costs (`$0.005`/1k input, `$0.020`/1k output) to uncached non-`:free` synthetic OpenRouter specs.
9. **`crates/vox-orchestrator-mcp/src/chat_tools/chat/message/try_agent_turn.rs` — Re-compaction threshold & audit visibility**
   - Included `system_prompt_est_tokens` and `user_prompt_est_tokens` in the post-route re-compaction threshold and logged the updated audit metrics instead of silently discarding them.
10. **`crates/vox-orchestrator-mcp/src/compiler_tools.rs` — Unredacted edit-miss dump, unbounded `cargo check`, inline TOML comments**
    - Stripped inline `#` comments in `nearest_cargo_package_name`.
    - Blocked full-file dump on sensitive paths (`.env`, `.pem`, `.key`, `credential`, `secret`) and passed remaining snippets through `vox_redact::redact_owned`.
    - Wrapped `cargo check` in a 180s `tokio::time::timeout` so hangs revert cleanly via `ShadowWriteRevertGuard`.
11. **`crates/vox-orchestrator-mcp/src/chat_tools/chat/conversation.rs` — Unescaped `session_id` in system message JSON**
    - Serialized `session_id` with `serde_json::json!` instead of raw string interpolation.
12. **`crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop.rs` — Substring skill hints & trace redaction parity**
    - Switched `SKILL-02` matching to word boundaries to avoid false positives on common substrings.
    - Routed `tool_calls_trace` `result_preview` through `turn_events::redact_and_truncate_preview`.

## Deferred / Documented Residual Items

- **Resolved in follow-up deferral PR (`fix/v13.6-review-deferrals`):**
  - **Per-call latency & retrieval preamble tokens (`agent_loop.rs`, `batch_and_eval_gate.rs`, `message.rs`):** Added `dispatch_tool_calls_batch_timed` recording exact per-call `Instant::now()` elapsed ms (`0` ms for memo hits / blocked calls) and computed `retrieval_preamble_est_tokens` from `turn_user_prompt.len().saturating_sub(expanded_prompt.len()) / 4`.
  - **Dead `FeedbackStore::promote_withheld` API (`crates/vox-orchestrator/src/feedback/store.rs`):** Removed unused method (zero production or test callers).
  - **Read-only `vox chat trace` (`crates/vox-cli-research/src/chat.rs`):** Checked `<workspace>/.vox/cli-chat.db` before calling `build_cli_harness_state`, returning cleanly without creating `.vox/` or an empty DB; added `run_trace_subcmd_does_not_create_db_when_missing` unit test.
- **Documented residual (no blast-radius change):**
  - **IPC-auth boundary (`crates/vox-orchestrator-mcp/src/daemon_extra.rs`):** `DispatchRequest` already carries top-level `auth_token: Option<String>` (T0.2) enforced by `serve_listener_with_extra` before `try_handle`, and has 20+ struct-literal constructors across 8 crates. Left `DispatchRequest` unchanged rather than introducing a cross-crate breaking struct change.
  - **Pre-existing `conversation.rs` `blobs.iter().take(12)` cap & `skill_permissions.rs` `vox_context_fetch` allowlist bypass:** Intentional bounds/infrastructure behavior.
