# Doubt Reconciliation & Empirical Proof — Milestone `v13.6`

**Workstream:** `live-chat-orchestrator-vetting-v136`  
**Branch:** `feat/v13.6-live-chat-orchestrator-harness` (stacked on `212705d23`)  
**OpenRouter Spend Cap:** `VOX_LIVE_SPEND_CAP_USD=8.00` (inside `$10.00` approved cap)  
**Ground-Truth OpenRouter Delta (`/api/v1/key`):** `208.722891225` → `209.02820096` = **`$0.305310 USD`** (`381` ledger entries summing `$0.268538 USD`; delta reflects partial/cancelled SSE streams prior to `StreamSpendGuard` fix and auxiliary metadata)

## 1. Real Production Bugs Exposed & Closed by Live Unmocked Execution

| # | Bug Found Live | Root Cause & File | Empirical Before → After |
|---|---|---|---|
| 1 | `vox chat` CLI bypassed the entire agent harness | `crates/vox-cli-research/src/chat.rs` ran single-shot `llm_chat` with `tools: None` and no session/compaction/skills | Before: tool-less single-shot prose. After: full in-process `ServerState::new_full_at` + `.vox/cli-chat.db` + `vox_chat_message` + `vox chat trace <session_id>` (verified live OpenRouter → Ollama cross-provider session). |
| 2 | `new_full_at` ignored `--workspace` dirs lacking `Cargo.toml`/`Vox.toml` | `vox_repository::find_project_manifest_root` fell back to `std::env::current_dir()` (`crates/vox-repository/src/resolve.rs:71`) | Caught by `server_state::tests::new_full_at_uses_explicit_workspace_root`. Fixed in `crates/vox-orchestrator-mcp/src/server_state.rs` by invoking `discover_repository_or_fallback(explicit_dir)` directly. |
| 3 | Implicit `ResearchMode::Deep` hijack + `$0.10` unrequested spend + 284 dead-model calls | `"tradeoff"` in `DEEP_CUES` (`research_intent.rs:76`) triggered `run_deep` on Scenario C Turn 2, discarding `model_override`, calling `anthropic/claude-fable-5.2` (`$0.100040`) and hammering dead `default-model`/`qwen/qwen3-coder-next-32b`/`:free` fallbacks until 300s `dispatch_timeout` | Before: Scenario C hung 300s×5 (`$0.2377` round 1). After: `allow_deep_turn_hijack` gates `run_deep` to explicit requests (`preamble_and_retrieval.rs`); Scenario C completed all 10 turns cleanly, compacted `18→10` msgs / `2432→1902` tok, fetched CAS digest `d52da22009247aba`, and recovered `CANARY-V136-PORT-9481-HEX-7F3A9C` verbatim (`$0.032698` for all of A+B+C round 2). |
| 4 | Decoy `start_line`/`end_line` schema + `--workspace` shadow check + non-transactional shadow write | `input_schemas/chat_and_memory.rs:173` exposed unused `start_line`/`end_line` causing `openai/gpt-4.1-mini` to skip reading; `compiler_tools.rs` ran `cargo check --workspace` against `state.repository.root` and did not revert on timeout/cancel | Fixed schema + `ws_root` resolution + `-p <nearest_pkg>` + `ShadowWriteRevertGuard` (`Drop` revert) + `kill_on_drop(true)` + path-traversal guard (`PATH_OUTSIDE_WORKSPACE`). After: `openai/gpt-4.1-mini` and `ollama/qwen3.8:27b` both passed `3/3` tests cleanly. |
| 5 | Trailing repair notes masked `success: false` & `flight_receipt.active_skill` missed mid-turn `vox_skill_use` | `tool_json_envelope_is_error` used strict `serde_json::from_str`; `flight_receipt.active_skill` read `params.skill` instead of end-of-turn `current_turn_active_skill()` | Switched to streaming `serde_json::Deserializer` (`server_state.rs`) and threaded end-of-turn `active_skill` (`agent_loop.rs` → `try_agent_turn.rs` → `message.rs`). After: `gauntlet-skill-a` recorded `active_skill="audit-checklist"`, `gauntlet-skill-b` recorded `null`. |
| 6 | Background `harness_issue_judge` cost & 180s local Ollama abort | `batch_and_eval_gate.rs:624` used `SelectionIntent::review()` (`QUALITY_FIRST`); `dispatch_timeout.rs` killed 27B–56B local thinking models at 180s | Switched judge to cost-capped `SelectionIntent::nli_classifier()`; added `LOCAL_MODEL_CHAT_TIMEOUT = 600s` for `ollama/`/`mens/`/`tier: "local"` in `timeout_for_chat_message_args`. After: `ollama/qwen3.8:27b` passed Scenario A (`plan` 395.8s read-only + `act` 159.1s, `3/3` tests, `$0.00`). |

