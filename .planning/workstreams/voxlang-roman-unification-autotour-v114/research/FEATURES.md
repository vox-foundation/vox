# Milestone v11.4 Project Research — Features, Forensic Deduplication Map & Deep Capability Inventory

**Workstream:** `voxlang-roman-unification-autotour-v114`
**Date:** 2026-12-09
**Scope:** Forensic audit of multi-target / "4 drifting files" / "hollow button" repetition across `origin/main`, working tree `docs/src/index.mdx`, `README.md`, `carousels.ts`, and raster/SVG schematics; formal **Single-Demonstration Contract**; and non-repetitive deep capability excavation across all **142 `crates/` entries** (`134` Cargo crates across `L0`–`L5` + `8` runtime skill packages) and `docs/src/` across Vox's six true pillars (`A`–`F`).

---

## Part 1 — Forensic Deduplication Map & Single-Demonstration Contract

### 1.1 Forensic Audit: Every Repetition of "4 Things at Once / 1 Field Written 4 Times / Drifting Files / Hollow Mockup Buttons"

Across `origin/main` and the current `v11.0` working tree, a reader scrolling `voxlang.org` (`/`) or `README.md` is told **seven separate times on the same page** that conventional web stacks split 1 model across 4 drifting files (`SQL + Rust + JSON/TS + React/Svelte`) or leave hollow `onClick` mockup buttons, while Vox compiles 1 `.vox` file into 4–6 outputs:

