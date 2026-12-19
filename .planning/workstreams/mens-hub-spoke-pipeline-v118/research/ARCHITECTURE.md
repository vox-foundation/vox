# Architecture: MENS Hub-and-Spoke Pipeline (`v11.8` / `mens-hub-spoke-pipeline-v118`)

**Scope:** Decoupled control-plane orchestration, data-plane Hub + Spoke model serving, and fail-closed evaluation/grammar handoff spine across existing workspace crates. Zero new workspace crates are introduced (`docs/src/architecture/where-things-live.md` and `docs/src/architecture/layers.toml` compliant).

```
+-----------------------------------------------------------------------------------+
| 1. CONTROL-PLANE HUB ("Kernel Mode")                                              |
|    vox-orchestrator::subagent_dispatch (max_chain_depth=1, fan-out <=7, Inline)   |
|    vox-orchestrator-mcp::{profiles, dispatch} (Rule-of-2, BLAKE3 pin, KV-shortlist|
|    + SchemaShield-Lite pre-call repair)                                           |
+-----------------------------------------+-----------------------------------------+
                                          | Typed Dispatch + JSON Receipts
                                          v
+-----------------------------------------------------------------------------------+
| 2. LEAF WORKERS ("User Mode") & TIER-1 NON-LORA ROUTING                           |
|    Prompt <150 lines | Tools: Edit/Write/`vox check` (no `Task`)                  |
|    Tier-1: embedder (Qwen3-Embedding-0.6B) + SelectionIntent (GLiNER2.5-Decide)   |
+-----------------------------------------+-----------------------------------------+
                                          | vox_actor_runtime::llm + Grammar IR
                                          v
+-----------------------------------------------------------------------------------+
| 3. DATA-PLANE HUB & CANONICAL SPOKES                                              |
|    Single frozen base per tier (Qwen3.5-0.8B .. Qwen3.8-27B) + --max-loras 4      |
|    Active: vox-lang, harness, vox-arch, oratio | Gated: ui-interop, predict(0.8B) |
|    Phase-2: vLLM v0.35.0 Activated LoRA (aLoRA) physical KV sharing               |
+-----------------------------------------+-----------------------------------------+
                                          | Paired Item Receipts + Policy Hash
                                          v
+-----------------------------------------------------------------------------------+
| 4. EVALUATION, LEDGER & SERVING HANDOFF SPINE                                     |
|    vox-eval::{relative_gate, attempt_ledger} + vox-populi::mens::gate_policy      |
|    contracts/mens/frozen-baselines/ + vox-grammar-export (XGrammar-2/Lark/Schema) |
+-----------------------------------------------------------------------------------+
```

---

## 1. Control-Plane Hub & Workers ("Kernel Mode / User Mode")

### 1.1 Flat Hub-and-Spoke Dispatch (`crates/vox-orchestrator/src/subagent_dispatch.rs`)

`DispatchRouter` (`crates/vox-orchestrator/src/subagent_dispatch.rs`) transitions from deep recursive spawning to a flat hub-and-spoke topology:

- **Chain-depth clamp:** Tighten `DispatchConfig::max_chain_depth` from `5` to `1`. Any request with `chain_depth >= 1` resolves immediately to `DispatchDecision::Reject` and emits `ChainDepthAlertEvent`.
- **Bounded fan-out:** Concurrent worker fan-out from the root hub (`chain_depth == 0`) is capped at `<= 7` active workers to bound file-lock contention and KV-cache thrashing.
- **Single-file `.vox` inline fast-path:** Cohesive full-stack `.vox` tasks (`@table` schema + `@server`/`@query`/`@mutation` functions + VUV v2 view in a single file) bypass subagent spawn overhead and route directly to `DispatchDecision::Inline` (matching `budget_exhausted || parent_lock_held` inline routing).

### 1.2 Kernel/User Tool Boundary Separation