## 2. Fresh-Context `code-reviewer` Reconciliation

All **6 `Critical`** findings and key **`Warning`** findings closed (`0 Critical open`):
- **Critical #1 (streaming spend bypass):** Added `StreamSpendGuard` `Drop` guard + SSE usage parsing in `stream_once_with_timeouts` + 429/non-2xx/timeout/stream-error recording in `wire.rs` and `measured.rs`.
- **Critical #2 (invalid/zero cap silently disabled):** `env_spend_cap_result()` fails closed with HTTP `402` on `0`, negative, or invalid non-empty `VOX_LIVE_SPEND_CAP_USD` (`spend_guard.rs` + unit test).
- **Critical #3 (unredacted previews):** Redacted `result_preview` via `vox_redact::redact_owned` (`agent_loop.rs`) and `error_preview` via `redact_spend_error` (`spend_guard.rs`).
- **Critical #4 (unclosed code fence bypass):** `prompt_canonical::safety_pass` only exempts lines inside properly closed matching backtick/tilde fences (`+` unit test).
- **Critical #5 (background skill global leak):** Wrapped `McpToolDispatcher::dispatch` in `with_turn_active_skill(None, ...)` (`autonomous_tool_dispatch.rs`).
- **Critical #6 (`apply_structured_edit` path traversal):** Rejects absolute paths, `..` components, and canonicalized escapes outside `ws_root` (`compiler_tools.rs`).
- **Warnings closed:** `kill_on_drop(true)` on shadow `cargo check`; empty skill id/name guard + `serde_json` escaping in `[MATCHING SKILL HINT]`; `tokio::sync::Mutex` around `record_turn_receipt_with_db`; `[ARCHIVED TURN HANDLES]` placed after leading `system` messages with recomputed `bpe_tokens_after`/`compression_ratio`; cumulative `dry_run_mode_blocks` counter; cancellation check inside `AiTaskProcessor` tool batch loop; honest `Fallback Task Guidance` label when `load_skill_body` returns `None`; explicit policy error when `!mcp_local_model_allowed`.

## 3. Empirical Live Verification Matrix