| # | Surface & File | Exact Lines / Asset | Repeated Claim / Visual Trope | Disposition in v11.4 |
|---|---|---|---|---|
| **1** | **Hero Banner Image** (`docs/src/assets/vox_hero_banner.webp`, embedded at `docs/src/index.mdx:49` & `README.md:20`) | Left + center panes of `vox_hero_banner.webp`; `origin/main:docs/src/index.mdx:52` | Renders `// 1 checked model: DB + Tool + UI` (`table Ticket`, `tool "Close"`, `component TicketCard`), bar `Vox: 36% tokens / 4-File Stack: 100% (-63.7%)`, and 4 target pills (`-> React 19 + Axum`, `-> Svelte 5 + Tauri 2`, `-> Mobile`, `-> Signed MCP Tools`). | **REPLACE / RE-SCOPE BANNER.** Hero artwork establishes the Roman architectural identity + ecosystem breadth (Language · Vox Axis · HippoRAG · MENS), not a miniaturized duplicate of `<VoxPlayground />`. |
| **2** | **Onboarding Tier Cards** (`docs/src/index.mdx:55-91`; `origin/main:docs/src/index.mdx:60-97`) | `docs/src/index.mdx:61-66`, `81-86` | Tier 1 repeats *"Browse four real programs beside the SQL, Rust, TypeScript, React, and MCP JSON"* + *"63.7% fewer Syntax-K tokens than 4-file stacks"*; Tier 2 repeats *"Emit either React 19 + Axum or Svelte 5 runes + Tauri 2 desktop IPC"*. | **TIGHTEN.** Keep Tier 1/2/3 purely action-oriented (`1 min: Run & inspect in browser`, `5 min: Install & check locally`, `15 min: Supervise agents in Vox Axis`) without re-pitching the 4-file comparison. |
| **3** | **Compiler Playground** (`docs/src/index.mdx:116-120` + `docs-astro/src/components/VoxPlayground.astro:59-143, 169-190`; `origin/main:docs/src/index.mdx:121-125`) | `VoxPlayground.astro:60-142` (`.vox AST -> Compiler Targets` SVG) + 6 tabs (`Run output`, `SQL`, `Rust server`, `TS client`, `React UI`, `MCP tools`) + `presets.json:9-24` | Shows live `.vox` source on the left, interactive target projection schematic above it, and real compiler-captured SQL, Rust, TS, UI, and MCP outputs on the right. | **KEEP AS SOLE OWNER.** Upgrade `<VoxPlayground />` under `## What the compiler produces` (`#try-it`) to include the Svelte 5 / Tauri 2 projection tab or preset so **all** compiler multi-target projection lives here once. |
| **4** | **`Why Vox` Prose + `schema-fragmentation` Graphic** (`docs/src/index.mdx:136-157` ↔ `README.md:80-101`; `origin/main:docs/src/index.mdx:135-168` ↔ `origin/main:README.md:103-136`) | `docs/src/assets/schema-fragmentation.webp` (and `schema-fragmentation-{light,dark}.svg:1-74`) + `why_vox` synced block (`crates/vox-doc-pipeline/src/pipeline/lint.rs:556`) | `origin/main` lists `1. database schema / 2. backend / 3. wire contract / 4. frontend` + graphic *"ONE DECLARATION VS. FOUR COPIES / One field, written four times (`completed_at`, `completedAt`, `isDone`)"*. Working tree `schema-fragmentation.webp` repeats *"4 Drifting Files & Mockup Bugs vs. 1 Checked .vox Source (`WITHOUT VOX: 4 COPIES DRIFT` vs `4 SYNCED OUTPUTS` + `Dead onClick`)"*, and bullet 1 & 2 repeat dual target projection and `vox/vuv/hollow-handler`. | **ELIMINATE `schema-fragmentation.*` & REWRITE `why_vox`.** Delete/retire `schema-fragmentation.webp` and `schema-fragmentation-{light,dark}.svg`, update `docs-astro/tests/suite-portal-showcase.spec.ts:205-210`, and re-author `why_vox` around **why a verification-first language + quarantined memory + signed harness + local QLoRA belong in one closed loop** (zero repetition of the 4-file diagram). |
| **5** | **`README.md` Guided Tour & Two-Lanes Diagram** (`README.md:69-74, 107-150`; `origin/main:README.md:25-26, 77-80, 144-197`) | `docs/src/assets/vox_language_suite_tour.webp` (Stops 1–2) & `docs/src/assets/vox_two_lanes_architecture.webp` | `README.md:109-140` repeats `table Task` + `query` + `tool` + `component TaskBoard` (*"Checked once; emitted to React 19 + Axum or Svelte 5 + Tauri 2"*), and `vox_two_lanes_architecture.webp` Lane 2 lists `dist/schema.sql`, `dist/src/server.rs`, `dist/App.tsx \| .svelte`, `dist/mcp-tools.json` right after `Why Vox` already showed `schema-fragmentation.webp`. | **DEDUPLICATE `README.md`.** Since `README.md` has no interactive `<VoxPlayground />`, `Code & Execution Lanes` (`vox_two_lanes_architecture.webp`) is the **one** place in `README.md` that shows `.vox` code + `vox run --caps` vs `vox build`. Remove `schema-fragmentation.webp` from `why_vox` so `README.md` never shows two projection diagrams back-to-back. |
| **6** | **Carousels (`guiTour` & `subsystems`)** (`docs-astro/src/data/carousels.ts:181-235` & `origin/main:docs-astro/src/data/carousels.ts:184-236`) | `guiTour[9]` (`self-hosted-vuv`, lines 181-196), `subsystems[0]` (`compiler`, lines 201-216), `subsystems[1]` (`dual-stacks`, lines 218-233) | `subsystems[0]` repeats `-63.7%` tokens + *"ship a dead button"* + `vox/vuv/hollow-handler` + `82.0% vs 68.0%` (which was just stated 4 lines above `<VoxSubsystemsCarousel />` in `docs/src/index.mdx:161`!). `subsystems[1]` repeats *"emit React/Axum or Svelte/Tauri"* for the 5th time on `/`. `guiTour[9]` repeats the 35 VUV v2 rule list from `Why Vox`. | **REPLACE `<VoxSubsystemsCarousel />` WITH `<VoxInsideCodex />`.** Organize `What is inside` around the 6 non-overlapping architectural pillars (`A`–`F`), banning multi-target projection recaps and banning duplicate `82.0% vs 68.0%` blurbs inside slide copy when the benchmark section owns that proof. |
| **7** | **Satellite Site Banner** (`docs-astro/assets/diagrams/voxlang_hero_banner.webp`, embedded at `docs-astro/README.md:17`) | Right card `2. BROWSER SANDBOX -> 6-Tab Output Inspector: Compare .vox, SQL, Rust, TS, UI & MCP` | Appropriate in `docs-astro/README.md` (where it describes the website's inspector feature), **must never** be cross-embedded onto `voxlang.org` `/` or root `README.md`. | **KEEP ISOLATED TO `docs-astro/README.md`** per `README-SYNC-MAP`. |

---

### 1.2 The Strict Single-Demonstration Contract (`SINGLE-DEMO-01`)

To enforce editorial discipline (`docs/src/contributors/frontpage-editorial-style-2026.md:26`, *"Do not repeat a claim"*), Milestone `v11.4` establishes a machine-testable **Single-Demonstration Contract**:

1. **Compiler Multi-Target Projection (`1 .vox -> Run, SQL, Rust/Axum, Svelte 5/Tauri 2, TS Client, React UI, MCP`) is demonstrated ONCE on `voxlang.org`:**
   - **Canonical Owner on `/`:** `<VoxPlayground />` under `## What the compiler produces` (`docs/src/index.mdx`, `#try-it`).
   - **Canonical Owner in `README.md`:** `## Code & Execution Lanes` (`README.md:107-150` + `vox_two_lanes_architecture.webp`), because GitHub Markdown cannot mount Astro islands.
   - **Hard Prohibition:** Compiler multi-target fan-out MUST NOT be re-explained or re-diagrammed in `## Why Vox`, `schema-fragmentation.*` (retired), `<VoxInsideCodex />` (`What is inside`), hero banners, or onboarding tier bullets.
2. **Each Flagship Proof Metric Has Exactly One Primary Section Owner on `/`:**
   - **Multi-Target Codegen Fan-Out:** `<VoxPlayground />` (`#try-it`) — 0 repetitions elsewhere.
   - **Live 33-View Desktop Workbench & `.vox` Dogfooding:** `<VoxGuiTourCarousel />` (`#vox-axis-workbench`) — 0 repetitions in `Why Vox`.
   - **`$0` Stage-1 (`<= 250`-token) Visual Self-Repair:** `<VoxCvBeforeAfterLoupe />` (`#in-chat-visual-self-repair`) — 0 repetitions in `What is inside` Pillar B.
   - **Architectural Thesis (Why Language + Harness + Epistemic KB + Local ML Co-Exist):** `## Why Vox` (`<!-- ANCHOR: why_vox -->` synced 1:1 via `crates/vox-doc-pipeline/src/pipeline/lint.rs:556`) — frames the **systemic failure modes** (type/effect erasure across boundaries, unverified agent tool claims, indirect RAG prompt poisoning, and opaque cloud-only repair loops) without a 4-box schema diagram.
   - **Empirical `82.0% vs 68.0%` (`McNemar p = 0.0031`) Multi-Turn Benchmark:** `## Empirical benchmark` (or Pillar E's dedicated evaluation proof card) — stated once with methodology caveats (`N = 100`, author-run, `contracts/eval/repair-corpus/`).
   - **Deep Subsystem Breadth (Pillars A–F):** `<VoxInsideCodex />` (`## What is inside`) — showcases capabilities **not** already demonstrated in `<VoxPlayground />` or `<VoxCvBeforeAfterLoupe />`.
3. **Automated Playwright Anti-Redundancy Ratchet (`docs-astro/tests/suite-portal-showcase.spec.ts`):**
   - Tighten the existing regex gate at `suite-portal-showcase.spec.ts:374-384` to assert:
     - `<= 1` occurrence on `main` of multi-target fan-out lists (`SQL.*Rust.*React.*MCP` or `four copies` / `written four times` / `drifting files`).
     - `<= 1` occurrence on `main` of `hollow-handler` / `hollow interactive` / `dead onClick`.
     - `<= 1` occurrence on `main` of `82.0%` / `0.0031`.
     - Replace the `schema-fragmentation.webp` image assertion at `suite-portal-showcase.spec.ts:205-210` with the new Roman architectural thesis schematic (or clean typographic `Why Vox` ledger) and `<VoxInsideCodex />` 6-pillar tab/panel assertions.

---

## Part 2 — Comprehensive Deep Capability Excavations (`134` Cargo Crates + `8` Skill Packages)

**Verified Workspace Scale (`2026-12-09`):**
- **`crates/` directory inventory:** **142 directories** (`134` Rust Cargo crates across `L0`–`L5` registered in `docs/src/architecture/layers.toml` with **`0` circular dependencies** enforced by `vox-arch-check`, plus **`8`** runtime `vox-plugin-skill-*` packages; `33` foundation crates dry-run verified for `crates.io`).
- **Unified Operations & Tooling:** **`1,444` catalog operations** (`contracts/reports/operations-catalog-inventory.v1.json`: `1,063` CLI paths, `425` generated MCP registry tools / `424` canonical runtime-dispatched MCP tools, `44` paired dual-surface operations).
- **Persistence Baseline:** `VoxDb` schema baseline **`100`** (`crates/vox-db/`, Turso/libSQL + local SQLite).
- **Public Documentation & Diagrams:** `vox-doc-pipeline` compiler-checked corpus with **`202` `VoxDiagram` SVGs** and W3C SKOS `topic`/`domain` taxonomy facets.

Below is the concrete, non-repetitive engineering & proof inventory across Pillars **A–F** for `<VoxInsideCodex />` (`What is inside`) and `README.md`.

---

### Pillar A — Language, Effect/Capability Algebra, VUV v2 & Grammar Tooling

> **Deduplication boundary:** `<VoxPlayground />` already demonstrates `1 .vox -> SQL/Rust/TS/UI/MCP` projection. Pillar A in `<VoxInsideCodex />` focuses strictly on **what the typechecker, capability sandbox, VUV v2 static solver, brownfield UI lifters, and grammar/diagram compilers prove before execution**.

#### 1. Core Mechanisms & Crate Ownership
- **Effect & Capability Algebra (`@pure`, `@uses`, `--caps`, Tauri 2 ACLs):**
  - Static capability declarations (`@pure`, `@uses(fs, python, http, ...)`) typecheck in `crates/vox-compiler/src/typeck/` and project sorted runtime capability requirements via `crates/vox-compiler/src/required_capabilities.rs`.
  - Receiver-imposed interpreter capabilities (`CapabilitySet` in `crates/vox-compiler/src/eval/caps.rs:13-140`) separate `PURE` namespaces (`path`, `json`, `csv`, `toml`, `yaml`, `regex`, `log`, `db`, `repo`, `array`, `frame`, `plot`, `tensor`) from `GATED` namespaces (`fs`, `io`, `process`, `env`, `secrets`, `http`, `time`, `agentos`, `crypto`, `py`), canonicalizing every `fs:ro=<dir>` / `fs:rw=<dir>` root (`std::fs::canonicalize`) and supporting `--caps deterministic` (freezing `time = 0` and `random_seed = 0`). All 6 production embedders assign `Interpreter::caps` explicitly (`production_embedders_assign_caps_explicitly`), paired with a global counting allocator (`crates/vox-cli/src/mem_limit.rs`) enforcing `--max-memory`.
  - Native desktop packaging (`crates/vox-tauri-codegen/src/lib.rs:19-111`) projects `@uses(...)` + `contracts/capability/runtime-capabilities.v1.yaml` directly into `tauri.conf.json` (`https://schema.tauri.app/config/2`) and `runtime-capabilities.projection.json` / `capabilities/default.json` least-privilege Tauri 2 ACLs alongside Svelte 5 runes (`crates/vox-codegen-svelte/`, `$state`, `$derived`, `$props`, typed `Channel<T>` streams).
- **Algebraic Totality (`Option[T]`, `Result[T]`, `?`, Phantom `Id[T]`, ADTs):**
  - Zero `null`/`undefined`, zero unchecked exceptions: sum types (`type NetworkState = | Disconnected | Connecting | Connected(address: str, port: int)`), exhaustive `match` checks, `?` early error propagation, and table-scoped phantom primary keys (`Id[Task]` cannot unify with `Id[User]`) in `crates/vox-ast/` (`L0`) and `crates/vox-compiler/`.
- **`Syntax-K` Token Compression (`-63.7%` Source Surface & `TOK-01` Benchmarks):**
  - Measured by `crates/vox-codegen/src/syntax_k.rs:486-945` (`evaluate_v11_token_savings`, `measure_syntax_k_event`, persisted to `VoxDb::record_syntax_k_event` under `contracts/eval/syntax-k-event.schema.json`). Across canonical full-stack UI fixtures (`counter_form`, `search_crud_table`, `live_stream_feed`, `modal_drawer_workbench`, `cached_settings_tabs`), Vox achieves **`-63.7%` token surface vs. 4-file stacks** (and strictly `>= 45%` source / `>= 55%` emitted UI token savings in `tok_01_v11_benchmark_achieves_source_and_emitted_savings` at `syntax_k.rs:1094-1123`).
- **35-Check `VUV v2` Compile-Time UI Guarantee Engine (`crates/vox-codegen/src/web_ir/`):**
  - Lowers **30 typed UI primitives** (`bento_grid`, `bento_card`, `dock_shell`, `split_pane`, `surface_header`, `terminal_well`, `data_table`, `stat_kpi`, `sparkline`, `modal`, `drawer`, `switch`, `rotary_knob`, etc. in `web_ir/primitives/mod.rs`) into WebIR and runs 5 static blocking passes before emitting a single byte of React 19, Svelte 5, or React Native (`vox-rn-codegen`):
    1. `validate_palette.rs`: Simultaneous **4-theme WCAG contrast matrix** (`arcane`, `slate`, `glacier`, `high-contrast`, `>= 4.5:1` / `>= 7.0:1`) + digital-hue brass-clash ban + isolated `terminal_well` ANSI contrast.
    2. `validate_overlay.rs` & `validate_layer.rs`: Blocking `duplicate_z` / `position_conflict` errors, portal-mounted overlays with focus restoration, and automatic nested `surface_header` elision (`friezeHeaderCount <= 1`).
    3. `validate_layout.rs`: Static intrinsic min-width solver (`900×600` compact desktop & `375×812` mobile), `collapse_priority: 1..=5` single-row toolbar invariant, and `>= 44pt` mobile touch-target floor.
    4. `validate_totality.rs`: Rejects unwired controls (`vox/vuv/paper-control`), empty handlers (`vox/vuv/hollow-handler`), unbounded skeletons (`vox/vuv/unbounded-skeleton`), and raw `invoke`/`fetch` (`vox/vuv/untyped-ipc`).
    5. `validate_typography.rs`: Bans Unicode emojis/dingbats (`vox/vuv/banned-glyph`), raw markdown backticks (`vox/vuv/raw-backtick-label`), `[Bracketed]` placeholder labels, `< 11px` type, and `> 2` non-terminal font families.
  - Dogfooded in production: **7 Vox Axis workbench decks** compile directly from `crates/vox-gui/vox_src/*.vox` (`ApprovalsView.vox`, `CommandCatalogForm.vox`, `GsdStudioView.vox`, `HarnessHealthView.vox`, `ModelsView.vox`, `PoliciesView.vox`, `SkillsPluginsView.vox`), gated in CI by `vox ci gui-vuv-sync --check`.
- **Brownfield Structural Lifters (`vox import-ui` & `vox import-types`):**
  - `crates/vox-cli/src/commands/import_ui.rs:7-124` (`vox_codegen::ui_lifter::lift_ui_source` and `vox_codegen::type_importer::extract_types_from_source`): lifts existing `.tsx`, `.svelte`, or `.html` + Tailwind classes into VUV-validated `.vox` (`--check` fails clean on VUV violations) and extracts `.d.ts`/TS/Svelte props into zero-`any` `extern component` / `extern fn` bindings.
- **57-Rule Auto-Exported Grammar (`vox grammar`) & Typed `VoxDiagram` (`vox diagram`):**
  - `crates/vox-grammar-export/src/lib.rs:9-120` exports **57 authoritative ISO EBNF productions**, Lark, JSON-Schema (`draft-2020-12`), and `XGrammar-2` constrained-decoding grammars (explicitly blocking deprecated GBNF due to `CVE-2026-2069` ReDoS) with SHA-256 versioning.
  - `crates/vox-diagram/src/lib.rs:1-61` (`#![forbid(unsafe_code)]`, zero async/I/O deps) compiles typed `graph { ... }` and `sequence { ... }` blocks with dagre container layout, machine-applicable `fixes[]` repair loops, strict fail-closed Mermaid import/export, and `--vd-*` theme-variable SVGs (**`202` SVGs** rendered across `voxlang.org`, shrink-only legacy Mermaid ratchet in `crates/vox-doc-pipeline/src/pipeline/mermaid_gate.rs`).

#### 2. Canonical `.vox` Snippet (Capability + Stream + VUV v2 + Route Loader, from `examples/golden/svelte_tauri_workbench/workbench.vox`)
```vox
@uses(fs)
fn storage_ready() to bool {
    return true
}

@live
query watch_events(channel_name: str) to Stream[str] {
    return ["stream:connected"]
}

mutation(invalidates: [watch_events]) create_task(title: str) to Result[str] {
    if title is "" {
        return Error("Task title required")
    }
    return Ok(title)
}

component WorkbenchCard(items: list[str]) {
    state draft: str = ""
    view: card(pad=4, gap=3, radius="lg") {
        heading(level=3) { "Typed Tauri 2 + Svelte 5 Runes" }
        row(gap=2, align="center") {
            input(placeholder="New task", bind=draft)
            button(on_click=@cancellable fn() {
                let _ = create_task(draft)
                draft = ""
            }) { "Create" }
        }
    }
}
```

#### 3. Real CLI Commands
```bash
vox check examples/golden/svelte_tauri_workbench/workbench.vox
vox run --interp --caps deterministic --caps fs:ro=./examples examples/golden/hello.vox
vox build examples/golden/svelte_tauri_workbench/workbench.vox --target=svelte-ts --backend=rust-tauri -o dist-desktop
vox import-ui path/to/LegacyPanel.svelte --check
vox import-types crates/vox-gui/ui/src/components/ui/RomanSurfaceHeader.tsx --json
vox grammar --format ebnf
vox diagram check docs/src/architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md
```

---

### Pillar B — Durable Execution, Actor Swarms & Cryptographic Agent Harness

#### 1. Core Mechanisms & Crate Ownership
- **Ordinal-Journaled Durable Workflows (`workflow` / `activity`, `ADR-019` & `ADR-021`):**
  - `crates/vox-workflow-runtime/src/workflow/run.rs` and `crates/vox-db/src/facade/workflow.rs` persist per-step execution ordinals keyed by `(run_id, workflow_name, activity_id)` in `workflow_activity_log` (`journal_version = 1`, schema contract `contracts/workflow/workflow-journal.v1.schema.json`), plus `workflow.version` patch logs, `workflow_wait` persisted wake timers, `workflow_wait_signal` signal parking, and `with { retries, timeout, initial_backoff, id }`. Both interpreted runs and `vox build` Rust wrappers share `VoxDbTracker` so crashed runs resume under `VOX_WORKFLOW_RUN_ID` without re-executing completed external side effects.
- **Stateful Supervised Actors (`actor`, `vox-actor-runtime`):**
  - `crates/vox-actor-runtime/` and `crates/vox-codegen/src/codegen_rust/emit/workflow.rs` lower isolated `actor` declarations into `<Actor>State` structs, `tokio::spawn` sequential mailboxes, typed `ActorRef` capabilities, and `VoxDb`-backed `state_load` / `state_save` crash checkpoints.
- **Causal Swarm Coordination (`CausalSwarmStamp`, Concilium & Populi Mesh):**
  - `crates/vox-orchestrator-types/src/concilium.rs:12-120` (`L0`) stamps every `AgentEvent`, `BulletinBoard` post, `DbA2AMessage`, and `RemoteTaskEnvelope` with `CausalSwarmStamp`: monotonic `#seq` (`swarm_seq`), logical `#channel`, W3C Trace Context `traceparent` (`00-<32hex>-<16hex>-01`), `span_id`, `ComputeTier` (`CloudBandit | LocalMensGpu | PopuliQuicPeer | InlineCpu`), `SwarmWorkspaceMode` (`Inherit | Share | Branch` via `vox-vcs` / `jj`), `file_lock_prefix`, and `0 tok/s` `parked_since_seq` watermarks with `@mention` `ConciliumWakeupArc` wakeups and `concilium_watchdog` (`crates/vox-orchestrator/src/concilium_watchdog.rs`). Multi-node peer transport uses Iroh QUIC with EndpointId allowlists (`crates/vox-mesh-transport/`, `ADR-047`).
- **SQLite Hopper Lease-Coherent Resource Locks (`ADR-025`):**
  - `ResourceLockManager` (`crates/vox-orchestrator-queue/src/locks/resource.rs`) and `ResourceGate` (`crates/vox-orchestrator/src/orchestrator/safety.rs`) enforce mandatory-TTL URI/file resource leases (`hopper_inbox.resource_id`, lazy expiry sweep so crashed agents never deadlock), emitting `LockAcquired`, `LockWaiting`, and `LockReleased` events to park and auto-wake contending tasks (`crates/vox-orchestrator/src/orchestrator/dispatch.rs`).
- **Cryptographic `BLAKE3/HMAC` Tool Receipts (`ADR-029`):**
  - Every MCP call passing scope and budget gates executes through `handle_tool_call_with_receipt` (`crates/vox-orchestrator-mcp/src/dispatch.rs`), recording argument/output hashes and a `vox_crypto::facades::keyed_hash` (`BLAKE3` keyed MAC) in `ToolReceiptLedger` (`crates/vox-orchestrator/src/tool_receipt.rs`). `vox_verify_task_claims` (`crates/vox-orchestrator-mcp/src/receipt_tools.rs`) audits agent completion claims against the ledger so fabricated tool runs are caught deterministically.
- **Spoke-Ranked MCP Catalog (`424` Runtime Tools / `1,444` Ops) & 3-Breakpoint KV Prompt Caching:**
  - `crates/vox-mcp-registry/` compiles `contracts/operations/catalog.v1.yaml` (`1,444` operations; `424` canonical MCP tools) into capability profiles (`authorize_tool`). To avoid dumping 400+ tool schemas into every LLM context window, `crates/vox-orchestrator-mcp/src/llm_bridge/tool_selection.rs:234` ranks and injects **`DEFAULT_RANKED_MAX_TOOLS = 20`** tools per turn (`~50%` schema token cut).
  - `crates/vox-llm-egress/src/wire.rs:309-365, 949-965` attaches **3 rolling ephemeral KV prompt-cache breakpoints** (`cache_control: {"type": "ephemeral"}`) across: (1) system prompt + last ranked tool definition, (2) pre-tool-turn boundary, and (3) rolling intra-turn conversation tail (`wire_cache_breakpoints_enabled` + `rolling_intraturn_cache_breakpoints_enabled` in `crates/vox-orchestrator/src/models/registry.rs:130-135`), all behind the vendor-neutral `vox_actor_runtime::llm` facade (policed by `vox-code-audit` detector `llm_provider_call`).

#### 2. Canonical `.vox` Snippet (Durable Replay Workflow, from `examples/golden/durable_workflow_real.vox`)
```vox
activity charge_card(amount: int) to Result[str] {
    if amount > 1000 {
        return Error("amount exceeds automatic limit")
    }
    return Ok("tx_" + str(amount))
}

activity send_receipt(tx: str) to Result[str] {
    return Ok("emailed:" + tx)
}

workflow checkout(amount: int) to Result[str] {
    let tx = charge_card(amount)?
    let receipt = send_receipt(tx)?
    return Ok(receipt)
}
```

#### 3. Real CLI Commands
```bash
VOX_WORKFLOW_RUN_ID=order-42 vox run examples/golden/durable_workflow_real.vox
vox mcp --profile developer
vox serve --profile read-only --port 7878
vox harness eval
vox explain vox_verify_task_claims
```

---

### Pillar C — 3-Layer Federated HippoRAG Knowledge Base, Polyglot 7-Language `vox graph` & 5-Layer Self-Healing OpenWiki

#### 1. Core Mechanisms & Crate Ownership
- **3-Layer Federated KB & Zero-Footprint `--read-only` Mounts (`vox kb`, `vox repo`, `VoxDb v100`):**
  - Partitioned by `(repository_id, corpus_tier)` across:
    1. **Layer 1 — Vox Baseline Canon:** `docs/src/` (compiler-verified language/ADR canon).
    2. **Layer 2 — Global Personal Library:** `~/.vox/library/` (cross-project engineering playbooks and promoted findings).
    3. **Layer 3 — Repo-Local Wiki:** `<repo>/docs/wiki/` (or `~/.vox/repos/<id>/` when mounted `--read-only` via `crates/vox-repository/` so upstream third-party checkouts receive zero working-tree pollution).
  - Every authored doc is linted by `crates/vox-kb-facets/` (`L0`) and `crates/vox-doc-pipeline/src/pipeline/facets.rs` against W3C SKOS `contracts/documentation/kb-taxonomy.v1.yaml` (`topic`, `domain`, `authorship`) and a 40–120 word Nanopublication `<!-- kb:summary -->` block.
- **4-Leg Hybrid Retrieval + HippoRAG Personalized PageRank + Leiden Communities (`crates/vox-search/`):**
  - Fuses four retrieval legs via Reciprocal Rank Fusion (`crates/vox-search/src/rrf.rs`):
    1. **Tantivy 0.22 BM25** lexical chunk search (`crates/vox-search/src/library/lexical.rs`, `kb://doc` & `kb://chunk` URIs).
    2. **Dense vector similarity** (`crates/vox-search/src/embeddings.rs`, with offline local feature-embedder fallback when `oMLX` is offline).
    3. **Code ↔ Doc ↔ Decision structural cross-edges** (`documented_in`, `cites_symbol`, `governed_by_adr`, `touched_by_decision`).
    4. **HippoRAG Personalized PageRank (`personalized_pagerank`) + Leiden hierarchical community clustering** (`crates/vox-graph-reader/src/cluster.rs`), answering multi-hop architectural queries at **zero per-file LLM indexing cost** and gated against a tighten-only BEIR golden baseline (`contracts/kb/retrieval-baseline.v1.json`, `vox kb eval`).
- **4 Fail-Closed Retrieval Trust Tiers (`ContextTrustTier` in `crates/vox-orchestrator-types/src/trust.rs:33-109`):**
  - Ordered ascending `Untrusted < Advisory < Trusted < SystemVerified` with **no `Default` impl** (`compile_fail`-tested so writers must classify every row explicitly) and strict taint propagation (`D-06`: any LLM synthesis touching `Untrusted` web/inbox data stays `Untrusted` in `kb_findings`, barred from system-prompt injection by `crates/vox-search/src/kb_injection.rs` and sanitized against red-team prompt payloads in `crates/vox-db-types/src/kb_text.rs`).
- **Polyglot 7-Language `vox graph` (`crates/vox-graph-reader/`):**
  - Extracts AST symbols, call graphs, DDL schemas, HTTP/CLI endpoints, and Markdown citations across **7 languages** (**Rust, `.vox`, TypeScript/JS, Python, Go, SQL, and Markdown**) stamped with `HonestyLevel` weights (`Extracted = 1.0`, `Inferred = 0.7`, `Ambiguous = 0.35` in `crates/vox-graph-reader/src/polyglot.rs:16-40`).
  - Verified federated graph across the 4 `vox-foundation` repos: **`404` federated nodes and `8` cross-repo contract edges** (`vox ci federated-symbol-graph`), plus `vox graph crate-map` (build-time × dependency fan-in) and `vox graph history` (first-parent git archaeology & forgotten-file detection).
- **5-Layer AST Self-Healing OpenWiki (`crates/vox-doc-pipeline/src/openwiki_polyglot.rs` & `openwiki_heal.rs`):**
  - Synthesizes 5 architectural wiki layers (Architecture, CLI/HTTP/MCP Interfaces, SQL/VoxDb Schemas, GUI Surfaces, Runbooks) while isolating generated tables, `#Lstart-Lend` line anchors, and `vox-diagram` topologies inside `<!-- openwiki:auto:start id="..." --> ... <!-- openwiki:auto:end -->` fences so human prose outside fences is never overwritten.
  - **Two-Tier Blast-Radius Self-Healing:**
    - **Tier 1 (`0` LLM tokens):** `vox ci wiki-sync --polyglot --heal` walks reverse `documented_in` / `cites_symbol` AST edges from `git diff` to heal shifted line anchors, signatures, and diagrams deterministically.
    - **Tier 2 (4-Gate Prose Proposals):** `vox audit docs --verify-llm` drafts minimal unified diffs for stale surrounding prose and gates every candidate through (1) `kb_rewrite_guard` (`REWR-01..05`), (2) `vox-doc-pipeline --lint-only`, (3) `vox-diagram` check, and (4) `.vox` doctest compilation before staging into `kb_heal_proposals` for non-modal Doc Dock review (`Read | Split | Edit` across `.md`, `.mdx`, `.adoc`, `.yaml`, `.toml`, `.json`, `.csv`, `.vox`, `.rs`, `.ts`, `.sql`).

#### 2. Canonical `.vox` / Fence Artifact (Protected OpenWiki Auto-Fence)
```markdown
## Human Rollout Rationale (Never Overwritten)
Idempotency keys remain mandatory on retryable billing endpoints.

<!-- openwiki:auto:start id="interface-inventory" -->
| Symbol | Surface | Verified Source Anchor |
|---|---|---|
| `charge_invoice(id: Id[Invoice], key: str)` | MCP Tool | `src/billing.vox#L28-L34` |
<!-- openwiki:auto:end -->
```

#### 3. Real CLI Commands
```bash
vox repo init --read-only
vox kb status
vox kb eval
vox graph crate-map
vox graph history forgotten
vox ci wiki-sync --polyglot --heal
vox audit docs --check-drift
```

---

### Pillar D — Socrates Epistemic Research Continuum → 7-Stage `arXiv.org` Scientia Studio

#### 1. Core Mechanisms & Crate Ownership
- **Statistical Archetypes & Live KB Prior-Art Preflight (`vox research`, `crates/vox-research-shim/`, `crates/vox-search/`):**
  - Frames investigations via 4 statistical archetypes (*Prior-Art Sweep*, *Empirical Benchmark*, *Architecture Trade-off*, *Verification & Claim Audit*) and preflights the 3-layer Federated KB **before** issuing external scholarly or web queries (`OpenAlex`, `arXiv`, `Wikipedia`, `SearXNG`, `Tavily`), preventing redundant rediscovery of existing local ADRs and benchmarks.
- **Orthogonal 4-Tier Continuum (`Off | Auto | Fast | Deep`) & Mid-Flight `+1 Wave` Steering:**
  - Pairs `Off | Auto | Fast | Deep` depth lanes with 4 domain modes (`General`, `CodeGen`, `Scholarly`, `Shopping`), Corrective RAG (`CragRouter` in `crates/vox-search/src/crag.rs`), explicit subquery telemetry, domain defect flagging (`vox research flag <session_id> --url ... --defect hallucinated_api`), and live **`+1 Wave Refinement`** steering without discarding earlier evidence waves.
- **Socrates 3-Tier NLI Claim Verification & Anti-Ouroboros Taint Gate (`ADR-005`, `crates/vox-scientia/`, `crates/vox-orchestrator/src/confidence_fusion.rs`):**
  - Decomposes syntheses into atomic claims scored via 3-tier Natural Language Inference (`Supported`, `Contradicted`, `Abstained`) + Novelty × Utility worthiness (`assess_novelty()` in `crates/vox-publisher/src/scientia_novelty_assess.rs`).
  - Enforces **Anti-Ouroboros taint tracking** so models cannot cite unverified synthetic agent outputs as scholarly prior art, and separates direct operator-scoped **`Index Now`** (`Repo-Local` or `Global Library`) from **`Save to KB`** (`kb_findings` Socrates Quarantine Inbox).
- **7-Stage `arXiv.org` Scientia Manuscript & `.tar.gz` Bundle Pipeline (`ADR-011`, `crates/vox-scientia/`, `crates/vox-publisher/`):**
  - Drives empirical findings through all **7 lifecycle stages**: `draft` → `doi_reserved` → `orcid_attributed` → `approved` → `submitted` → `published` (+ idempotent `failed` recovery via `vox db publication-retry-failed`).
  - Validates ORCID author attributions, Crossref DOIs (`crates/vox-search/src/trust.rs`), and SPDX license metadata (`publication-preflight --with-worthiness`).
  - **Cryptographic Dual-Reviewer `ApprovalToken`:** Human approvals bind directly to `content_sha3_256` (`vox_crypto::facades::compliance_hash`); editing a single character of prose after sign-off automatically invalidates prior approvals.
  - Emits zero-stub IMRaD LaTeX (`main.tex` + `references.bib`) `.tar.gz` submission archives (`crates/vox-scientia/src/manuscript/`), plus spec-compliant Nanopublication Trusty URIs (`crates/vox-scientia/src/nanopub/spec.rs`) and Zenodo / Software Heritage archival orchestration (`crates/vox-publisher/src/archive_run.rs`).

#### 2. Canonical `.vox` Snippet (Socrates Threshold + Citation Audit Workflow)
```vox
table ResearchClaim {
    slug:       str
    confidence: int
    verified:   bool
}

tool "Record a Socrates-checked claim" record_claim(slug: str, confidence: int) to Result[str] {
    if confidence < 70 {
        return Error("Below Socrates NLI threshold; hold in kb_findings quarantine")
    }
    let _id = db.ResearchClaim.insert({ slug: slug, confidence: confidence, verified: true })?
    return Ok("verified:" + slug)
}
```

#### 3. Real CLI Commands
```bash
vox research probe "HippoRAG code graph retrieval" --json
vox research run "Compare HippoRAG Personalized PageRank vs dense-only vector RAG" --lane deep --waves 3 --domain-mode scholarly --json
vox scientia publication-prepare --publication-id ppr-code-rag-2026 --author "Bertrand Reyna-Brainerd" draft.md
vox scientia publication-preflight --publication-id ppr-code-rag-2026 --with-worthiness
vox scientia publication-approve --publication-id ppr-code-rag-2026 --approver reviewer-a
vox scientia publication-arxiv-bundle --publication-id ppr-code-rag-2026
```

---

### Pillar E — Pure-Rust Candle QLoRA (`vox mens`), Decontamination Firewall, Statistical Gates & Apple Silicon `oMLX`

#### 1. Core Mechanisms & Crate Ownership
- **Pure-Rust Candle QLoRA Engine (`0.8B`–`27B`, Zero Python Training Dependency, `ADR-003` & `ADR-034`):**
  - `crates/vox-populi/`, `crates/vox-ml-cli/`, `crates/vox-plugin-mens-candle-core/`, and device plugins `vox-plugin-mens-candle-{metal,cuda}` fine-tune **Qwen3.5 / Qwen3.8 (`0.8B`, `2B`, `4B`, `9B`, `27B`)** in pure Rust on Apple Silicon Metal, NVIDIA CUDA, and CPU (Burn fully retired `2026-05-08`), using rank-stabilized `--use-rslora`, 256-row chunked `lm_head` cross-entropy, and calibrated `<think>` reasoning traces.
  - **Machine-Enforced 8-Spoke Firewall (`contracts/mens/spoke-scope-policy.v1.yaml`):** `vox ci spoke-policy-guard` restricts QLoRA training to active high-leverage spokes (`vox-lang`, `harness`, `vox-arch`, `oratio`, plus experimental `ui-interop`) and **hard-forbids 8 deterministic compiler/codegen spokes** (`css`, `tailwind`, `sql`, `openapi`, `dockerfile`, `tauri-json`, `mermaid`, `visus-vlm`) so GPU hours are never wasted training a neural network to imitate deterministic emitters.
- **64-Perm Tabulation MinHash AST Dedup (`crates/vox-corpus/` & `crates/vox-similarity/`):**
  - `crates/vox-corpus/src/corpus/v7/structural_dedup.rs:284-645` and `crates/vox-similarity/src/signature.rs` canonicalize AST/lexical token streams, compute **64-permutation 1-pass Tabulation MinHash + `16×4` banded LSH** clusters confirmed by exact Jaccard `>= 0.72`, and apply Greedy Farthest-Point Sampling (`FPS`) logarithmic cluster caps so near-duplicate code clones cannot overfit adapters.
- **Epoch-Windowed Best-Fit Decreasing (`W-BFD`) Sequence Packing (`crates/vox-plugin-mens-candle-core/src/candle_qlora_train/training_loop/packing.rs:1-215`):**
  - `pack_epoch_w_bfd` (`W_BFD_WINDOW_SIZE = 64`) packs variable-length training sequences into tighter bins than Next-Fit while `forward_packed_masked_ce` (`forward.rs:259`) enforces block-diagonal document attention masks — verified bit-accurate against standalone per-document losses and gradients (`w_bfd_packed_forward_matches_block_diagonal_per_document_loss_and_grads`).
- **16-Suite Execution-Verified `HeldoutFirewall` (`0` Leaks):**
  - `crates/vox-corpus/src/corpus/v7/decontaminate.rs:113` and `crates/vox-corpus/src/corpus/v11_spoke_corpora.rs:1187-1256` verify `XXH3-128` frozen digests across all **16 held-out benchmark suites** (including `vuv_v2_bench`, `svelte5_runes_bench`, `tauri2_ipc_acl_bench`, `vox_arch_rust_bench`, `harness_v98`, `rust_bench`) **before** any corpus build or DPO trace admission (`learner/admission.rs`) runs, guaranteeing `0` prompt/AST/n-gram leaks.
- **Paired McNemar + Holm-Bonferroni Gates (`eval-compare`, `eval-collateral-damage`):**
  - **Language Benchmark (`docs/src/architecture/vox-vs-ts-empirical-benchmark-2026.md`):** Across $N = 100$ seeded multi-turn compiler-feedback tasks (`contracts/eval/repair-corpus/`), models achieve **82.0% Pass@1 in Vox vs. 68.0% in TypeScript** (`+14.0%`, paired McNemar $p = 0.0031$; Pass@3 **94.0% vs. 81.0%**, $p = 0.0018$), repairing **66.7%** of Turn-0 failures in one turn (vs. **40.6%** in TS) and cutting tokens-to-green by **`-28.4%`** (`1,420` vs `1,984`) and median cost-to-green by **`-31.2%`**.
  - **Adapter Promotion & Reasoning Collateral Gates:** `vox mens eval-spoke` / `vox model eval-compare` (`crates/vox-eval/src/paired_ni.rs`) enforce exact two-sided McNemar $\alpha = 0.05$ (`contracts/reports/mens-rust-onpolicy-2b-v103-provenance.json`, 2B Arm A `p = 0.00317`), while `vox mens serve` refuses any adapter lacking a passing `3×32` (`gsm8k_think`, `math500_think`, `vox_think`) `collateral_damage_report.json` (`<= 5%` drop ceiling).
- **Apple Silicon `oMLX` LoRA Export & Prefix-Cached Serving:**
  - `export_candle_qlora_to_mlx` (`crates/vox-plugin-mens-candle-core/src/mlx_export.rs:85`) transposes Candle QLoRA factors into byte-deterministic Apple `mlx-lm` / `oMLX` `adapters.safetensors` + `adapter_config.json` (alongside `vox-quantize` GGUF export), paired with `preflight_omlx_metal_residency` unified-memory mutual exclusion and loopback `oMLX (:8000/v1)` OpenAI + Anthropic `/v1/messages` routing.
  - Hybrid Gated-DeltaNet + full-attention prefix KV caching (`contracts/reports/mens-prefix-kv-benchmark-v97.json`, 64-token chunk alignment on `qwen3.5-4b`) achieves **100% bit-exact greedy parity (`12/12`)**, reusing `7,680` prefix tokens for a **`1.56×` p50 latency speedup (`-35.89%`, `1,822 ms -> 1,168 ms`)** and **`-53.7%` model load time (`14,554 ms -> 6,733 ms`)**. Published checkpoints (`0.8B`–`27B`) live on [Hugging Face (`vox-foundation/vox-mens-index`)](https://huggingface.co/vox-foundation/vox-mens-index).

#### 2. Real CLI Commands
```bash
vox ci spoke-policy-guard
vox mens train --preset qwen35_4b --backend qlora --use-rslora --device metal
vox mens eval-collateral-damage --pre-score baseline.json --post-adapter mens/runs/qwen35_4b
vox mens merge-qlora --base-shard model.safetensors --adapter candle_qlora_adapter.safetensors --meta populi_adapter_manifest_v3.json --output merged.safetensors --gguf-out vox-4b.gguf
vox mens serve --model mens/runs/qwen35_4b --host 127.0.0.1 --port 11435
vox model eval-compare --corpus contracts/eval/repair-corpus/ --seed 42 --max-turns 3
```

---

### Pillar F — Sandboxed Polars/Arrow Data Stdlib, Roman Scriptorium 5-Shell PTY, Multi-Account `Clavis` & `vox-crypto`

#### 1. Core Mechanisms & Crate Ownership
- **Sandboxed Polars / Arrow / PyTorch Data Stdlib (`std.frame`, `std.array`, `std.plot`, `std.tensor`, `vox py`):**
  - `crates/vox-python-bridge/src/lib.rs:1-100` hosts one lazy, argv-spawned (never shell-interpolated), `uv`-locked Python worker over framed stdio with **`256 MB` fetch-size caps** (`max_fetch_mb: 256`), `300 s` bounds, and generation-tagged `HandleRef` handles (`generation`, `id`, `kind`, `dtype`) so handles from a restarted worker fail cleanly instead of aliasing stale memory.
  - Pure lazy query plans (`frame.scan_csv(...).filter(...).group_by(...).agg(...)` in `std.frame` and `array.from_list(...)` in `std.array`) build without authority; materializing data (`collect()`, `to_list()`, `tensor.load_exported("*.pt2").run(...)`) requires explicit compile-time `@uses(python, fs)` **and** runtime `--caps py` grants (`crates/vox-compiler/src/eval/caps.rs:12-34`). Direct third-party escapes (`import py sig from "scipy.signal"`) are tracked separately by `count_python_tier_calls` (`syntax_k.rs:1076`).
- **Roman Scriptorium 5-Shell WebGL2 PTY, `!nu` Structured Pipelines & Persistent `VoxReplSession` (`vox term`, `crates/vox-terminal-core/`, `crates/vox-term/`):**
  - UI-agnostic engine (`crates/vox-terminal-core/src/lib.rs:1-75`) powering both the headless-capable `ratatui` TUI (`vox-term`) and Vox Axis's WebGL2 `@xterm` `Console` surface (`120 Hz` frame coalescing, daemon ring-buffer replay across GUI restarts).
  - **5-Shell OSC 633 Block Segmentation:** Injects deterministic `OSC 633` markers (`Osc633Parser` in `osc633.rs`) across **`zsh`, `bash`, `fish`, `pwsh`, and `nu` (Nushell)** (`shell_init.rs:135-160`), with explicit **`!nu` structured JSON pipeline routing** (`!nu ls | where size > 10kb | to json` in `input.rs:12-15`, `DiscoveryRail.tsx:32-34`), FSRS spaced-repetition command discovery (`crates/vox-gamify/src/discovery/fsrs.rs`), stall detection (`stall_detector.rs`), and wax-seal Co-Pilot command approvals (`allows_agent_command`).
  - **Persistent `VoxReplSession` (`crates/vox-terminal-core/src/vox_interp.rs:68-90`):** Retains `.vox` `fn`, `type`, `import`, `@decorator`, and `let` bindings across terminal blocks inside the same shell session without invoking Cargo.
  - **Verified `aarch64` macOS Benchmarks (`contracts/reports/terminal-bench.v1.json`):** **`0.0061 ms` p50 (`0.0339 ms` p99) input-to-frame latency**, **`4.45 MB/s` PTY scroll throughput**, **`0.048 ms` alt-screen switch**, **`0.030 ms` max Tokio worker stall** (`<= 2.0 ms` SLA), **`100.0%` OSC 633 block segmentation accuracy**, and **`271 KB` session RSS at `1,000` blocks**.
- **Multi-Account `Clavis` Secret Vault (`crates/vox-secrets/`, `crates/vox-account/`, `crates/vox-oauth-pkce/`):**
  - All workspace credentials resolve exclusively through `vox_secrets::resolve_secret` (`Clavis`, `35` direct crate consumers, `clavis://` URIs, OS keyring, local encrypted `vox-vault`, Infisical/Vault adapters, automatic log/JSON needle scrubbing via `scrub_resolved_secrets` & `crates/vox-redact/`). Raw `std::env::var` secret reads are blocked in CI by `vox ci secret-env-guard` and `vox ci secrets-parity`.
  - `crates/vox-account/src/lib.rs:1-33` and `crates/vox-oauth-pkce/` provide multi-account isolation (`AccountManager`, `LocalOfflineProvider`, RFC 8252 loopback + RFC 7636 PKCE OAuth, `ClavisSessionStore`, per-account DB/preferences isolation, and AEAD-sealed `SyncOutboxEnvelope` sync).
- **Single Audited Application Cryptography Boundary (`crates/vox-crypto/src/lib.rs` & `facades.rs`):**
  - `#![forbid(unsafe_code)]` L1 SSOT providing `ChaCha20-Poly1305` AEAD (`encrypt`/`decrypt` with `ZeroizeOnDrop` `SymKey`), `BLAKE3` (`secure_hash` & `keyed_hash` MAC), `SHA3-256` (`compliance_hash`), `XXH3-128` (`hash_fast_hex`), `Ed25519` signing, and `X25519` key agreement.
  - Direct imports of `chacha20poly1305`, `ed25519-dalek`, `x25519-dalek`, `blake3`, `sha2`, or `sha3` anywhere outside `crates/vox-crypto/` fail `vox audit code` (`vox/crypto/banned-crate-import`), while transport TLS providers (`ring` + `aws-lc-rs`) are lockfile-pinned in `contracts/crypto/transport-providers.v1.json` with zero `cmake`/`nasm`/`perl`/`Go`/`libclang` build dependencies.

#### 2. Canonical `.vox` Snippet (Capability-Gated Lazy Polars Frame + Exported PyTorch Tensor, from `examples/golden/py_frame_report.vox` & `py_tensor_infer.vox`)
```vox
import std.array
import std.frame
import std.tensor

@uses(python, fs)
fn main() {
    let rows = frame.scan_csv("fixtures/py_frame_report.csv")
        .filter(frame.col("region").eq("west"))
        .group_by(["month"])
        .agg([frame.col("amount").sum().alias("revenue")])
        .sort("month", nulls="last")
        .collect()
        .unwrap()
    assert(rows.column("revenue") is [10, 5])

    let model = tensor.load_exported("fixtures/tiny_linear.pt2").unwrap()
    let probs = model.run(array.from_list([1.0, 2.0]).astype(f32).reshape([1, 2])).unwrap().softmax(-1).to_list().unwrap()
    assert(len(probs) is 2)
}
```

#### 3. Real CLI Commands
```bash
vox run --interp --caps py --caps fs:ro=./examples/golden examples/golden/py_frame_report.vox
vox term
vox secrets doctor
vox ci secret-env-guard
vox audit code
vox audit arch
```

---

## Part 3 — Concrete Architectural Prescriptions for v11.4 Implementation

1. **Replace `<VoxSubsystemsCarousel />` (`12` mixed slides with 3 duplicate frontpage claims) with `<VoxInsideCodex />` (`6` Roman Codex Pillars `A`–`F`):**
   - **Where:** Create `docs-astro/src/components/VoxInsideCodex.astro` + `docs-astro/src/data/insideCodex.ts` and mount it under `## What is inside` in `docs/src/index.mdx` (replacing `VoxSubsystemsCarousel.astro` and retiring `subsystems` from `docs-astro/src/data/carousels.ts:199-404`).
   - **Why:** Grouping the 134 Cargo crates into the 6 orthogonal pillars (`A: Language & VUV v2`, `B: Durable Runtime & Signed Harness`, `C: HippoRAG KB & Self-Healing OpenWiki`, `D: Socrates & 7-Stage Scientia`, `E: Pure-Rust MENS QLoRA & oMLX`, `F: Polars/Tensor Stdlib, 5-Shell PTY & Clavis/Crypto`) eliminates the 12-tab wrap clutter, surfaces deep differentiators (`!nu` + `VoxReplSession`, `std.frame`/`std.tensor`, `W-BFD` packing, `HeldoutFirewall`, `CausalSwarmStamp`), and enforces zero overlap with `<VoxPlayground />` and `<VoxCvBeforeAfterLoupe />`.
2. **Retire `schema-fragmentation.webp` & `schema-fragmentation-{light,dark}.svg` and Re-Anchor `why_vox`:**
   - **Where:** Edit `README.md:80-101` (`<!-- ANCHOR: why_vox -->`) and `docs/src/index.mdx:136-157` (`{/* SYNC-FROM-README: why_vox */}`) in lockstep so `vox-doc-pipeline --lint-only` (`crates/vox-doc-pipeline/src/pipeline/lint.rs:556`) passes with `0` errors.
   - **Why:** `<VoxPlayground />` (on `/`) and `Code & Execution Lanes` (in `README.md`) already show multi-target compilation concretely. `Why Vox` should instead state the **four closed-loop architectural invariants** that make AI-assisted engineering verifiable: (1) *Algebraic & UI totality (`Option`/`Result`/`Id[T]` + 35 VUV v2 checks)*, (2) *Receiver-imposed capabilities (`@uses` / `--caps` / Tauri 2 ACLs) + signed `BLAKE3/HMAC` tool receipts (`ADR-029`)*, (3) *4-tier epistemic RAG quarantine (`ContextTrustTier`) + AST self-healing OpenWiki*, and (4) *Vendor-neutral routing + decontaminated pure-Rust QLoRA (`HeldoutFirewall` + `oMLX`)*.
3. **Upgrade `<VoxPlayground />` to Own Multi-Target Projection Completely:**
   - **Where:** `docs/src/index.mdx:116-120` (`## What the compiler produces`) and `docs-astro/src/components/VoxPlayground.astro` + `docs-astro/src/data/playground/`.
   - **Why:** Adding a Svelte 5 Runes + Tauri 2 `Channel<T>` preset/output tab captured from `examples/golden/svelte_tauri_workbench/workbench.vox` lets `<VoxPlayground />` prove **both** verified codegen stacks (`React 19 + Axum` and `Svelte 5 + Tauri 2`) in one interactive artifact, justifying zero repetition anywhere else on `/`.
4. **Update Playwright Frontpage Gates (`docs-astro/tests/suite-portal-showcase.spec.ts`):**
   - **Where:** Update lines `162-179` (`vox-core-subsystems-carousel` → `vox-inside-codex`), lines `205-210` (`schema-fragmentation.webp` removal), and lines `374-384` (enforce `SINGLE-DEMO-01` count ceilings `<= 1` across multi-target projection, `hollow-handler`, and `82.0%` benchmark mentions).