| Plane | Role | Permitted Tool Surface | Removed / Forbidden | Output Contract |
| :--- | :--- | :--- | :--- | :--- |
| **Control-Plane Hub** ("Kernel Mode") | Lead planner, router, verifier | Planning, read, `rg`/search, `DispatchRouter`, receipt aggregation | `Edit` / `Write` removed during active worker fan-out | Dispatches scoped slices; validates typed worker receipts |
| **Leaf Workers** ("User Mode") | Bounded execution (`<150`-line system prompt) | `Edit`, `Write`, `vox check`, scoped read | `Task` / subagent spawn removed (`max_chain_depth = 1`) | Returns typed JSON receipts only (no raw transcript propagation) |

### 1.3 MCP Profile & Dispatch Security (`crates/vox-orchestrator-mcp/src/profiles.rs` & `dispatch.rs`)

`profiles.rs` (`guard_tool`) and `dispatch.rs` (`dispatch_tool_call` / `handle_tool_call_with_receipt`) enforce four runtime invariants on every `tools/list` advertisement and `tools/call` invocation:

1. **Meta Rule-of-2 Session Capability Intersection:** Sessions track three orthogonal capability tags — `UntrustedInput`, `PrivateWorkspaceOrClavis`, and `ExternalEgressOrMutation`. `guard_tool` rejects any session state or tool dispatch that would hold all three simultaneously.
2. **BLAKE3 Tool Metadata Pinning:** MCP `tools/list` payloads (names, descriptions, JSON schemas) are canonicalized and pinned by `BLAKE3` hash at session initialization; mid-session schema/description mutation invalidates the pin and fails closed before dispatch.
3. **KV-Cache-Preserving Tool Shortlisting:** Tool definitions injected into the local model prompt are partitioned into a fixed, position-stable **core prefix (`<= 6` tools)** followed by an **append-only dynamic tail (`<= 4` tools)** selected via Tier-1 semantic retrieval (`embedder`), preserving prefix KV cache hits across turns.
4. **SchemaShield-Lite Pre-Call Validation & 1-Shot Constrained Repair:** `dispatch.rs` validates incoming `serde_json::Value` tool arguments against the pinned tool schema before issuing `issue_dispatch_receipt` or executing the handler. On validation failure, it performs a single constrained repair pass (grammar/JSON-schema guided) rather than multi-turn free-form retries.

---

## 2. Data-Plane Hub & Canonical Spoke Roster

### 2.1 Resident Base Hub & Adapter Multiplexing

- **Single frozen base per hardware tier:** One base checkpoint from the active `qwen3_5_code` / `strong_code_default` ladder (`Qwen/Qwen3.5-0.8B`, `2B`, `4B`, `9B`, `Qwen/Qwen3.8-27B`, pinned by HF commit SHA in `mens/config/gpu-specs.yaml`) stays resident on local serving (`oMLX` at `http://127.0.0.1:8000/v1`, `PopuliMesh`, or `vox mens serve`).
- **Hot-swapped LoRA deltas:** Requests route either to the unadapted base (e.g., general reasoning/review) or to a promoted QLoRA spoke adapter with `--max-loras 4` resident slots.
- **1-GPU Mutual Exclusion:** Per `contracts/mens/spoke-scope-policy.v1.yaml`, Apple Silicon Metal permits one GPU training/serving residency at a time; preflight checks active serving residency before launching `vox-plugin-mens-candle-metal` / `vox-plugin-mens-candle-cuda` QLoRA jobs.

### 2.2 Canonical Spoke Roster Reconciliation

Reconciles `contracts/mens/spoke-scope-policy.v1.yaml`, `mens/config/hub-cards.yaml`, `mens/config/domain-profiles.yaml`, `contracts/mens/training-presets.v1.yaml`, `mens/config/gpu-specs.yaml`, and `v11.7` (`Phases 662–669`):

