# Phase 664: Local-First Prediction Engine - Research

**Researched:** 2026-12-11
**Domain:** Rust prediction engine over the existing model selector, LLM facade, `vox mens serve` streaming, MCP/Tauri surfaces, privacy and counts-only telemetry
**Confidence:** HIGH on what exists in the repo (read this session); MEDIUM on designs (not prototyped); LOW on every latency number (no TTFT measurement exists anywhere; Spike S1 produces the first)
**Worktree:** `/Users/brbrainerd/dev/vox-wt-v117` (read-only on source). All `[VERIFIED: path:lines]` tags mean the file was opened with Read this session.

## Summary

The engine is mostly assembly. The selector entry (`SelectionIntent`), the one LLM seam (`vox_actor_runtime::llm`), a streaming and cancelling local server (`vox mens serve`, commit 273e15da6), a redactor (`vox-redact`), a counts-only telemetry allowlist pattern (`research_trial.rs`), a frozen-baseline index (`vox_populi::mens::frozen_baselines`) and a bounded-call-with-fallback template (`compaction_condense.rs`) all exist. No new crate and no new crate edge is needed: `vox-orchestrator-mcp` already depends on `vox-redact`, `vox-populi`, `vox-actor-runtime` and `vox-telemetry`, and has `wiremock` as a dev-dependency [VERIFIED: crates/vox-orchestrator-mcp/Cargo.toml:89,99,105,108,180].

Seven findings change the plan and are not in the roadmap or milestone research:

1. **`prefer_local: true` is not local-only.** `select` falls through to the general scorer, which can return a cloud model, when no local candidate exists. The engine must call `decide` with `CandidateScope::LocalOnly` whenever cloud fallback is off, and additionally check the resolved `LlmConfig` is loopback. See Pitfall 1.
2. **Cancellation takes effect only after prefill, and a cancelled request still occupies the single worker.** The serve worker is one thread with a `sync_channel(8)` FIFO; the token-sink check happens at the first decoded token; the SSE task only notices a gone client when it next tries to send. Backend work is therefore required (Plan 664-04), not just "consume 273e15da6". See Pitfall 2.
3. **The base 0.8B model is not a registry candidate.** `MensCatalog` admits only `ServeablePassed` checkpoints [VERIFIED: crates/vox-orchestrator/src/catalog.rs:1887]. A `register_predict_local_candidate` (modelled on `register_harness_condense_candidate`) is needed, and it is the natural place to enforce "no offline result, not registered" (PRED-06).
4. **Adding a field to `SelectionIntent` breaks 9 struct-literal sites** that do not use `..` spread (list in section 1).
5. **`mens/runs/` is gitignored** [VERIFIED: .gitignore:218 `mens/runs/`], so the roadmap's "commit the S1 receipt under `mens/runs/`" cannot work. Use `contracts/reports/` (precedent: `contracts/reports/mens-prefix-kv-benchmark-v97.json`).
6. **Daemon RPC deadline is 195 s** [VERIFIED: crates/vox-orchestrator/src/orch_daemon/client.rs:14 `ORCH_CLIENT_READ_DEADLINE = D_195S`], and dropping the Tauri future does not cancel daemon-side work. A short per-tool deadline arm and a server-side latest-wins registry are both needed.
7. **The installed binaries cannot run S1 as they are.** `~/.cargo/bin/vox-ml-cli` is `0.6.0 (1b38cb15c)` from 2026-11-04 and the installed Metal plugin dylib is dated 2026-12-09, both before the streaming commit (2026-12-11 03:58) [VERIFIED: `git log` of 1b38cb15c; `ls -la` of the plugin dir]. S1 on this Mac needs a fresh build of `vox-ml-cli` and the Metal plugin at HEAD.

**Primary recommendation:** Build in this order, one plan at a time: S1 bench tool and receipt first (it decides engine sharing and the tier thresholds), then the selector change, then the privacy/route/config core with the egress tests written first, then the engine with server-side cancellation, then tier and telemetry, then the offline eval and kind gating, then the Tauri surface and contracts.

## Project Constraints (from CLAUDE.md / AGENTS.md)

- All LLM calls go through `vox_actor_runtime::llm` (`infer_with_retry`, `llm_chat`, `llm_stream`, `llm_embed`); no vendor hostname or SDK at the call site; detector `llm_provider_call` flags violations as Error [CITED: AGENTS.md "Model-Agnostic LLM Boundary"].
- Model selection lives in `vox-orchestrator::models::{registry,select,autonomic}`; MENS revisions compete on the same axes as cloud models. Never pin cloud model versions (memory: no-pinned-models).
- Secrets only through Clavis (`vox_secrets::resolve_secret`); the new cloud-fallback flag is a non-secret preference, not a secret.
- No new crate edges. `contracts/ci/crate-edges.allow.v1.json` exceptions are USER-AUTHORIZED-ONLY; never regenerate a baseline to admit an edge. Defactor policy: a helper under about 50 lines may be copied with `// vox:defactored-from <crate> <date>`.
- Test-first: every new `pub fn` in `crates/*/src/**` needs a `#[test]` in the same file (detector `skeleton/untested-pub-api`); mutation-prove security guards (break the guard, see the test fail, restore, with a before/after presence check).
- Glue is `.vox` (`vox run`), never new `.sh`/`.py`/`.ps1`. TypeScript only in TS repos. Do not hand-regenerate `*.generated.md`; `ssot-autoregen` does it.
- Hosted CI is the gate: locally run only `cargo check -p <crate>` and `cargo nextest run -p <crate> <filter>`; background every cargo command through the build broker (memory: never block on cargo; GSD lean verification). No full-suite, no `cargo clippy --workspace`.
- God-file limits: do not grow `select.rs` (1737 lines), `Loquela.tsx`, `check_run.rs`. Edits to `select.rs` must be minimal; new logic goes in sibling files.
- GUI changes need Playwright visual stepper specs (Phase 665 carries the UI; Phase 664 adds only Tauri commands and a mock entry).
- Research for Vox lives in the repo (`docs/src/architecture/`), not in IDE memory; this file is the GSD artifact.

<user_constraints>
## User Constraints (no 664-CONTEXT.md exists; taken verbatim from REQUIREMENTS.md and MILESTONE-CONTEXT.md)