| Scenario | Surface / Model | Key Result | Tools / Diff Verified | Cost (USD) |
|---|---|---|---|---|
| **A (Round 1)** | `qwen/qwen3-coder` | `plan_unchanged=true`, `act_ok=true`, `tests_passed=true` | `vox_repo_query_file(72ms)` → `vox_apply_structured_edit(2730ms)` → `vox_run_tests(3153ms)` | `$0.00848` |
| **A (Round 1)** | `anthropic/claude-sonnet-4.6` | `plan_unchanged=true`, `act_ok=true`, `tests_passed=true` | `vox_repo_query_file(49ms)` → `vox_apply_structured_edit(1809ms)` → `vox_run_tests(2533ms)` | `$0.07097` |
| **A (Round 2)** | `openai/gpt-4.1-mini` | `plan_unchanged=true`, `act_ok=true`, `tests_passed=true` | `vox_repo_query_file(79ms)` → `vox_apply_structured_edit` (clean diff; 120s timeout motivated `ShadowWriteRevertGuard`) | `$0.00504` |
| **A (Post-Fix)** | `ollama/qwen3.8:27b` | `plan_unchanged=true`, `act_ok=true`, `tests_passed=true` | `vox_repo_query_text(47ms)` → `vox_repo_query_file(47ms)` → `vox_apply_structured_edit(2021ms)` → `vox_run_tests(3146ms)` (`3/3`, `70.7%` cache read) | `$0.00000` |
| **B (Skill)** | `openai/gpt-4.1-mini` | `marker_found=true`, `a_active_skill="audit-checklist"`, `b_active_skill=null`, `leaked_to_b=false` | `vox_skill_use(err)` → `vox_skill_use(ok,185ms)` → `vox_repo_query_file(ok,45ms)` → `vox_apply_structured_edit` blocked by **Meta Rule of Two** | `$0.00482` |
| **C (Compaction)** | `openai/gpt-4.1-mini` (10 turns, `2400` tok) | `compacted=true` (`18→10` msgs, `2432→1902` BPE, `3` memory facts), `ctx_fetch=true`, `recovered=true` | Turn 10 called `vox_context_fetch {"digest":"d52da22009247aba"}` (`86ms`), recovered `CANARY-V136-PORT-9481-HEX-7F3A9C` verbatim | `$0.01784` |
| **D (Task Cloud)** | `openai/gpt-4.1-mini` | `process_ok=true`, `tests_passed=true` (`3/3`), `steered_count=1` | `[BACKGROUND TASK #1 COMPLETED]` handback + clean diff | `$0.00999` |
| **D (Task Local)** | `ollama/qwen3.8:27b` | `process_ok=true`, `tests_passed=true` (`3/3`), `steered_count=1` | Idiomatic `.min(remaining)` diff + `[BACKGROUND TASK #1 COMPLETED]` handback | `$0.00000`* |
| **E (CLI Turn 1)** | `vox chat` / `openai/gpt-4.1-mini` | `3/3` tests, `pester_auto=1`, `ttft=109ms`, `total=36571ms` | `vox_repo_query_file` → `vox_validate_file` → `vox_apply_structured_edit` → `vox_run_tests` (`72%` cache read) | `$0.00635` |
| **E (CLI Turn 2)** | `vox chat` / `ollama/qwen3.8:27b` | Resumed `--session cli-live-e2e` `--mode verify`, cited `src/lib.rs:13-31` & `:34-38` | `vox_repo_query_file(73ms)` (`46%` cache read) | `$0.00000` |
| **E (CLI Trace)** | `vox chat trace cli-live-e2e` | Printed both receipts + all 5 tool-call trace lines verbatim | Persisted across processes in `.vox/cli-chat.db` | `$0.00000` |

*\*Scenario D Local ran zero paid task-loop turns; OpenRouter saw `$0.01737` from background auxiliary routing (`openrouter/auto`).*

## 4. Documented Non-Blocking Follow-Ups (Honest Disclosure)

- `vox chat` session subcommands (`sessions`, `history`, `fork`, `rewind`, `unrewind`, `posture`) still query `daemon_client()`, whereas `vox chat "..."` and `vox chat trace` use `<workspace>/.vox/cli-chat.db`.
- `vox chat --system` is prepended into `payload["prompt"]` rather than a dedicated system message field.
- `vox_validate_file` is a `.vox` parser; when a model calls it on `.rs` files (observed in Scenario D cloud and Scenario E Turn 1), it returns harmless `.vox` syntax errors.
- `contracts/orchestration/model-catalog.bootstrap.v1.json` still lists retired `qwen/qwen3-coder-next-32b`, and `FREE_FLOOR` contains `:free` slugs that returned 404/429 during round 1; refresh catalog SSOT in a dedicated follow-up.
- Multi-process `spend_guard` lacks an advisory OS file lock for simultaneous processes near the cap (single-process tests/CLI are serialized by `Mutex`).

## 5. Static Gates

- `vox-llm-egress` (`spend_guard`): `3 passed; 0 failed` (earlier full suite: `49/49` lib + `17/17` `wire_mock.rs`)
- `vox-actor-runtime` (`prompt_canonical`): `9 passed; 0 failed`
- `vox-orchestrator` (`catalog runtime compaction oversight attention`): `205 passed; 0 failed`
- `vox-orchestrator-mcp` (`flight_recorder autonomous_tool_dispatch skill_permissions skills_tools conversation agent_loop server_state preamble_and_retrieval dispatch_timeout shadow_write_guard`): all targeted suites green
- `vox-cli-research` (`chat`): `11 passed; 0 failed`
- 5-crate `cargo clippy --all-targets --locked -- -D warnings`: **exit `0` (`0` warnings)**
- `Cargo.toml`, `Cargo.lock`, `layers.toml`, `contracts/operations/catalog.v1.yaml`: **zero changes**