| Spoke ID | Tier / Disposition | Canonical Role & Scope | Eval Suite / Gate | Reconciliation Notes |
| :--- | :--- | :--- | :--- | :--- |
| **`vox-lang`** | `canonical_active` (LoRA) | `.vox` authoring, VUV v2 30-primitive UI, `@live`/`@cache`, error-to-fix DPO | `vuv_v2_bench` (`p <= 0.05`) | Primary trained spoke (`spoke:vox-lang`, `hub-cards.yaml` default) |
| **`harness`** | `canonical_active` (LoRA) | Unified multi-turn tool calling, `vox_apply_structured_edit`, `context_condense`, prompt-injection resistance, CV repair, plus `v11.7` Phases 667–668 shell/env & polyglot (`TS/Py/Go`) eval suites | `harness_v98_and_cv_repair` + shell & polyglot execution suites (`p <= 0.05`) | Absorbed `tool-selection` & `argument-generation`; consolidates shell/polyglot verification into one loop |
| **`vox-arch`** | `canonical_active` (LoRA) | Vox workspace Rust idioms (`vox-crypto`, Clavis `vox-secrets`, `vox-db`, `vox_actor_runtime::llm`, `layers.toml` DAG, Tauri 2, Candle-Metal) | `vox_arch_rust_bench` (`p <= 0.05`) | Absorbs legacy `rust` profile (`domain-profiles.yaml` / `hub-cards.yaml`); review stays on unadapted base |
| **`oratio`** | `canonical_active` (LoRA) | Speech-to-Vox ASR disfluency and spoken-punctuation normalization into `.vox` / CLI intents | `speech_to_code` (`p <= 0.05`) | Defined in `spoke-scope-policy.v1.yaml`; tracks `vox_oratio_*` MCP surface |
| **`ui-interop`** | `experimental_gated` (LoRA) | Post-cutoff drift bake-off (Svelte 5/6 runes, Tauri v2, Tailwind v4, `.mjs` ESM, TSX/Svelte-to-VUV v2) | `polyglot_ui_interop_bench` (`p <= 0.05`) | Ships only if Arm B beats compiler + unadapted base Arm A |
| **`predict`** | `experimental_gated` (`0.8B` LoRA) | Single `0.8B` adapter for `next_prompt`, `live_ghost`, and `reply_chips` (`abstain` below `p = 0.25`, `v11.7` Phases 664–666) | Relative gate + TTFT latency gate | Gated on local-first egress guarantee (`predict.cloud_fallback` off by default) & 3-attempt cap |
| **`embedder`** | Tier-1 non-LoRA | `Qwen/Qwen3-Embedding-0.6B` bi-encoder for tool/skill retrieval | Retrieval recall / latency | Wired in `domain-profiles.yaml` (`hub.embedder`) & `hub-cards.yaml`; never LoRA-tuned |
| **`SelectionIntent` router** | Tier-1 non-LoRA | Calibrated `SelectionIntent` field classifier (`GLiNER2.5-Decide` / encoder head, replacing `v11.7` Phase 669 `0.8B` LoRA plan) | Equal/lower cost vs heuristic + propensity logs | **Moved out of Tier-2 `0.8B` LoRA** to protect the 1-GPU Metal mutex and 2-slot KV cache from router/chat thrashing |
| `tool-selection`, `argument-generation` | `retired` | Former decomposed tool spokes | — | Merged into `harness` after Phase 573 bake-off (`38.9%` / `61.1%` vs `76.4%` mono `harness`) |
| `css`, `tailwind`, `sql`, `openapi`, `dockerfile`, `tauri-json`, `mermaid`, `visus-vlm` | `forbidden` (8 compiler-owned) | Deterministically emitted/checked by `vox-codegen`, `vox-sql`, `vox-codegen-ts`, `vox-deploy-codegen`, `vox-tauri-codegen`, `vox-diagram`, and `visus_review` | Blocked by `vox ci spoke-policy-guard` | Zero LoRA budget; compiler/WebIR/Stage-1 CV owns 100% of surface |

---

## 3. Evaluation, Ledger & Serving Handoff Spine

### 3.1 Honest Relative Gate & 3-Attempt Ledger

Grounded in `crates/vox-eval/` (extending `gate_state.rs` and `sequential_mcnemar.rs` with `relative_gate.rs` and `attempt_ledger.rs`) and `crates/vox-populi/src/mens/gate_policy.rs`:

- **Frozen Base Baselines (`contracts/mens/frozen-baselines/`):** Every spoke × size cell compares the candidate adapter against its own pinned base checkpoint on identical paired items (`D-2`). Any hash drift across policy, suite items, adapter SHA256, base pin, decode settings, or scorer commit transitions the receipt to `GateState::NeedsReGate`.
- **Tri-State Verdicts (`PASS | FAIL | INCONCLUSIVE`):** `relative_gate.rs` evaluates primary suites with exact paired McNemar + exact statistical power for the pre-registered effect size, guard suites with `paired_ni`, and small slices with Holm screening. Under-powered primary runs yield `INCONCLUSIVE`, never `PASS`.
- **Policy Linter (`gate_policy.rs`):** Resolves policies strictly from `mens/config/domain-profiles.yaml` + base pin (eliminating legacy `v99-` path heuristics and `0.0` / sub-base floors). Rejects `max_mcnemar_p >= 1.0`, sub-base floors, and any policy edited after judging a receipt.
- **3-Attempt Ledger (`attempt_ledger.rs`):** Caps each spoke × size cell at 3 completed, diagnosed attempts (`gate/bookkeeping`, `data`, `hyperparameters`, `capacity_limit`). Blocks a 4th attempt, any attempt after `capacity_limit`, or any retrain that does not alter the diagnosed root cause. Per **`D-1`**, `ReGateOnly` (re-evaluating an existing adapter) and `IncompleteCapped` (preflight-flagged truncated/capped runs) are logged for provenance without incrementing the 3-attempt counter.

### 3.2 Constrained Grammar & Schema Spine (`crates/vox-grammar-export/`)

| Module | Current State & Role | `v11.8` Serving Handoff Target |
| :--- | :--- | :--- |
| `x_grammar_2.rs` | Primary JSON-serialized PDA/Earley spec from `grammar_ir::Grammar` | Lower full `.vox` module and `--interp`/script IRs; allow unconstrained `<think>...</think>` prefix blocks before grammar lock-in |
| `lark.rs` | Python-native EBNF-like grammar covering `module`, `table`, `server_fn`, `query_fn`, `mutation_fn`, `v0_component`, `routes` | Sync full module/script IR lowering for bridge workers and structured validation |
| `json_schema.rs` | Draft-2020-12 AST/tool schema emitter | Emit **discriminator-first `": "` key ordering** (`kind` / action discriminant first) so constrained samplers resolve branch masks on token 1 |
| `gbnf.rs` | Legacy expression-only GBNF; **deprecated** in `lib.rs` (`CVE-2026-2069` ReDoS guard) | Retained strictly as migration error surface; all constrained decoding targets `XGrammar-2`, `Lark`, or discriminator-first `JsonSchema` |

### 3.3 Crate Placement & Layer Compliance

All `v11.8` components extend existing crates without adding workspace crates or violating `docs/src/architecture/layers.toml`:

- **L1 (`vox-grammar-export`):** Grammar IR lowering, `<think>`-tolerant boundaries, discriminator-first JSON schemas.
- **L2 (`vox-eval`):** `relative_gate.rs`, `attempt_ledger.rs`, `sequential_mcnemar.rs`, `gate_state.rs`.
- **L3 (`vox-orchestrator`, `vox-orchestrator-mcp`, `vox-populi`):** `subagent_dispatch.rs`, `profiles.rs` + `dispatch.rs`, `mens/gate_policy.rs`.

### 3.4 Phase-2 Serving Evolution: `vLLM v0.35.0` Activated LoRA (aLoRA)

Once `>= 2` canonical spokes promote through `relative_gate` (`PASS`) and `attempt_ledger`, Phase-2 serving upgrades multi-LoRA multiplexing (`--max-loras 4`) to **`vLLM v0.35.0` late-prompted Activated LoRA (aLoRA)**:

- **Physical KV-Cache Sharing:** The shared system/conversation/tool-prefix up to the invocation boundary $t_{\text{invoke}}$ is computed once under the unadapted frozen base model and physically shared across all spokes via **$t_{\text{invoke}}$ block-hash masking**.
- **Late Adapter Activation:** The spoke-specific LoRA delta activates strictly at token positions $t \ge t_{\text{invoke}}$, eliminating per-adapter prefix recomputation and eliminating KV-cache eviction thrash between `vox-lang`, `harness`, `vox-arch`, and `oratio`.