### Locked Decisions
- **Prediction features** (MILESTONE-CONTEXT, user 2026-12-11): next-prompt suggestion (greyed guess of the user's next message after each turn, Tab accepts), live ghost-text while typing in chat, suggested reply chips when the agent asks a question. Code FIM in editors is out of scope this milestone.
- **Engine** (MILESTONE-CONTEXT): local-first with cloud fallback. "Local small model via the existing selector (`SelectionIntent::ide_autocomplete()` exists, `prefer_local: true`, but has no caller today); cheapest cloud tier only when no local model loads or latency exceeds budget." Superseded in naming by the roadmap decision below: the intent is `chat_predict()`, `ide_autocomplete()` stays reserved.
- **PRED-01..06** (REQUIREMENTS.md, quoted in full in the Phase Requirements table below).
- **ROADMAP 664 intent name:** "The intent is named `chat_predict()` (not `chat_prediction()`), with registry keys added through a generic `required_param`. `ide_autocomplete()` stays reserved for editor FIM."
- **Non-negotiable** (ROADMAP): "Prediction never sends text off the machine unless `predict.cloud_fallback` is on."
- **Constraints** (MILESTONE-CONTEXT): "Prediction must not send keystrokes off-machine unless the cloud fallback is enabled (privacy)." "All LLM calls go through `vox_actor_runtime::llm`." "Never pin cloud model versions."
- **Streaming is not planned work** (ROADMAP Roadmap Decisions): `vox mens serve` SSE streaming, disconnect cancellation and `/metrics` TTFT shipped in commit 273e15da6; Phase 664 only consumes it. (Research below shows the consumption needs small backend additions; these are cancellation hardening, not new streaming.)
- **One frozen prediction set family** shared by PRED-06 (this phase) and PSPK-01 (Phase 666).

### Claude's Discretion
- Everything not listed above: crate placement inside existing crates, plan split, tier thresholds (set by S1), offline metric (to be pre-registered), engine sharing (decided by S1).

### Deferred Ideas (OUT OF SCOPE)
- Editor fill-in-the-middle completion (`SelectionIntent::ide_autocomplete()` stays reserved for it).
- Online RL for prediction abstention; partial-accept keys; full Windows `cmd` CI matrix; Terminal-Bench / SWE-bench Multilingual as gates.
- Enter accepting a suggestion, auto-accepting chips, cloud prediction on by default, editing a gate policy after seeing receipts (REQUIREMENTS "Out of Scope").
- UI work (Phase 665): ghost primitives, composer wiring, toggles, badges, Playwright prediction specs.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description (verbatim from REQUIREMENTS.md) | Research Support |
|----|---------------------------------------------|------------------|
| PRED-01 | Axis requests predictions of kind `next_prompt`, `live_ghost` or `reply_chips` through `SelectionIntent::chat_predict()` and `vox_actor_runtime::llm`, exposed as MCP `vox_predict_complete` and a Tauri command. | Sections 1, 2, 3; Plans 664-02, 664-04, 664-07 |
| PRED-02 | Predictions run on a local model by default, at a latency tier (`local-live`, `local-turn-end` or `off`) chosen from a measured time-to-first-token self-benchmark. | Section 5; Plans 664-01, 664-05 |
| PRED-03 | Cloud fallback runs only when `predict.cloud_fallback` is on (default off, separate from chat cloud consent), sends only the redacted last turn, and never sends terminal or shell history or credential prompts; an egress test enforces this. | Sections 4, 8; Plan 664-03 |
| PRED-04 | A newer prediction request cancels the in-flight one in the UI and the backend, and repeated requests within a turn reuse a per-turn memo and the prefix cache. | Section 2; Plan 664-04 (UI half is Phase 665) |
| PRED-05 | Prediction telemetry records counts and latencies only (shown, accepted, dismissed), never text. | Section 6; Plan 664-05 |
| PRED-06 | Prediction quality is measured offline on a frozen set before any prediction kind is shown in the UI. | Section 7; Plan 664-06 |
</phase_requirements>

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Draft/last-turn capture, accept/dismiss gestures | Browser / Client (Axis webview) | - | Phase 665; Phase 664 only exposes the commands |
| Latest-wins request supersession | API / Backend (MCP handler in daemon) | Frontend Server (Tauri command drops its future) | The Tauri-to-daemon RPC does not propagate cancellation (calls.rs:56-103), so the daemon must own supersession |
| Model selection (local vs cloud, privacy scope) | API / Backend (`vox-orchestrator::models::select`) | - | AGENTS.md: selection lives in the registry/selector, driven by policy |
| LLM call, streaming, newline stop | API / Backend (`vox_actor_runtime::llm`) | Local inference server (`vox mens serve`) | The one LLM seam; serve owns decoding and cancellation |
| Redaction, context assembly, cloud gate | API / Backend | - | Must be enforced in the engine, not the UI (PITFALLS Pitfall 8) |
| TTFT self-benchmark and tier persistence | API / Backend (host-local state) | Local inference server (measured subject) | Per-host fact; not a tracked contract |
| Counts-only telemetry | API / Backend (`vox-telemetry`) | Frontend Server (Tauri `predict_report` command) | Structural allowlist in the sink |
| Offline quality set and per-kind result | Database / Storage (tracked contract files) | CLI (`vox mens` eval) | Reproducible, hash-bound, CI-visible |
| Kind enablement gate | API / Backend (engine fails closed) | Client (reads `predict_kind_status`) | A UI-only gate is bypassable; the engine refuses |

## Standard Stack

No new external packages. Everything below is in-repo or already in the workspace manifests.

### Core
| Component | Version / location | Purpose | Why standard |
|-----------|--------------------|---------|--------------|
| `vox_actor_runtime::llm::{llm_stream, llm_stream_measured, llm_chat}` | `crates/vox-actor-runtime/src/llm/` | The one LLM seam; `llm_stream_measured` already returns `ttft_ms` | AGENTS.md boundary; `llm_stream_measured` is documented as "One streamed completion measured end to end (time to first token, tokens/sec ...)" [VERIFIED: stream.rs:162-165] |
| `vox_orchestrator::models::select::{decide, ModelSelectionRequest, CandidateScope}` | `crates/vox-orchestrator/src/models/select.rs` | Selection with a hard local-only scope | `CandidateScope::{AllProviders, LocalOnly, CloudOnly}` [VERIFIED: select.rs:30-36] |
| `vox-redact` (`redact_with_count`, `contains_secret`) | `crates/vox-redact/src/lib.rs` | Redaction of the last turn | Already a dep of `vox-orchestrator-mcp` [VERIFIED: Cargo.toml:89]; conservative regex set (PEM, URL creds, email, API keys, tokens, IPv4, home paths) |
| `vox-llm-config` `LLM_CONFIG_KEYS` | `crates/vox-llm-config/src/keys.rs` | Home of the `VOX_PREDICT_CLOUD_FALLBACK` flat-TOML boolean | Same registry that holds `VOX_INFERENCE_PRIVACY` and `VOX_CLOUD_FALLBACK_POLICY` [VERIFIED: keys.rs:205-229] |
| `vox_populi::mens::frozen_baselines` | `crates/vox-populi/src/mens/frozen_baselines.rs` | `load_index`, `entry_for_pin`, `file_blake3`, `items_blake3` for hash-bound offline results | Phase 662 SSOT; already reachable from `vox-orchestrator-mcp` (vox-populi dep, Cargo.toml:108) |
| `vox-telemetry` allowlist validator pattern | `crates/vox-telemetry/src/research_trial.rs` | Structural counts-only guard | Precedent: rejects non-allowlisted keys and content keys before the row reaches the sink [VERIFIED: research_trial.rs:1-8, 169-206] |

### Supporting
| Component | Purpose | When to use |
|-----------|---------|-------------|
| `wiremock` (dev-dep of `vox-orchestrator-mcp`, Cargo.toml:180) | Egress test: a mock "cloud" server whose `received_requests()` must stay empty | PRED-03 egress tests |
| `compaction_condense.rs` shape (`condense_dropped_turns_with_caller`) | Injected `caller` closure for deterministic tests; `tokio::time::timeout`; deterministic fallback | The engine's testable core |
| `vox model bench` (`crates/vox-cli-research/src/model/bench/mod.rs`) | Existing p50/p95 TTFT aggregation (`nearest_rank`) and `model_benchmark_results` persistence | Reuse the nearest-rank helper pattern; do not reuse the DB table for the per-host tier |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Candle Metal via `vox mens serve` | oMLX (`omlx` provider at `127.0.0.1:8000/v1`, already a provider id) | Only if S1 shows candle Metal TTFT over budget [CITED: research/STACK.md:71,276] |
| Shared chat engine | Dedicated 0.8B predict `vox mens serve` on its own port | S1 decides; dedicated needs a second supervised serve (see Pitfall 3) |
| `bench_completion.rs` (`vox mens ... --url`) for TTFT | New TTFT bench on `llm_stream_measured` | `bench_completion` posts a FIM payload, ignores the response body and times the whole request; it cannot measure TTFT [VERIFIED: bench_completion.rs:9-36] |

**Installation:** none. **Version verification:** not applicable (no external packages).

## Package Legitimacy Audit

No external packages are installed in this phase. `wiremock` is already a workspace dev-dependency of `vox-orchestrator-mcp` (Cargo.toml:180). Packages removed [SLOP]: none. Packages flagged [SUS]: none. The `gsd_run query package-legitimacy check` seam was not invoked because there is nothing to check.

## Architecture Patterns

### System Architecture Diagram

```
Axis composer (Phase 665)
   │  invoke predict_complete {session_id, kind, draft, turn_id, seq}
   ▼
Tauri command  crates/vox-gui/src/commands/predict.rs        [class: daemon]
   │  BackendCalls::call_tool("vox_predict_complete", args)  ── short per-tool deadline (new arm in deadline_for_tool)
   ▼
daemon RPC (orch.tool_call)  ── no cancel propagation ──►  MCP handler  predict_tools.rs
                                                              │ 1. kind gate: offline result recorded? (fail closed)   [PRED-06]
                                                              │ 2. latest-wins registry: abort previous (session,kind) task [PRED-04]
                                                              │ 3. per-turn memo hit? return (no model call)             [PRED-04]
                                                              │ 4. tier gate: kind allowed on this host's tier?          [PRED-02]
                                                              │ 5. context = last turn only, raw text, envelopes stripped,
                                                              │    vox_redact; secret-looking => no call                  [PRED-03]
                                                              │ 6. route:  decide(chat_predict, scope = LocalOnly)
                                                              │            cloud only if VOX_PREDICT_CLOUD_FALLBACK AND not local_only privacy
                                                              │            AND kind != live_ghost
                                                              ▼
                                                    vox_actor_runtime::llm::llm_stream(cfg.telemetry_skip_interaction = true)
                                                              │  client-side: stop at "\n" or max_tokens, TTFT deadline via tokio::timeout
                                                              ▼
                                      local: vox mens serve  POST /v1/chat/completions stream:true  (SSE)
                                      cloud: same facade, provider chosen by registry (never a hostname in our code)
                                                              │ drop stream  ⇒  serve cancels at next token (stop_reason "cancelled")
                                                              ▼
                                      post-filter (empty, echo of draft, secret pattern, length cap) ─► {text, source, model_id, latency_ms}
   counts-only event {kind, source, tier, outcome, latency_ms}  ─► vox-telemetry allowlist sink            [PRED-05]
```

### Recommended Project Structure
```
crates/vox-orchestrator/src/models/select.rs                 # + chat_predict(), + required_param field (minimal diff)
crates/vox-orchestrator/src/models/select_tests.rs           # + chat_predict tests
crates/vox-orchestrator/src/models/registry/mens_spoke_routing.rs  # + "predict" key arm, + register_predict_local_candidate
crates/vox-orchestrator-mcp/src/predict_tools.rs             # MCP entry + params; thin
crates/vox-orchestrator-mcp/src/chat_tools/chat/predict.rs   # engine core (next to compaction_condense.rs)
crates/vox-orchestrator-mcp/src/chat_tools/chat/predict_route.rs     # PredictRoute / cloud grant / loopback check
crates/vox-orchestrator-mcp/src/chat_tools/chat/predict_context.rs   # last-turn extraction, envelope strip, redact
crates/vox-orchestrator-mcp/tests/predict_egress.rs          # wiremock egress + canary tests
crates/vox-telemetry/src/predict_events.rs                   # typed event + allowlist validator (mirror research_trial.rs)
crates/vox-llm-config/src/keys.rs                            # + VOX_PREDICT_CLOUD_FALLBACK
crates/vox-gui/src/commands/predict.rs                       # predict_complete, predict_report, predict_kind_status
contracts/mens/predict-offline.v1.json                       # per-kind offline result (tracked)
contracts/mens/predict-latency-tiers.v1.yaml                 # thresholds from S1 (tracked)
contracts/reports/mens-predict-ttft-s1.v1.json               # S1 receipt (tracked; NOT under mens/runs)
mens/data/predict_suites/{next_prompt,live_ghost,reply_chips}.v1.jsonl   # frozen set family (shared with PSPK-01)
```

### Pattern 1: Bounded model call with deterministic fallback (copy `compaction_condense.rs`)
**What:** select, privacy-check, map the `ModelSpec` to an `LlmConfig`, tight budget, call through the facade, fall back to "no suggestion" on any failure.
**Example (existing, verified):**
```rust
// Source: crates/vox-orchestrator-mcp/src/chat_tools/chat/compaction_condense.rs:44-62
let outcome = select::select(&SelectionIntent::context_condense(), &registry)?;
let local_only = vox_orchestrator::route_policy::inference_privacy_local_only_from_env();
if !vox_orchestrator::route_policy::privacy_allows_model_for_mode(&outcome.model_spec, local_only) { return None; }
let mut cfg = super::agent_loop::model_spec_to_llm_config(&outcome.model_spec)?;
cfg.temperature = Some(0.0);
cfg.max_tokens = Some(budget.max_output_tokens as u64);
cfg.timeout_ms = Some(budget.timeout_ms);
cfg.telemetry_task_category = Some("context_condense".to_string());
cfg.telemetry_skip_interaction = true;
```
Prediction differs in two ways: it must call `decide` with a scope (not `select`), and it must use `llm_stream` (not `llm_chat`) so that dropping the stream cancels GPU work.

### Pattern 2: Typed-route gate (structural cloud guard)
**What:** the only way to obtain a cloud `LlmConfig` is a `CloudGrant` value that exists only when the setting is on. Make the cloud branch unrepresentable without it.
**When:** PRED-03. Proposed skeleton (names are proposals, not verified symbols):
```rust
pub(crate) enum PredictRoute { Local(LlmConfig), Cloud(LlmConfig, CloudGrant) }
pub(crate) struct CloudGrant(()); // private ctor, only `CloudGrant::from_settings(...)`
```

### Anti-Patterns to Avoid
- **Reusing `ide_autocomplete()`**: it is `TaskCategory::CodeGen` and its FIM flag lives on the request, not the intent [VERIFIED: select.rs:1469-1477, 25].
- **Adding a fifth `caller_hint ==` string branch** to `score_for_intent`; generalize once [VERIFIED: select.rs:1705].
- **Calling `select::select` for prediction when cloud is off**: it does not constrain scope (Pitfall 1).
- **Using `llm_chat` for local prediction**: the non-streaming serve route has no token sink, so a dropped client does not stop generation (worker.rs:164-168 vs 157-163).
- **Growing god files** (`select.rs`, `Loquela.tsx`, `chat_turn.rs`). Put code in sibling files.
- **Hardcoding tier thresholds or counts in Rust**: house rule against hardcoded counts (AGENTS.md "No hardcoded CPU or job counts"); put S1-derived thresholds in a tracked contract file.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Secret/PII scrub of the last turn | New regex set | `vox_redact::redact_with_count` and `contains_secret` | Already a dep; conservative; versioned (`REDACTION_VERSION = "vox-redact-v2"`) |
| Local-vs-cloud privacy predicate | New provider list | `vox_orchestrator::route_policy::{is_loopback_local_provider, inference_privacy_local_only_from_env, privacy_allows_model_for_mode}` | `is_loopback_local_provider` is `Ollama | VoxLocal | OmlxLocal` and excludes `PopuliMesh` [VERIFIED: route_policy.rs:14-22] |
| TTFT measurement | Custom timer around HTTP | `llm_stream_measured` (`ttft_ms`, `first_token_ms`, `latency_ms`, `prompt_tokens`) | Already measures the first non-empty content delta [VERIFIED: stream.rs:213-221] |
| p50/p95 | New percentile code | The `nearest_rank` helper pattern in `vox model bench` | Same definition across the repo (`bench/mod.rs:145-193`) |
| Hash-bound result files | New hashing | `frozen_baselines::{file_blake3, items_blake3}` | Same hash discipline as the gate (GATE-05) |
| Structural no-text telemetry | Review-by-eye | An allowlist validator like `research_trial.rs` plus a typed event with no `String` field | Rejects unknown keys and bounds strings before the sink |
| Per-request cancel framework | New cancellation tokens through the facade | `tokio::select!` + `AbortHandle`/drop in the handler; stream drop closes the connection | `ActivityOptions` has no cancellation token [VERIFIED: activity.rs:42-55]; do not add one |
| Streaming/SSE | Anything | Shipped in 273e15da6 | Out of scope per roadmap |

**Key insight:** every hard part (selection scope, redaction, TTFT, hashing, allowlist sink) has an in-repo implementation. The new code is glue plus three small hardening changes in serve (queued-cancel, optional slot count) that S1 will justify.

## 1. SelectionIntent: `chat_predict()`, `required_param`, `ide_autocomplete()` reserved

**Where it lives.** `SelectionIntent` is at `crates/vox-orchestrator/src/models/select.rs:1353-1374`. Fields, verbatim [VERIFIED: select.rs:1355-1374]:
`pub task: TaskCategory`, `pub axes: SelectionAxes`, `pub complexity: u8`, `pub context_size_hint: Option<usize>`, `pub caller_hint: Option<&'static str>`, `pub prefer_local: bool`, `pub max_cost_usd_per_call: Option<f64>`, `pub cacheable_workload: bool`, `pub allow_free_in_performance_mode: bool`, `pub context_fill_ratio: Option<f32>`. The struct derives only `Debug, Clone` (no `PartialEq`), so tests must compare fields one by one.

**Reserved intent, must not change** [VERIFIED: select.rs:1467-1477]:
```rust
/// Pre-baked intent for IDE autocomplete / ghost-text (fastest tier).
pub fn ide_autocomplete() -> Self {
    Self {
        axes: SelectionAxes::FAST,
        complexity: 3,
        caller_hint: Some("ide-autocomplete"),
        prefer_local: true,
        ..Self::for_task(TaskCategory::CodeGen)
    }
}
```
**Template for the new constructor** (the `context_condense` intent) [VERIFIED: select.rs:1505-1516]: `axes: SelectionAxes::FAST, complexity: 3, caller_hint: Some("context_condense"), prefer_local: true, max_cost_usd_per_call: Some(0.01), ..Self::for_task(TaskCategory::Parsing)`.

**Proposed addition** (values marked `[ASSUMED]` are proposals):
```rust
/// Pre-baked intent for chat prediction: next prompt, live ghost text, reply chips.
#[must_use]
pub fn chat_predict() -> Self {
    Self {
        axes: SelectionAxes::FAST,
        complexity: 2,                       // [ASSUMED]
        caller_hint: Some("chat-predict"),   // from research/SUMMARY.md reconciliation
        prefer_local: true,
        max_cost_usd_per_call: Some(0.001),  // [ASSUMED]
        required_param: Some("predict"),     // new field
        ..Self::for_task(TaskCategory::Chat) // see note
    }
}
```
`TaskCategory::Chat` is used by the chat surface [VERIFIED: crates/vox-cli-research/src/chat.rs:501] but has no `ROUTING_TABLE` row; `route_for_category` falls back to `&ROUTING_TABLE[7]` described as "Default General" [VERIFIED: routing_table.rs:113-118], whose strength tag is `Logic` [VERIFIED: routing_table.rs:67-73]. That avoids the CodeGen bias, which is the requirement. Confirm `ROUTING_TABLE[7]` is the General row in the plan (the index is by position, not by name) [ASSUMED].

**The generic `required_param` mechanism.** Today the capability tag is a hard-coded string branch in `score_for_intent` [VERIFIED: select.rs:1705-1722]:
```rust
if intent.caller_hint == Some("context_condense") {
    let lower_id = m.id.to_ascii_lowercase();
    let lower_slug = m.canonical_slug.to_ascii_lowercase();
    if m.supported_parameters.iter().any(|p| p.eq_ignore_ascii_case("context_condense"))
        || lower_id.contains("condense") { s += 1.0; }
    else if lower_id.contains("harness") || lower_slug.contains("harness") { s += 0.4; }
    if m.strengths.contains(&crate::models::StrengthTag::LongContext) { s += 0.2; }
}
```
Plan: add `pub required_param: Option<&'static str>` to the struct, set it in `for_task` to `None` (select.rs:1379-1392) and in `context_condense()` to `Some("context_condense")`, and rewrite the block as: `if let Some(p) = intent.required_param { if supported_parameters matches p (case-insensitive) { s += 1.0 } else if intent.required_param == Some("context_condense") && (id/slug contains "condense"/"harness") {...legacy bonuses...} }`. Keep the condense-specific `harness` and `LongContext` bonuses behind `required_param == Some("context_condense")` so behaviour is byte-identical; do not generalize them. It is a soft score bonus (`+1.0`), not a hard filter, and it is applied only in `score_for_intent`, which is used by the `prefer_local` subset ranker [VERIFIED: select.rs:1147-1172]. That is exactly why the engine must also pass `CandidateScope::LocalOnly` and check the registry has a predict-capable local candidate.

**Struct-literal breakage (adding a field).** These sites build `SelectionIntent` without `..` spread and will fail to compile (found by `grep "context_fill_ratio: None"`, each is a full literal) [VERIFIED by grep this session]:
- `crates/vox-cli-research/src/chat.rs:516, 531, 546, 565, 584` (five literals, `SotaRoutingMode` arms; confirmed shape at 506-517)
- `crates/vox-orchestrator-mcp/src/models_tools.rs:81`
- `crates/vox-orchestrator-mcp/src/llm_bridge/model_route_policy/types.rs:75`
- `crates/vox-orchestrator/src/types/tasks.rs:1102`
- `crates/vox-orchestrator/src/registry_model_resolve.rs:75`
- `crates/vox-orchestrator/src/models/select.rs:1390` (`for_task` itself)
Adding `required_param: None` at each is mechanical. The other constructions found (`select_tests.rs`, `cv_flywheel.rs:695`) use `..SelectionIntent::for_task(...)` or field assignment and are unaffected [VERIFIED: select_tests.rs:292-295; cv_flywheel.rs:695-696]. Alternative with zero ripple: do not add a field and instead key off `caller_hint` through a small table (`fn required_param_for(hint) -> Option<&str>`); this contradicts the roadmap's "generic `required_param`" wording, so prefer the field.

**Registry key.** `register_calibrated_mens_adapter` maps string keys of `entry.per_spoke_scores` to strengths and `supported_parameters` [VERIFIED: mens_spoke_routing.rs:93-130 region]; the existing precedent arm is:
```rust
"context_condense" => {
    strengths.push(crate::models::generated::StrengthTag::Planning);
    strengths.push(crate::models::generated::StrengthTag::LongContext);
    supported_parameters.push("context_condense".to_string());
}
```
Add a `"predict"` arm that pushes `"predict"` to `supported_parameters` (and, per research/ARCHITECTURE.md, a `"router"` arm belongs to Phase 669, not here). Do not touch the closed `SpokeKind`/`OrganicSpokeKind` enums.

**Registering the base model (not in the roadmap, required).** `MensCatalog::refresh` skips everything but `ServeablePassed` [VERIFIED: catalog.rs:1887-1889] and emits specs with `supported_parameters: vec![]` [VERIFIED: catalog.rs:1938]. A bare Qwen3.5-0.8B base has no gate receipt, so `chat_predict` would find no local candidate. Add `ModelRegistry::register_predict_local_candidate(model_id, offline_result, latency_p50_ms)` modelled on `register_harness_condense_candidate` (mens_spoke_routing.rs:327-410: refuses unless the gate flag is `passed`, builds a `ModelSpec` with `provider_type: ProviderType::VoxLocal` and `supported_parameters: vec!["context_condense".to_string()]`). The predict variant refuses unless a recorded offline result exists for at least one kind (PRED-06) and sets `supported_parameters: vec!["predict".to_string()]`. Note that function hard-codes `p50_ttft_ms: Some(40)` in `BenchEvidence` (line 409); the predict variant must take the measured tier TTFT, never a literal.

**`ide_autocomplete()` stays reserved.** No code change. Tests: (a) a field-by-field snapshot test asserting `ide_autocomplete()` still equals `{axes FAST, complexity 3, caller_hint "ide-autocomplete", prefer_local true, task CodeGen, required_param None}`; (b) `chat_predict()` asserts `caller_hint == Some("chat-predict")`, `task != CodeGen`, `prefer_local`, `required_param == Some("predict")`, bounded `max_cost_usd_per_call`; (c) behavioural: registry with `generic_local` and a `predict`-tagged local model picks the tagged one (copy the shape of `context_condense_intent_prefers_local_condense_capable_model`, select_tests.rs:345-367, using `key_gate_spec`, select_tests.rs:612-634); (d) regression: the existing condense test still passes unchanged; (e) a test that `decide` with `CandidateScope::LocalOnly` and a registry containing only a cloud model returns `None` (the guard Pitfall 1 depends on; mutation-prove by flipping the scope to `AllProviders`).

## 2. The llm facade, a local mens-served model, SSE, cancellation, `/metrics`

**Facade surface** [VERIFIED: crates/vox-actor-runtime/src/llm/mod.rs:1-156]: `llm_chat`, `infer_with_retry`, `llm_embed`, `llm_stream`, `llm_stream_activity`, `llm_stream_events`, `llm_stream_events_activity`, `llm_stream_measured`, `execute_pre_first_token_cascade`. Types: `LlmChatMessage`, `LlmConfig`, `LlmResponse`. `LlmConfig` has no `lane` or `stop` field [VERIFIED: types.rs:53-100]; `telemetry_skip_interaction: bool` exists (line 99).

**How a local mens-served model is reached.**
- `ProviderType::VoxLocal` maps in the MCP chat loop to `provider: "voxlocal"` with `base_url = {vox_local_generate_base_url}/v1/chat/completions`, `api_key: None`, `timeout_ms: Some(D_180S)`, `telemetry_skip_interaction: true` [VERIFIED: crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/turn_events.rs:135-163]. That mapper is `pub(crate)` in `vox-orchestrator-mcp`, so the engine (same crate) can call it.
- Egress resolution for `"voxlocal" | "populi_local"` [VERIFIED: crates/vox-config/src/resolve_egress.rs:248-251]: `crate::inference::resolve_vox_local_base_url()` + `/v1/chat/completions`. Cold default is `http://127.0.0.1:11435` [VERIFIED: crates/vox-config/src/inference.rs:1450 test, `assert_eq!(resolve_vox_local_base_url(), "http://127.0.0.1:11435")`] and serve's default port is 11435 [VERIFIED: crates/vox-ml-cli/src/commands/ai/serve/mod.rs:496 `assert_eq!(cfg.port, 11435)`].
- Serve routes [VERIFIED: serve/mod.rs:228-237]: `/health`, `/ready`, `/v1/models`, `/metrics`, `/v1/generate`, `/generate`, `/v1/completions`, `/v1/chat/completions`, `/v1/embeddings`, `/v1/admin/shutdown`. `"stream": true` on `/v1/chat/completions` returns OpenAI-style SSE ending `data: [DONE]` (stream.rs:159-197, commit message of 273e15da6).
- Serve has no `stop` parameter [VERIFIED: grep of schema.rs found none]; the default lane is `Lane::Codegen` (direct answer, empty think block pre-filled) when no lane is sent [VERIFIED: stream.rs:121-129; vox-eval qwen_reasoning.rs:116-124], which is right for prediction. So: newline stop is client-side (drop the stream at the first `\n`) plus a small `max_tokens`.
- `llm_stream` ignores `timeout_ms` for SSE ("a whole-request deadline would sever SSE", stream.rs:48), so the engine must apply its own `tokio::time::timeout` to time to first token and to the whole call.
- `llm_stream` records a `ModelCall` telemetry event unless `telemetry_skip_interaction` is true (stream.rs:87-154). Set it true. That event carries model, provider and latency only, but PRED-05 wants the prediction counts in one structural place.

**Cancellation, as it exists** [VERIFIED: stream.rs:199-282; worker.rs:97-178; plugin inference.rs:1270-1330]:
1. A client disconnect drops the SSE response stream. The spawned task discovers it only when it next sends a piece (`ev_tx.send(...).is_err()`, stream.rs:247-250), sets `client_gone`, drops `tok_rx`, and the backend's sink returns `false` on the next token, giving `stop_reason = "cancelled"`; `metrics.record_generation` then counts `reason="cancelled"`. The shipped test `client_disconnect_stops_generation_and_is_counted_as_cancelled` proves this path (stream.rs:456-508).
2. The decode loop checks the sink only after the first sampled token (inference.rs:1280-1288), so **prefill (the dominant part of TTFT) is never interrupted**.
3. The worker thread is a single consumer of `std::sync::mpsc::sync_channel::<InferenceRequest>(8)` [VERIFIED: worker.rs:108] processing requests one at a time [VERIFIED: worker.rs:155-173]. A request whose client has already gone is still dequeued and prefilled; the loop never checks `tokens.is_closed()` before starting. In stream_tokens the task blocks on `tok_rx.recv()`, so a disconnect that happens before the first token is not noticed until that token exists.
4. Consequence: with the supersede pattern (type, cancel, retype) a burst of N live-ghost requests costs up to N prefills on the one worker, and a prediction can queue behind an entire chat generation.

**What to add (small, on the backend; this is the "cancel hook on backend")**:
- In `stream_tokens`, `select!` the token receive against `ev_tx.closed()` (so a gone client is seen before the first token), and in the worker loop skip a request whose `req.tokens` sender `is_closed()`, replying `Err("cancelled")` and recording a cancelled stop. Tests: a fake worker (the existing `streaming_state` helper, stream.rs:291) with a closed receiver must not start inference; `/metrics` shows `reason="cancelled"` incremented without a prefill. Mutation: remove the check, the test must fail.
- Optional, only if S1 shows thrash: a slot-count knob for `HybridPrefixCache` (Metal `new(max_slots)` exists, default 2, inference.rs:40-52; the CUDA plugin has its own hard 2-slot `Default` struct, inference.rs:65-76, and no knob). There is no env var for slot count today [VERIFIED: grep for `max_slots` found only the struct]. The prefix cache snapshots only the common prefix with the immediately previous prompt (aligned down to 64 tokens for linear-attention models, inference.rs:1204-1214), so chat and prediction prompts alternating on one engine will not hit each other unless the predict prompt is built as `chat prompt prefix + instruction suffix`.

**Client-side cancel (consume it):** dropping the `llm_stream` stream closes the connection. In the MCP handler, run the call inside a `tokio::spawn`ed task whose `AbortHandle` is stored in a per-`(session_id, kind)` map on `ServerState`; a newer request aborts the stored handle before starting. This is required because the Tauri→daemon call (`BackendCalls::call_tool`, calls.rs:56-103) is a TCP RPC with deadline `deadline_for_tool(tool)`; dropping the Tauri future does not cancel the daemon handler. Add an arm in `deadline_for_tool` [VERIFIED: calls.rs:38-44] for `"vox_predict_complete"` so a stuck call cannot hold the generic 195 s.

**`/metrics`** [VERIFIED: serve/metrics.rs:1-120]: sums and counts only (`ttft_ms_sum`, `ttft_ms_count`, `request_ms_*`, `stop_cancelled`, ...), no histogram (`// ponytail: no histograms; add buckets if p95/p99 latency is needed`). Server-side TTFT is "from request arrival to the first streamed piece" (`stream_tokens`, stream.rs:205,235,244). Consequences: (a) p95 cannot come from `/metrics`; the benchmark must keep its own samples via `llm_stream_measured`; (b) `/metrics` is a cross-check (mean TTFT) and the source for "cancelled stops" in the PRED-04 success criterion.

## 3. MCP registration for `vox_predict_complete` and the Tauri command

**MCP pattern (verified from `vox_skill_search` and `vox_local_model_status`).**
1. Add the operation to `contracts/operations/catalog.v1.yaml` with an `mcp:` block. Shape, verbatim from `model.local.status` [VERIFIED: catalog.v1.yaml:26484-26516]: `id`, `title`, `description`, `product_lane: ai`, `side_effect_class: read_only`, `mcp: {name: vox_local_model_status, http_read_role_eligible: false, exposure: public, requires: [model_registry]}`, `cli: {...}`. For a prediction tool use `side_effect_class: read_only` (the tool writes nothing durable besides counts-only telemetry) `[ASSUMED]` and decide `cli: null` vs a paired CLI op at plan time; the commit that paired `model.local.*` CLI and MCP ops was titled "pair model.local CLI/MCP ops" (104aa4e5b), so verify with `vox ci operations-verify` whether an MCP-only op is accepted [ASSUMED: unverified].
2. Regenerate the projections: `vox ci operations-sync --target all --write` writes `contracts/mcp/tool-registry.canonical.yaml`, `contracts/cli/command-registry.yaml` and `contracts/capability/capability-registry.yaml` (targets enumerated in `crates/vox-cli-ci/src/cmd_enums.rs:1625-1637`). Commit 81845855b is the model: it touched the catalog row, `capability-registry.yaml`, `command-registry.yaml`, `operations-catalog-inventory.v1.json` and `docs/src/reference/cli.md`, and left "the generated CLI surface page ... to the ssot-autoregen job" [VERIFIED: git show --stat 81845855b]. `docs/src/reference/mcp-tools.generated.md`, `contracts/capabilities/capability-index.v1.json` and `crates/vox-gui/ui/src/generated/capabilityIndex.generated.ts` are autoregen outputs (commit 104aa4e5b shows them regenerated together) [VERIFIED: git show --stat 104aa4e5b]; do not hand-edit them.
3. `TOOL_REGISTRY` is generated at build time by `crates/vox-mcp-registry/build.rs:88` from the YAML and re-exported [VERIFIED: vox-orchestrator-mcp/src/lib.rs:223]; there is no hand-edited list unless you also want the name in a convenience constant (`SKILL_TOOLS` in `crates/vox-mcp-registry/src/lib.rs:66-77` is such a list; a predict tool needs none).
4. Hand-written code: a dispatch arm and an input schema. For skills, the pattern is `dispatch_domains/mens_populi.rs:59` (`"vox_skill_search" => true` in the handles-list) plus `:184` (the call arm) and `input_schemas/mens_and_ops.rs:89` (`parse_obj(r#"{"type":"object","properties":{"query":{"type":"string"}},"required":["query"],"additionalProperties":true}"#)`). Put `vox_predict_complete` in `dispatch_domains/chat_session.rs` (chat-adjacent) with a schema in `input_schemas/chat_and_memory.rs`; use `additionalProperties:false` and `minLength:1` on ids (the schema test `registry_tools_have_input_schema_coverage`, input_schemas.rs:529-545, fails otherwise; `schema_min_length_at_least_one_when_present` at line 507 is a strictness helper).
5. VS Code extension: `apps/editor/vox-vscode/src/core/mcpToolRegistry.generated.ts` lists tools; the scientia handbook's checklist says run `pnpm run generate:mcp-registry` / `check:mcp-parity` [CITED: docs/src/reference/scientia-ssot-handbook.md "New MCP tool (T007)"].
6. Tool-count documentation: no hand-maintained exact count was found in `AGENTS.md`/`README.md`; counts in `docs/src/architecture/*.md` ("330 MCP tools", "247 tools") are stale prose, not gates. The reference page `docs/src/reference/mcp-tools.generated.md` is autoregen. [VERIFIED by `git grep` of "[0-9]{3} (MCP )?tools"; the absence of a gating count is an absence, so tag: ASSUMED that no CI gate pins a numeric total; verify by running `vox ci operations-verify` and `vox ci command-compliance` in the plan.]

**Tauri pattern (Phase 663's `mens_cell_scorecard`).** Commit 5b0061069 touched exactly five files [VERIFIED: git show --stat 5b0061069]: new `crates/vox-gui/src/commands/mens_cell_scorecard.rs`, `commands/mod.rs` (+`pub mod mens_cell_scorecard;`), `main.rs` (+1 line in `generate_handler!`, main.rs:307), `mens_run_reports.rs` (one visibility word), and `crates/vox-orchestrator/src/catalog.rs` (+4 lines: `pub use vox_populi::mens::cell_scorecard::{Attempts, CellRow, CellScorecard, DiagnosisView, cell_scorecard, cell_scorecard_with,...}` at catalog.rs:1167). The re-export "beside gate_flag" is what avoids a `vox-gui -> vox-populi` crate edge: `vox-gui` imports `vox_orchestrator::catalog::{CellScorecard, cell_scorecard}` [VERIFIED: mens_cell_scorecard.rs:7]. Apply the same trick for anything the Tauri side needs from `vox-populi` (e.g. the per-kind offline status reader): add a `pub use` in `vox-orchestrator/src/catalog.rs`, never a new dependency in `crates/vox-gui/Cargo.toml`.

For a daemon-class command (the prediction call must reach the daemon where the model registry and `ServerState` live), copy `crates/vox-gui/src/commands/hopper.rs`: `use crate::remote::calls::{BackendCalls, api_data, tool_data};`, generic `_impl<B: BackendCalls>` functions for unit tests with a fake backend (calls.rs:262 has the test fake), and a thin `#[tauri::command]` wrapper. The command registers in `generate_handler!` (main.rs near line 307) and needs a row in `contracts/gui/command-backends.v1.yaml`. The row format [VERIFIED: command-backends.v1.yaml:44-50] is `- { module: hopper, class: daemon, surfaces: [dashboard, gamify, needs-you, tasks], notes: "..." }`; the surface names must be view keys in `contracts/gui/surface-registry.v1.yaml` (`chat` is used by `module: mic`).

**Pre-existing gap to fix in the same plan:** `crates/vox-gui/src/commands/mens_cell_scorecard.rs` has no row in `contracts/gui/command-backends.v1.yaml` (checked by comparing `ls crates/vox-gui/src/commands` against the yaml `module:` entries; also `git grep mens_cell_scorecard -- contracts` returns nothing). `crates/vox-cli-ci/src/gui_command_backends.rs:73-79` fails with "`{module}`: ... is not classified in ..." and it runs inside `gui-catalog-parity` (crates/vox-cli/src/commands/ci/gui_catalog_parity.rs:228). So `vox ci gui-catalog-parity` is probably red on this branch today. Add `- { module: mens_cell_scorecard, class: host, surfaces: [mens] }` alongside the new `predict` row, and verify with the gate. [Probable, not run: it needs a cargo build.]

**Tauri state for client-side latest-wins** (`PredictState` in `.manage(...)` next to `MensServeState`, main.rs:82-101): optional. The daemon-side registry is the source of truth; the Tauri layer only needs to drop its own future when a newer call arrives, which `tokio::select!` over a `watch`/`Notify` does.

**Telemetry command:** `predict_report` (host class, surfaces `[chat]`) takes `{kind, outcome, source, tier, latency_ms}` and calls `vox_telemetry::record_event!`. `vox-gui` already depends on `vox-telemetry` and `vox-actor-runtime` [VERIFIED: crates/vox-gui/Cargo.toml:34,44].

## 4. Config, cloud consent, redaction, structural exclusion of terminal/shell/credentials

**Existing chat-side cloud controls (what `predict.cloud_fallback` must stay separate from).**
- `VOX_CLOUD_FALLBACK_POLICY`, enum `auto | free_cloud_first | ask_before_cloud | never`, **default `auto`** [VERIFIED: crates/vox-llm-config/src/keys.rs:217-228; vox-config/src/inference.rs:517-520]. Default-allows-cloud for chat; prediction must never read it.
- `VOX_INFERENCE_PRIVACY`, enum `any | mesh_only | local_only`, default `any` [VERIFIED: keys.rs:205-216], read as `inference_privacy_local_only_from_env()`. Use as an additional hard-off: prediction goes cloud only if (`VOX_PREDICT_CLOUD_FALLBACK` is true) AND (privacy is not `local_only`).
- `execute_pre_first_token_cascade(.., cloud_fallback_policy, cloud_consent_granted, ..)` returns `cloud_consent_required` [VERIFIED: cascade.rs:85-95,177-184]. Do not use it for prediction: its consent model is the chat policy; the prediction route is explicit local-then-cloud code with its own typed grant.

**Where `predict.cloud_fallback` lives.** Add a key to `LLM_CONFIG_KEYS` using the `key!` macro (flat TOML, user preference) [VERIFIED: keys.rs:7-21, 178-185]:
```rust
key!(
    "VOX_PREDICT_CLOUD_FALLBACK",
    "false",
    Bool,
    ModelsAndEndpoints,
    "Cloud fallback for chat prediction",
    "Allow chat prediction to use a cloud model when no local model is usable; sends only the redacted last turn"
),
```
(Kind `Bool` and group `ModelsAndEndpoints` are existing variants: keys.rs:181-182 and lib.rs:46-51.) Read it with `vox_config::env_parse::resolve_config_bool("VOX_PREDICT_CLOUD_FALLBACK", false)` (the same helper `local_auto_load` uses, inference.rs:492-494). Add the key to the registered-keys test (keys.rs:~513-535 `local_lifecycle_and_privacy_keys_registered`). The roadmap's dotted name `predict.cloud_fallback` is the user-facing concept; the repository's key convention is an upper-snake env name for flat-TOML keys, with dotted/section names reserved for `VoxConfig`-tier fields (`vc_key!`, keys.rs:439+). Decision for the owner/planner: flat env-style key (recommended, one line, no struct change) vs a `[predict]` section on `VoxConfig` (more plumbing). [ASSUMED recommendation.] Gates to run after: `vox ci config-registry-parity`, `vox ci secret-env-guard` (not a secret, should be clean), and let `ssot-autoregen` rewrite `config-keys.generated.md`/`env-vars.generated.md`.

**Redaction of the last turn.** `vox_redact::redact_with_count(text) -> (String, usize)` and `contains_secret(text) -> bool` (PEM, URL credentials, API-key shapes, vendor tokens, JWTs) plus email, IPv4 and home-path elision [VERIFIED: crates/vox-redact/src/lib.rs:97-125]. It is documented as conservative: "unknown patterns are left as-is", so it does not remove names, customer data or free-text secrets (PITFALLS Pitfall 8). Therefore the policy: (1) redact; (2) if `contains_secret` is still true after redaction, or the redaction count is high, make no call at all; (3) cloud sends only the last user turn or last assistant turn (never the whole transcript); (4) local may use a longer tail but still goes through the same pipeline so local and cloud text are identical (one code path, one test).

**Structural exclusion of terminal/shell history and credential prompts.**
- *By type.* The MCP params struct has no field that can carry terminal content: `{session_id, kind, draft: Option<String>, turn_id, seq}`; the context is loaded server-side from the chat session as `(role, raw_text)` pairs with roles restricted to `user` and `assistant`. There is no `@term` expansion step in the prediction path: that expansion happens only in the chat message pipeline [VERIFIED: chat_tools/chat/message.rs:101-107 `expand_term_mentions`, 165-166 `attach_terminal_context`].
- *What `@term` injects.* A `<terminal_context>\n ... \n</terminal_context>` envelope of up to 32 KiB, with per-block `<terminal_block` tags [VERIFIED: term_mentions.rs:7-16]. Whether the stored user turn holds the raw prompt (`params.prompt`) or the expanded one is not established by this research; `expanded_prompt` is what is sent to the model (message.rs:208-215, 447, 493, 543) while `message.rs:839` passes `params.prompt` to a different consumer. **Plan task:** read the history-append site and write a canary test. Independently, the context builder must strip `<terminal_context>...</terminal_context>` and any `<terminal_block` fragment (reuse the breakout regex idea at term_mentions.rs:19-22) so exclusion does not depend on what is stored.
- *Credential prompts.* A terminal block model has `Block.credential_prompt` [CITED: research/PITFALLS.md:205, not re-opened here]. The engine never reads terminal blocks, so there is nothing to exclude; the structural guarantee is that no terminal text reaches the builder. Defence in depth: refuse prediction when the draft or last turn trips `contains_secret`. A separate Phase 665 UI concern is not predicting while a masked/credential field has focus.
- *Test (canary):* seed a session whose stored turn includes `<terminal_context>` with canary strings (`CANARY_TERM_8f3a`, a fake `sk-...` token, a `Password:` line, a home path). Assert the `LlmConfig`/messages handed to the injected caller contain none of the canaries, locally and on the cloud route. Mutation: skip the envelope strip, the test must fail.

## 5. TTFT self-benchmark: tiers, persistence, Spike S1

**What exists.** `crates/vox-ml-cli/src/commands/mens/bench_completion.rs` is 64 lines: posts a fixed FIM payload (`<|fim_prefix|>fn greet...`, `max_tokens: 10`), ignores the body, times the whole request, prints min/p50/p95/max against a 50 ms "target" [VERIFIED: bench_completion.rs:9-54]; the telemetry call is commented out (56-61). It is FIM-oriented and total-latency, so it is **not** reusable for TTFT. `vox model bench` already has TTFT collection through `llm_stream_measured` and `nearest_rank` p50/p95, persisted to `model_benchmark_results` rows (`p50_ttft_ms`, `p95_latency_ms`) that routing reads as measured evidence [VERIFIED: crates/vox-cli-research/src/model/bench/mod.rs:1-6, 103-105, 145-193, 435-447]. The per-call engine fields available from serve are `prefill_ms`, `decode_ms`, `prefill_tok_s`, `decode_tok_s`, `kv_prefix_cache_hit_tokens`, `stop_reason` [VERIFIED: plugin inference.rs:1075-1086], aggregated by `/metrics` as sums.

**Where the tier is computed and persisted.**
- Compute in the engine crate (a pure function `tier_from_samples(samples, thresholds) -> Tier` plus an async `run_self_benchmark(cfg) -> Samples` that calls `llm_stream_measured` N times against the selected local config with a synthetic 200-800 token chat tail). Pure function is unit-testable with the exact criterion: `local-live` iff p95 TTFT (or p50; see decisions) is at or below the live budget; a host above the budget never gets `local-live` (success criterion 2). Mutation proof: raise a sample above the budget, the tier must drop.
- Thresholds live in a tracked contract file `contracts/mens/predict-latency-tiers.v1.yaml` (values from S1), not literals in code. Initial proposals from research: live budget "first token <= 150 ms" and turn-end "<= ~1 s" [CITED: research/STACK.md:171-172,180; both LOW until S1].
- Persist per host in the user data directory, not in git and not in the DB table `model_benchmark_results`: `vox_config::paths::data_dir()` exists (used at vox-config/src/config/vox_config.rs:60), file e.g. `predict/tier.v1.json`, keyed by `{hardware id, model id, serve engine revision}`, with `measured_at` and a TTL. Content is counts and latencies only (p50, p95, n, tier). "Hardware id" has no existing helper (`grep` found only DB row types) [VERIFIED: only `rows_extended.rs:298` has a `hardware_id` field]; define it as `{os}-{arch}-{plugin id}` plus the chip string at plan time [ASSUMED].
- Never auto-load a model to benchmark: if no healthy local endpoint exists, the tier is `off` (or cloud-only if cloud fallback is on for the allowed kinds). The memory contract (PITFALLS Pitfall 9.4) says prediction must not evict the active chat/training model.

**Spike S1: what it needs and what runs here.**
Needs: (a) `vox-ml-cli` and the Metal plugin built from HEAD (streaming is revision 5 of the `MlBackend` ABI; the installed plugin dylib is from 2026-12-09 08:16 and the installed `vox-ml-cli` is `0.6.0 (1b38cb15c)`, both older than commit 273e15da6, and a plugin without streaming "defers to `run_inference`" and answers "as one chunk", so TTFT would equal total latency) [VERIFIED: plugin dir listing and commit message]; (b) a bench driver; (c) model weights; (d) sample prompts of 200-800 tokens.
Available on this Mac [VERIFIED by `ls`/`sysctl` this session]: Apple M5 Max, 128 GB; `Qwen/Qwen3.5-0.8B` weights in the HF cache (snapshot `2fc06364715b967f1860aea9cf38778875588b17`, `model.safetensors-00001-of-00001.safetensors` about 1.6 GB, tokenizer, config); the harness adapter `mens/runs/v99-harness-v2-0_8b/candle_qlora_adapter.safetensors` exists in the worktree (gitignored, read-only use); the Metal plugin is installed (needs rebuild). Also in the HF cache: 2B, 4B, 9B base models. So **S1's Metal arm is fully runnable here**: TTFT and p95 at 200/400/800-token tails; prefix-cache hit vs miss (use the request-level `"prefix_cache": false` field, inference.rs:1040-1042, and the `{"prefix_cache_clear": true}` control object, inference.rs:1004-1007); shared vs dedicated engine (two `vox mens serve` processes on different ports with `--port`; ports are config-driven, config.rs:25-26); 2 vs more slots (needs the small `max_slots` knob from section 2; Metal only, CUDA is a separate struct).
**Not runnable here:** CUDA (needs NVIDIA; this is the roadmap's optional user-only item). CPU: `select_mens_backend` names a `mens-candle-cpu` plugin [VERIFIED: backend_select.rs:21-22,47-66], but `ls crates` shows only `vox-plugin-mens-candle-{core,cuda,metal}`; on macOS the "cpu plugin" is the Metal plugin (`cpu_plugin = if is_macos { MENS_CANDLE_METAL }`, line 48-52) and the serve worker always requests `DeviceKind::Best` (worker.rs:112-115), so a forced-CPU measurement is not available through serve today. Treat CPU and CUDA as `unmeasured`, and let the tier logic degrade to `local-turn-end` or `off` for unmeasured backends rather than assume a number.
**Receipt location:** `contracts/reports/mens-predict-ttft-s1.v1.json` (tracked), not `mens/runs/` (gitignored, .gitignore:218). Schema it like `mens-prefix-kv-benchmark-v97.json` (fields: recorded_at, model, hardware, cold vs warm blocks with p50/p95, `total_prefix_cache_hit_tokens`).
**Driver:** a `vox mens predict-bench` subcommand (Rust, in `vox-ml-cli`, ops-catalog row + command-registry) built on `llm_stream_measured`, plus a `.vox` wrapper if orchestration is needed (no new `.py`/`.sh`).
Run builds through the build broker in the background (plain `cargo` on PATH); never foreground (memory: never block on cargo).

## 6. Telemetry: schema pattern and the counts-only guarantee

**Patterns that exist.**
1. `TelemetryEvent` enum, `#[serde(tag = "event_type")]`, `#[non_exhaustive]` [VERIFIED: crates/vox-telemetry/src/types.rs:273-276]; emitted with `vox_telemetry::record_event!` (used at select.rs:1640 and stream.rs:101).
2. The **taxonomy allowlist** for upload: `contracts/telemetry/collection-taxonomy.v1.json`: "All field types must be enum|int|bool|hash. No string/free types allowed"; `redact_event(category, flat)` returns `None` for unknown categories and drops unlisted keys and object/array values [VERIFIED: collection-taxonomy.v1.json header; vox-telemetry-otlp/src/redact.rs:73-118]. The closest category is `skill_activation` (a `bool accepted` plus enums).
3. The **local sink guard** `research_trial.rs`: an allowlist of keys per metric type; "anything else — including content such as queries, answers, URLs, titles, or snippets — is rejected before the row reaches `research_metrics`"; wired in `validate_research_metrics_row` at types.rs:254 [VERIFIED]. It has a test `allowlist_never_contains_content_keys` with a denylist of `query, answer, url, title, snippet, excerpt, prompt, response, text, content` (research_trial.rs:212-226).

**Design for PRED-05.** Mirror pattern 3 plus a typed event:
- A typed event `PredictEvent { kind: PredictKind, source: PredictSource, tier: PredictTier, outcome: PredictOutcome, latency_ms: u32 }` where every field is a `Copy` enum or integer; there is no `String`/`Option<String>` field, so text cannot be added without a compile change that is visible in review. Outcomes: `shown | accepted | dismissed | cancelled | refused_privacy | refused_gate | error`.
- An allowlist validator `validate_predict_row` (copy `research_trial.rs`) with allowed keys `{kind, source, tier, outcome, latency_ms, ttft_ms, count}` and the same content-key denylist test. Use a metric-type prefix `predict.` wired in beside the `research_trial` call at types.rs:254.
- Add a taxonomy category `prediction` to `contracts/telemetry/collection-taxonomy.v1.json` (enum/int/bool only) so that if remote upload is ever enabled (ADR-023, opt-in) the second-layer guard also applies. `upload_default: false`. Keep consistent with `docs/src/architecture/telemetry-trust-ssot.md` [CITED: AGENTS.md "Telemetry trust (SSOT)"; not re-opened].
- Registration chores: `contracts/telemetry/events.v1.yaml` entry and schema file if a new event id is added (`schema_path` pattern, events.v1.yaml:6-48), and the emit-site inventory CSV (`contracts/telemetry/emit-site-inventory.csv` columns `crate,file,line,event_type,category,fields_used,status`). Whether CI gates the CSV is not verified [ASSUMED]; run `vox ci` telemetry-related gates listed by `vox ci --help` at plan time.
- Accept-rate is gameable and counts alone hide harm (PITFALLS Pitfall 11): include `dismissed`, `cancelled` and `accepted` in the enum so shown/accept/dismiss rates and cancel rate are derivable; accept-then-edit distance is a bucketed integer if added later (still no text).
- `llm_stream` with `telemetry_skip_interaction = true` avoids a second record of the same call.

## 7. Offline quality measurement and the "no result, no enable" gate

**Existing patterns.** Frozen suites are tracked JSONL under `mens/data/<name>_suites/*.v1.jsonl` (e.g. `mens/data/harness_suites/` with five files, `mens/data/agent_episodes/episodes.v1.jsonl` 72 lines). A scorer produces a `vox_eval::suite_report::SuiteReport` whose items are binary [VERIFIED: crates/vox-eval/src/suite_report.rs:19-42: `SuiteItem {id, group, passed, reason}`; `SuiteReport {schema, suite, subject, n, passed, pass_rate, groups, items, decode, inputs, ...}`]. The runner is `vox mens eval-spoke` with a closed `SpokeEvalSuite` enum in `eval_spoke.rs:19-32` (12 suites; the file is 1632 lines, so add scorers in a sibling `eval_spoke_predict.rs` and one enum arm each, per research/ARCHITECTURE.md). Phase 662's index `contracts/mens/frozen-baselines.v1.json` records per base pin: `suites.<name> = {report, report_blake3, items[], items_blake3, scorer, n}` with decode settings `{max_tokens, temperature, seed, prefix_cache}` [VERIFIED: frozen-baselines.v1.json first 1800 bytes]; the reader is `vox_populi::mens::frozen_baselines` (`load_index`, `entry_for_pin`, `file_blake3`, `items_blake3`).

**Pre-registered metric.** There is no natural pass/fail for prediction. Pre-register a binary proxy per item before any scoring (research/STACK.md:199: normalized prefix match for at least k tokens, or chrF at least tau), write it as `SuiteItem.passed`, and group by kind. PSPK-01 (Phase 666) adds the session-hash split and the leakage check on the same set. For 664: report per-kind pass rate with n, and the trivial baselines (last-message echo, empty) next to the base model, so a number can be read against the floor.

**Where the per-kind result is recorded.** Two options:
- (A, recommended) a sibling tracked file `contracts/mens/predict-offline.v1.json`: `{schema, base_pin, decode, kinds: {next_prompt: {report, report_blake3, items, items_blake3, scorer, n, pass_rate, baselines{...}}, ...}}`, loaded with the same helpers. Rationale: Phase 662's gate machinery hashes entries of `frozen-baselines.v1.json` into receipts; adding `predict_*` suites there might alter `inputs` binding or `needs_re_gate` for harness receipts. Whether `bound_inputs` only hashes policy-named suites is not verified (frozen_baselines.rs:134-178 not read in full) [ASSUMED], so avoid the risk; fold into the main index at PSPK-01 if desired.
- (B) add `predict_next_prompt` etc. suites to the 0.8B entry of `frozen-baselines.v1.json`: one SSOT but touches a file the gate hashes.

**Enforcing "a kind with no offline result cannot be enabled" structurally.** Three layers, all server-side; the UI only reflects:
1. The engine's `kind_enabled(kind) -> Result<(), RefuseReason>` loads the file and verifies (a) the kind has an entry, (b) `report_blake3` matches the report on disk, (c) `items_blake3` matches the current items. Any miss returns `refused_gate` and no model call is made. This is "fail closed".
2. `register_predict_local_candidate` refuses when there is no recorded result for any kind (section 1), so `chat_predict` finds no local candidate.
3. `predict_kind_status` (Tauri) returns per-kind `{enabled: bool, reason, pass_rate, n}` from the same function; Phase 665's toggles are disabled when `enabled` is false.
Tests: delete a kind's entry, engine refuses, mutation-prove by removing the check; tamper with `report_blake3`, engine refuses; kind present, engine proceeds.

**Frozen-set data source (owner decision).** No conversation-pair data exists in tracked sets: `episodes.v1.jsonl` rows are single-turn tool requests (`user_request`, `offered_tools`, `expect`) [VERIFIED: head of file]; `condense_followup.v1.jsonl` has `dropped_turns` and a prior summary, not a (assistant turn, next user message) pair [VERIFIED: head]. Candidates for ground truth: (1) synthetic (assistant turn, plausible next user message) pairs authored from existing episodes and reviewed (no privacy risk, weaker realism); (2) redacted real sessions from `vox.trace_event.v1` logs (Phase 578; `vox-redact` stamps `REDACTION_VERSION` onto those rows, lib.rs:14-15) (realistic, needs a privacy and licensing review; PITFALLS and SUMMARY list "chat-turn sink unverified, licensing unreviewed" as an open gap). Recommendation: 664 ships (1) with a sealed tier (PITFALLS: dev / gate / sealed tiers from day one); Phase 666 adds (2) after review.

## 8. Egress test pattern

No dedicated "no-outbound-request" harness exists. Existing building blocks:
- `wiremock` `MockServer` + `Mock::given(...)` is used throughout `vox-actor-runtime` LLM tests (`llm/chat.rs:961-1060`, `llm/cascade.rs:868-1013`) and is a dev-dependency of `vox-orchestrator-mcp` [VERIFIED: Cargo.toml:180]. `vox-account/tests/encrypted_sync.rs` asserts a zero-request path for a disabled feature ("flush makes 0 HTTP requests") [VERIFIED: encrypted_sync.rs:10-40 header/comments].
- The engine's injected `caller` closure (pattern from `condense_dropped_turns_with_caller`, compaction_condense.rs:127-140) lets a test capture the `(Vec<LlmChatMessage>, LlmConfig)` handed to the facade without any network.

Recommended two-layer egress test (`crates/vox-orchestrator-mcp/tests/predict_egress.rs`):
1. **Zero-egress with cloud fallback off (default).** Registry contains only a cloud-typed model whose base URL points at a wiremock server (and a local model that is down). Run all three kinds; assert `server.received_requests().await.unwrap().is_empty()` and that the outcome is `no suggestion`, not an error. Add the process-wide `VOX_CLOUD_FALLBACK_POLICY=auto` and `VOX_INFERENCE_PRIVACY=any` to prove the chat settings do not leak into prediction. Mutation: change the scope to `AllProviders` or read the chat policy; the test must fail.
2. **Cloud on: payload-only-redacted.** Set `VOX_PREDICT_CLOUD_FALLBACK=true`, local down; the mock records the request body. Assert the body contains the redacted last turn and none of the canaries (terminal envelope text, a fake `sk-...` token, a `Password:` line, a home path, an `@term` token), and that `live_ghost` still sends nothing.
3. **Privacy override:** with fallback on and `VOX_INFERENCE_PRIVACY=local_only`, zero requests.
4. **Structural unit test (no network):** `PredictRoute::Cloud` is not constructible without `CloudGrant`; the local route's resolved `base_url` host must parse as loopback (`127.0.0.1`, `localhost`, `::1`), else refuse (this guards a misconfigured `OLLAMA_URL` or `VOX_LOCAL_ENDPOINT`, which accept LAN URLs: keys.rs:175-176 "Explicit loopback or LAN URL").
Playwright "0 bytes to non-local providers" assertion from PITFALLS Pitfall 8 point 3 belongs to Phase 665 (UI); 664's egress test is the Rust one.
Env mutation in tests uses the repo's serialization idiom (`#[file_serial]`, `unsafe { std::env::set_var }` with a restore, as in select_tests.rs:285-300, 636-637).

## Runtime State Inventory

Not a rename/refactor/migration phase. Omitted. (One note for the planner: the new per-host tier file and the offline result file are new state, not renamed state.)

## Common Pitfalls

### Pitfall 1: `prefer_local` is a preference, so "local-first" can silently become cloud
**What goes wrong:** the engine calls `select(&SelectionIntent::chat_predict(), &registry)`; with no local candidate, `decide_inner` falls to the general scorer and returns a cloud model; text leaves the machine with the setting off.
**Why:** `intent.prefer_local && let Some(local_out) = select_local_first_in_set(...)` is one branch of an if-else chain; otherwise the chain continues to Genius/ranked paths [VERIFIED: select.rs:665-671]. `CandidateScope` is the hard filter, applied at 209-211 and 265, 305, 632, 753 [VERIFIED lines].
**How to avoid:** cloud off means `ModelSelectionRequest::from_intent(chat_predict())` with `candidate_scope = CandidateScope::LocalOnly`; plus the loopback host check on the resolved `LlmConfig`; plus the typed `CloudGrant`. Cloud on means a second, explicit `CloudOnly` decision after the local attempt fails, with `latency_critical` and a cost-first axis, never an automatic cascade.
**Warning signs:** a prediction span whose provider is not `voxlocal`/`ollama`/`omlx`; any test registry with only cloud models that returns `Some`.

### Pitfall 2: Cancellation looks implemented and is not enough
See section 2. Cancel is honoured only after the first token; queued requests still run; one worker. **How to avoid:** `select!` on `ev_tx.closed()`, skip closed requests in the worker, supersede server-side, and measure cancelled-stop counts in `/metrics`.

### Pitfall 3: One engine, one slot budget, one port
`vox mens serve` loads exactly one model (`load_model(model_path)` once, worker.rs:141), `local_supervisor.rs` supervises a single child (`StagedServeState.running: Mutex<Option<RunningServe>>`, local_supervisor.rs:76-87) and `VOX_LOCAL_ENDPOINT` is a single endpoint. If chat runs a 4B adapter on that serve, "prediction on the local model" means a 4B and prefill competition with the chat generation. A dedicated 0.8B predict engine needs a second `vox mens serve` (own port, about 1.6 GB of weights resident) and its own endpoint setting (an `LlmConfig.base_url` override; `LlmConfig` already carries `base_url`). **S1 decides**; the plan must keep the endpoint a parameter so either choice works. Do not auto-start a second model process without the owner's say-so (memory/eviction contract).

### Pitfall 4: p95 from `/metrics` is impossible; bench `bench_completion` is the wrong tool
Use `llm_stream_measured` samples. Percentile with nearest-rank, n at least 20 per cell, and report n.

### Pitfall 5: TTFT is client-side plus server-side
Server TTFT (`/metrics`) starts at request arrival; client TTFT includes connection, JSON, SSE framing and the daemon RPC when called through MCP. The tier uses the end-to-end figure the user experiences (measure through the facade), and S1 reports both.

### Pitfall 6: Terminal text reaching the prompt
`@term` expansion appends up to 32 KiB of terminal output to the prompt that goes to the model. If stored turns include that expansion, a naive "last assistant/user turn" extraction ships it. Strip envelopes and test with canaries (section 4).

### Pitfall 7: Adding a field to a widely constructed struct
9 literal sites (section 1). Do it in the first commit of its plan, `cargo check -p vox-orchestrator -p vox-orchestrator-mcp -p vox-cli-research` in the background, before anything else builds on it.

### Pitfall 8: The S1 receipt in a gitignored directory
`mens/runs/` is ignored; use `contracts/reports/`.

### Pitfall 9: Tier measured once and trusted forever
Hardware load changes (training running, chat model resident). Tier file needs a TTL and re-measure on engine revision change; prediction also needs a runtime guard: if a live-ghost call exceeds the budget N times in a row, drop to `local-turn-end` for the session. Keep thresholds in the contract file.

### Pitfall 10: Gaming and misleading accept rates
Counts must include dismissed, cancelled and refused so accept rate has a denominator; do not gate anything on accept rate alone (PITFALLS Pitfall 11).

### Pitfall 11: `gui-catalog-parity` already red
Section 3: `mens_cell_scorecard` is unclassified. Fix it in the first Tauri-touching commit so 664 is not blamed.

### Pitfall 12: Hooks and `.generated` files
Do not hand-edit generated docs (AGENTS.md); regenerate registries with `operations-sync`; leave `mcp-tools.generated.md` and the capability index to `ssot-autoregen`.

## Code Examples

### Local-only decision, then stream with newline stop and TTFT deadline (proposed skeleton)
```rust
// Names marked (proposed) are not existing symbols. `decide`, `ModelSelectionRequest`,
// `CandidateScope::LocalOnly`, `with_latency_critical` are verified (select.rs:19-36, 87-92, 144).
let req = ModelSelectionRequest::from_intent(SelectionIntent::chat_predict())
    .with_latency_critical(true);
let req = ModelSelectionRequest { candidate_scope: CandidateScope::LocalOnly, ..req };
let decision = select::decide(&req, &registry)?;                    // None => no local model => no suggestion
let mut cfg = model_spec_to_llm_config(&decision.outcome.model_spec)?; // pub(crate), same crate
cfg.temperature = Some(0.0);
cfg.max_tokens = Some(budget.max_output_tokens as u64);           // (proposed) from the tiers contract
cfg.telemetry_skip_interaction = true;
// llm_stream ignores cfg.timeout_ms for SSE (stream.rs:48), so bound it yourself:
let stream = tokio::time::timeout(budget.ttft, llm_stream(messages, cfg)).await??;
// consume pieces; on first '\n' or max_tokens, drop(stream)  => serve cancels at next token
```

### Egress assertion (proposed)
```rust
// wiremock is a dev-dependency of vox-orchestrator-mcp (Cargo.toml:180).
let cloud = wiremock::MockServer::start().await;
// register a cloud-typed ModelSpec whose resolved base URL is cloud.uri(); local model absent
let out = predict_with_caller(/* cloud fallback off */).await;
assert!(out.is_none());
assert!(cloud.received_requests().await.unwrap().is_empty());
```

## State of the Art

| Old approach | Current approach | When | Impact |
|--------------|------------------|------|--------|
| `/v1/completions/stream` that "never sent anything" (removed 2026-09-11) | SSE token streaming with sink cancellation and `/metrics` | commit 273e15da6, 2026-12-11 | Streaming exists; hardening is queued-cancel only |
| Per-spoke string branches in `score_for_intent` | Generic `required_param` | this phase | One branch for all capability tags |
| Registry admission only for gate-passed checkpoints | Plus base-model candidate gated by offline result | this phase | Local base model usable for prediction without a spoke adapter |

**Deprecated/outdated:** the milestone text that names `SelectionIntent::ide_autocomplete()` as the prediction intent (superseded by the roadmap decision); the roadmap line "Commit the receipt under `mens/runs/`" (gitignored).

## Assumptions Log

| # | Claim | Section | Risk if wrong |
|---|-------|---------|---------------|
| A1 | `ROUTING_TABLE[7]` is the General row, so `TaskCategory::Chat` resolves to `Logic` strength | 1 | Wrong strength bias; pick `General` explicitly or add a table row |
| A2 | `complexity: 2`, `max_cost_usd_per_call: Some(0.001)` are reasonable values for `chat_predict()` | 1 | Cost filter excludes a cloud candidate or admits an expensive one; tune in tests |
| A3 | Flat key `VOX_PREDICT_CLOUD_FALLBACK` satisfies the roadmap's `predict.cloud_fallback` | 4 | Owner may want the dotted/section form; extra `VoxConfig` plumbing |
| A4 | An MCP-only operations-catalog row (`cli: null`) passes `vox ci operations-verify` | 3 | Must add a paired CLI op |
| A5 | `side_effect_class: read_only` is acceptable for a tool that emits counts-only telemetry | 3 | Catalog validator may require a different class |
| A6 | No CI gate pins a numeric MCP tool total | 3 | A count file needs updating; run the gates to find out |
| A7 | Stored chat history may hold the raw prompt or the `@term`-expanded prompt (not established) | 4 | Terminal text could reach prediction context if envelope strip is skipped; canary test closes it |
| A8 | Putting predict suites in `frozen-baselines.v1.json` could perturb gate receipt binding (not checked in `bound_inputs`) | 7 | Reason for recommending the sibling file; if unfounded, one SSOT is simpler |
| A9 | Tier thresholds (150 ms live, ~1 s turn-end) from research are starting points only | 5 | S1 replaces them |
| A10 | "Hardware id" = os-arch-plugin plus chip string | 5 | Receipts from different hosts collide or never match |
| A11 | `gui-catalog-parity` fails today because `mens_cell_scorecard` is unclassified | 3 | If a different allow path exists, no failure; low cost to check |
| A12 | Installed Metal plugin lacks streaming (inferred from dylib date 2026-12-09 vs commit 2026-12-11) | 5 | S1 could start without a rebuild; verify with one streamed request first |
| A13 | CUDA/CPU backends can only be treated as unmeasured on this host | 5 | Nothing; stated limitation |

## Open Questions

1. **Shared or dedicated engine?** What we know: serve is one model per process; prefix cache is 2 slots and per-engine; supervisor manages one child. Unclear: how much prefill contention and cache thrash cost on Metal for a 0.8B vs a chat model. Recommendation: S1 answers it; keep the predict endpoint a parameter; owner decides about a second resident process after S1 numbers (section "Decisions only the owner can make").
2. **Which percentile defines the live budget (p50 or p95)?** Research proposes p50 TTFT at most 150 ms; the roadmap says "measured TTFT exceeds the live budget". Recommendation: gate on p95 at or below the live budget (user-visible jank is a tail problem) and report both; owner confirms.
3. **Does the stored user turn include the `@term` expansion?** Unverified; handled by canary test and envelope strip.
4. **Is an MCP-only catalog op acceptable?** Verify with `vox ci operations-verify` early in Plan 664-07.
5. **What is the minimum offline score to enable a kind?** PRED-06 requires only a recorded result. Recommendation: record-only in 664 plus display the trivial-baseline comparison; an enable floor is an owner call.
6. **Frozen-set ground truth source** (synthetic vs redacted real sessions). Owner decision (below).

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Apple M5 Max, 128 GB | S1 Metal arm | yes | `machdep.cpu.brand_string` = Apple M5 Max | - |
| `Qwen/Qwen3.5-0.8B` base weights | S1, offline eval | yes | HF cache snapshot 2fc06364..., 1.6 GB safetensors | - |
| 2B, 4B, 9B base weights | S1 comparison (optional) | yes | HF cache dirs present | - |
| `mens/runs/v99-harness-v2-0_8b` adapter | adapter vs base TTFT (optional) | yes (gitignored) | `candle_qlora_adapter.safetensors` | base only |
| `vox`, `vox-ml-cli` binaries | S1 | installed but stale | `vox-ml-cli 0.6.0 (1b38cb15c)`, 2026-11-04 | build at HEAD via build broker (background) |
| Metal plugin | S1 | installed but stale | `libvox_plugin_mens_candle_metal.dylib` 2026-12-09 08:16 | rebuild at HEAD |
| NVIDIA/CUDA host | S1 CUDA arm | no | - | tier `unmeasured`; optional user-run S1 on the 4080-class box |
| CPU-only candle plugin | S1 CPU arm | no crate in tree (`mens-candle-cpu` id has no crate) | - | `unmeasured` |
| Running `vox mens serve` | S1 / live checks | not running (`curl 127.0.0.1:11435/health` returned nothing) | - | start on demand during S1 only |
| wiremock | egress tests | yes (dev-dep) | workspace | - |

**Missing with no fallback:** none blocking planning. **Missing with fallback:** CUDA and CPU measurements (leave unmeasured; never assume).

## Validation Architecture

(`workflow.nyquist_validation` is absent from `.planning/config.json`, so this section is included.)

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust: `cargo nextest` (profiles `ci`, `ci-gate`); UI: vitest + Playwright (Phase 665) |
| Config file | workspace `.config/nextest.toml` (not re-opened); no new framework |
| Quick run command | `cargo nextest run -p <crate> <filter>` (background, targeted, under the build broker) |
| Full suite command | none locally; hosted CI is the gate |

### Phase Requirements to Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| PRED-01 | `chat_predict()` fields; required_param picks predict-tagged local model; condense regression; `ide_autocomplete` unchanged | unit | `cargo nextest run -p vox-orchestrator chat_predict context_condense ide_autocomplete` | Wave 0 (add to `select_tests.rs`) |
| PRED-01 | Tool registered, schema non-empty, dispatch arm reachable | unit | `cargo nextest run -p vox-orchestrator-mcp registry_tools_have_input_schema_coverage predict` | schema test exists; predict tests Wave 0 |
| PRED-01 | Tauri wrapper over fake backend | unit | `cargo nextest run -p vox-gui predict` | Wave 0 |
| PRED-02 | `tier_from_samples` thresholds, never `local-live` above budget, unmeasured backend degrades | unit | `cargo nextest run -p vox-orchestrator-mcp tier` | Wave 0 |
| PRED-03 | Zero egress off; redacted-only on; privacy override; loopback check; canary absent | integration (wiremock) | `cargo nextest run -p vox-orchestrator-mcp --test predict_egress` | Wave 0 |
| PRED-04 | Newer request aborts older (server registry); memo hit makes no model call; serve skips a closed queued request; `/metrics` cancelled count | unit + serve test | `cargo nextest run -p vox-orchestrator-mcp predict_supersede` ; `cargo nextest run -p vox-ml-cli serve::stream` | serve test exists (stream.rs:456); new ones Wave 0 |
| PRED-05 | Allowlist rejects content keys; typed event has no string field; unknown key rejected | unit | `cargo nextest run -p vox-telemetry predict` | Wave 0 |
| PRED-06 | Kind without recorded result refused; tampered hash refused; registry refuses base candidate with no result | unit | `cargo nextest run -p vox-orchestrator-mcp kind_gate` ; `-p vox-orchestrator register_predict` | Wave 0 |
| PRED-06 | Offline run produces per-kind report on the frozen set | CLI e2e (background) | `vox mens eval-spoke --suite predict_next_prompt ...` | Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo check -p <crate>` (background) + the new tests only.
- **Per wave merge:** the targeted nextest filters above for touched crates.
- **Phase gate:** hosted CI green; local `vox ci operations-verify`, `vox ci gui-catalog-parity`, `vox ci config-registry-parity` for the contract changes (each may need a build; run in background).

### Wave 0 Gaps
- [ ] `select_tests.rs`: chat_predict suite (5 tests listed in section 1).
- [ ] `crates/vox-orchestrator-mcp/tests/predict_egress.rs`: egress and canary tests.
- [ ] Engine unit tests with an injected caller (supersede, memo, fallback, post-filter).
- [ ] `vox-telemetry` predict allowlist tests (copy `allowlist_never_contains_content_keys`).
- [ ] Serve tests: closed queued request skipped; `select!` on `ev_tx.closed()`.
- [ ] Mutation proofs (each with a before/after presence check): scope `LocalOnly` to `AllProviders`; skip envelope strip; drop the kind gate; drop the worker closed-check; allowlist add `text`.
- [ ] Fixtures for the frozen set (shared with PSPK-01, so name the directory `predict_suites`).

## Security Domain

`security_enforcement` is not set in config, so treated as enabled.

### Applicable ASVS Categories
| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no (no new auth) | existing daemon token on `orch.tool_call` |
| V3 Session Management | partly | per-`(session_id, kind)` supersession keyed by validated session id (`normalize_chat_session_id` pattern, history.rs:562) |
| V4 Access Control | yes | MCP `exposure` and `http_read_role_eligible: false`; the cloud route requires an explicit setting, not a request parameter (never take the cloud flag from tool args; same rule as `permission_mode`, dispatch.rs:34-39) |
| V5 Input Validation | yes | JSON schema with `additionalProperties:false`, `minLength:1`, enum `kind`, bounded `draft` length |
| V6 Cryptography | no | none introduced; hashes use `blake3` through `vox-populi` helpers (AGENTS crypto policy: call `vox-crypto`, do not import `blake3` directly outside it; reuse `frozen_baselines::file_blake3`) |
| V8 Data Protection | yes | redaction pipeline, no text in telemetry, loopback check, default-off cloud |

### Known Threat Patterns
| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Keystrokes or terminal output sent to a cloud model | Information disclosure | typed `CloudGrant`, `CandidateScope::LocalOnly`, loopback host check, envelope strip, `vox-redact`, egress tests with canaries |
| Cloud flag smuggled via tool args | Elevation of privilege | flag read only from settings in the engine; schema has no such field |
| Prompt injection via last turn into the suggestion (suggestion text inserted into composer) | Tampering | post-filter (length cap, no control characters, no newline), UI never auto-sends (Phase 665) |
| Local endpoint misconfigured to a LAN/remote host | Information disclosure | resolved `base_url` host must be loopback unless cloud grant is present; log refusal as `refused_privacy` count |
| Telemetry leaks text | Information disclosure | no `String` field in the event, allowlist validator, content-key denylist test |
| Resource exhaustion by rapid requests | Denial of service | supersede registry, memo, queued-cancel in serve, short deadline |
| Weights/receipt tampering | Tampering | blake3-bound offline result and S1 receipt |

## Sources

### Primary (HIGH confidence, read this session)
- `.planning/workstreams/axis-harness-spokes-autocomplete-v117/{ROADMAP,REQUIREMENTS,MILESTONE-CONTEXT}.md`; `research/{SUMMARY,ARCHITECTURE,STACK,PITFALLS}.md` (prediction sections)
- `crates/vox-orchestrator/src/models/select.rs` (intent struct, constructors, `decide_inner`, `score_for_intent`), `select_tests.rs`, `routing_table.rs`, `registry/mens_spoke_routing.rs`, `catalog.rs` (MensCatalog, re-export)
- `crates/vox-actor-runtime/src/llm/{mod,types,stream}.rs`, `activity.rs` (ActivityOptions)
- `crates/vox-config/src/resolve_egress.rs`, `inference.rs` (voxlocal resolution, 11435)
- `crates/vox-ml-cli/src/commands/ai/serve/{stream,worker,metrics,mod}.rs`; `commands/mens/bench_completion.rs`, `eval_spoke.rs`
- `crates/vox-plugin-mens-candle-metal/src/inference.rs`, `crates/vox-plugin-mens-candle-cuda/src/inference.rs` (prefix cache, cancel loop)
- `crates/vox-orchestrator-mcp/src/chat_tools/chat/{compaction_condense,term_mentions,message,history}.rs`, `agent_loop/turn_events.rs`, `local_supervisor.rs`, `dispatch_domains/mens_populi.rs`, `input_schemas*.rs`, `registry.rs`
- `crates/vox-gui/src/commands/{mens_cell_scorecard,hopper,mod}.rs`, `remote/calls.rs`, `main.rs`; `contracts/gui/command-backends.v1.yaml`; `crates/vox-cli-ci/src/gui_command_backends.rs`
- `crates/vox-redact/src/lib.rs`; `crates/vox-telemetry/src/{research_trial,types}.rs`; `crates/vox-telemetry-otlp/src/redact.rs`; `contracts/telemetry/{collection-taxonomy.v1.json,SCHEMA.md,events.v1.yaml}`
- `crates/vox-llm-config/src/{keys,lib}.rs`; `crates/vox-populi/src/mens/{frozen_baselines,tensor/backend_select}.rs`; `crates/vox-eval/src/suite_report.rs`, `qwen_reasoning.rs`
- `contracts/mens/frozen-baselines.v1.json`; `contracts/reports/mens-prefix-kv-benchmark-v97.json`; `contracts/operations/catalog.v1.yaml` (model.local.status), `contracts/mcp/tool-registry.canonical.yaml`
- git: `273e15da6` (streaming), `81845855b` (CLI registration), `104aa4e5b` (MCP/CLI pairing, regenerated artifacts), `5b0061069` (Tauri scorecard)
- Host facts: `sysctl`, `ls` of HF cache, plugin dir, `~/.cargo/bin`

### Secondary (MEDIUM)
- `research/PITFALLS.md` external-study citations (Copilot timing, accept-rate caveats), quoted second-hand, not re-fetched.

### Tertiary (LOW)
- Tier thresholds (150 ms, ~1 s) and Claude Code UX claims in `research/STACK.md`; no TTFT measurement exists until S1.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH, all in-repo, verified by Read.
- Architecture: MEDIUM-HIGH, designs follow existing patterns but are unprototyped.
- Pitfalls: HIGH for the code-level ones (1, 2, 3, 4, 7, 8, 11), MEDIUM for latency/UX ones.
- Latency numbers: LOW until S1.

**Research date:** 2026-12-11
**Valid until:** about 2026-12-25 (fast-moving: this branch changes daily; re-verify `select.rs` line numbers and the serve worker before planning)

---

## Proposed Plan Split (strictly sequential, one plan at a time)

Each plan is test-first, keeps local verification to `cargo check -p` and targeted nextest in the background, and ends with a commit. Plans are sized so no plan edits more than about 10 files.

| Plan | Title | Delivers | Needs before it | Depends on |
|------|-------|----------|-----------------|------------|
| 664-01 | Spike S1: TTFT bench tool and Metal receipt | `vox mens predict-bench` (Rust, on `llm_stream_measured`, nearest-rank p50/p95, prefix-cache hit vs miss, shared vs dedicated, slot count when the Metal knob exists); ops-catalog and command-registry rows; fresh build of `vox-ml-cli` and the Metal plugin at HEAD (background, build broker); run on this Mac; commit `contracts/reports/mens-predict-ttft-s1.v1.json`; draft `contracts/mens/predict-latency-tiers.v1.yaml` thresholds. Checkpoint: owner optionally runs the same on the NVIDIA box. | - | none |
| 664-02 | Selector: `chat_predict()` + `required_param` + registry key | The field and its 9 literal-site updates; `chat_predict()`; generalized `score_for_intent`; `"predict"` arm; `register_predict_local_candidate` (refuses without a recorded offline result; uses measured TTFT); tests (a)-(e) of section 1; mutation proof on scope. | 664-01 (engine-sharing decision may add `max_slots` knob here or in 04) | 664-01 |
| 664-03 | Privacy core: config key, route type, context builder, egress tests first | `VOX_PREDICT_CLOUD_FALLBACK` key + registered-keys test; `PredictRoute`/`CloudGrant`; loopback check; context builder (roles, envelope strip, `vox-redact`, secret refusal); `tests/predict_egress.rs` with canaries; mutation proofs; read-and-record whether stored turns hold the expanded prompt (A7). | 664-02 | 664-02 |
| 664-04 | Engine and MCP tool, with supersession and backend cancel | `predict_tools.rs` + `chat/predict.rs`: kind handling, prompts (suffix-after-chat-prefix layout), `llm_stream` with newline stop and TTFT deadline, per-turn memo, server-side latest-wins registry on `ServerState`, post-filter; serve changes (`select!` on `ev_tx.closed()`, skip closed queued requests, tests); ops-catalog row + `operations-sync --target all --write`; schema and dispatch arm; `deadline_for_tool` arm. | 664-03 | 664-03 |
| 664-05 | Latency tier and counts-only telemetry | `tier_from_samples` + self-benchmark runner + per-host tier file with TTL and runtime demotion; `PredictEvent` typed event + allowlist validator + taxonomy category + events/inventory entries; wire emit sites. | 664-04, tiers contract from 664-01 | 664-04 |
| 664-06 | Offline eval and kind gate | Frozen set directory `mens/data/predict_suites/` (dev/gate/sealed tiers; source per owner decision); `eval_spoke_predict.rs` scorers + enum arms; per-kind base-model run (background); `contracts/mens/predict-offline.v1.json` with hashes; `kind_enabled` fail-closed in the engine and in `register_predict_local_candidate`; tests incl. tamper and missing-entry. | 664-04, owner decision on data source and metric | 664-05 |
| 664-07 | Tauri surface and contracts | `commands/predict.rs` (`predict_complete`, `predict_report`, `predict_kind_status`), `mod.rs`, `main.rs`, `vox_orchestrator::catalog` re-export (no new edge), `command-backends.v1.yaml` rows for `predict` and the missing `mens_cell_scorecard`, `tauriMock.ts` entries for Phase 665 specs, `where-things-live.md` row, VS Code MCP registry regen, final gate sweep (`operations-verify`, `gui-catalog-parity`, `config-registry-parity`, `command-compliance`). | 664-06 | 664-06 |

Success-criterion coverage: SC1 (04, 07), SC2 (01, 05), SC3 (03), SC4 (04 plus 05 for counts), SC5 (06).

## Decisions only the owner can make

1. **Spend a second resident model process for prediction?** A dedicated 0.8B predict engine means another `vox mens serve` (about 1.6 GB of weights in unified memory, own port) next to the chat model. Decide after S1: shared engine (cheaper, prefix-cache thrash, predictions queue behind chat generation) vs dedicated (isolated, extra memory). Until then plans keep the endpoint a parameter.
2. **Frozen prediction set: data source and privacy.** Synthetic reviewed pairs (safe, less realistic) vs redacted real sessions from the trace log (realistic, needs a privacy and licensing review; also the sink is unverified). This is the set PSPK-01 inherits, so it is a milestone-level choice. Recommendation: synthetic sealed set in 664, reviewed real data in 666.
3. **Enable floor for a kind.** PRED-06 as written requires only a recorded offline result. Do you want a minimum score (for example "beats the last-message-echo baseline") before the UI may enable a kind, or record-only plus display? Recommendation: record-only in 664, floor decided with 666's pre-registered proxy.
4. **Live-budget definition.** Tier gate on p50 or p95 TTFT, and the numbers. Recommendation: p95 at or below the budget, numbers from S1, unmeasured backends never get `local-live`.
5. **Key naming.** Flat `VOX_PREDICT_CLOUD_FALLBACK` (recommended) vs a sectioned `predict.cloud_fallback` on `VoxConfig`.
6. **CUDA arm of S1.** Optional per the roadmap: run `vox mens predict-bench` on the NVIDIA machine once Plan 664-01 lands, otherwise CUDA stays `unmeasured` and never gets `local-live`.
7. **Cloud-on scope.** Confirm that, with `VOX_PREDICT_CLOUD_FALLBACK` on, cloud serves only `next_prompt` and `reply_chips` (UI-04 already says live ghost is local-only; confirming avoids a surprise).
