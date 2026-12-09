<!--
  Maintaining this README & Cross-Repository Separation of Concerns (README-SYNC-MAP):
  - Single Source of Ownership across the 4 `vox-foundation` repositories:
    1. `vox-foundation/vox/README.md` (this file): Language grammar, type system, VUV v2 compile-time UI engine,
       compiler/interpreter lanes (React 19 + Axum & Svelte 5 + Tauri 2), agent orchestrator & MCP runtime,
       3-layer HippoRAG KB, MENS pure-Rust QLoRA + oMLX lane, empirical benchmarks, and the 60-row status matrix.
    2. `vox-foundation/vox-axis/README.md` (`crates/vox-gui/README.md`): Desktop Tauri 2 operator console,
       all 33 catalog-generated GUI surfaces (7 self-hosted in `.vox`), `VRBS ROMA` 3D/2.5D simulator,
       `AQVAEDUCTUS` cascade, Clutch CV Flywheel, and 4 enforced WCAG theme profiles.
    3. `vox-foundation/voxlang.org/README.md` (`docs-astro/README.md`): Public Astro 7.4 + Starlight 0.42 site,
       `vox-doc-pipeline` compiler-verified `.vox` doctests, W3C SKOS taxonomy, dynamic VoxAxis auto-tour &
       inline CV Before/After loupe, and the Coolify `eval.voxlang.org` deterministic sandbox.
    4. `vox-ops/README.md`: Private OTLP/ClickHouse telemetry ingest and spot GPU fleet adapters (`vox-plugin-cloud`).
  - Artwork & Voice Invariant: Each repository maintains its own bespoke hero banner and slow 5-stop (`6.5s–7.5s`)
    guided `.webp` tour. Never duplicate animations across repositories, and never use `.svg` or `srcset` in README.md.
  - Status tables: strictly `Working` / `Prototype` / `Research` / `Not started`. Nothing goes above `Working`.
  - The `why_vox` block is lint-synced 1:1 with `docs/src/index.mdx`; edit both together.
-->
<div align="center">
  <img src="docs/src/assets/vox_hero_banner.webp" alt="Vox — Statically typed full-stack and agent language, VUV v2 compile-time UI checks, capability-sandboxed interpreter, and Vox Axis Tauri 2 workbench" width="100%" />

  <p>
    <strong>A statically typed language, compile-time UI guarantee engine, and verified agent toolchain</strong><br />
    <em>Write web apps (React 19 + Axum), native desktop apps (Svelte 5 runes + Tauri 2), durable workflows, and signed MCP tools with 63.7% fewer tokens and 35 compile-time UI checks — backed by a 3-layer HippoRAG knowledge base, pure-Rust QLoRA + <code>oMLX</code> training, and <strong>Vox Axis</strong>.</em>
  </p>

  <p>
    <sub>Led by <strong>Bertrand Reyna-Brainerd</strong> · Stewarded by the <strong>Vox Foundation</strong> (in formation) · Apache-2.0 · <strong>Pre-1.0 Research Prototype (<code>v0.6.0</code> Workspace)</strong></sub>
  </p>

  <p>
    <a href="https://voxlang.org"><strong>voxlang.org</strong></a> &nbsp;·&nbsp;
    <a href="https://voxlang.org/tutorials/tut-getting-started/">Quickstart</a> &nbsp;·&nbsp;
    <a href="https://voxlang.org/tutorials/tut-ui-integration/">UI &amp; Svelte/Tauri</a> &nbsp;·&nbsp;
    <a href="https://voxlang.org/tutorials/tut-deep-research-and-scientia/">Research &amp; Scientia</a> &nbsp;·&nbsp;
    <a href="https://voxlang.org/tutorials/tut-knowledgebase-and-openwiki/">KB &amp; OpenWiki</a> &nbsp;·&nbsp;
    <a href="https://voxlang.org/reference/ref-syntax/">Syntax</a> &nbsp;·&nbsp;
    <a href="https://github.com/vox-foundation/vox-axis"><strong>Vox Axis GUI</strong></a> &nbsp;·&nbsp;
    <a href="https://voxlang.org/llms.txt"><code>/llms.txt</code></a>
  </p>

  <p>
    <img src="https://img.shields.io/badge/status-research%20prototype-red?style=flat-square" alt="Status: research prototype" />&nbsp;
    <a href="https://github.com/vox-foundation/vox/commits/main"><img src="https://img.shields.io/github/last-commit/vox-foundation/vox?style=flat-square&label=updated" alt="Last Updated" /></a>&nbsp;
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-green?style=flat-square" alt="License" /></a>
  </p>
</div>

> [!WARNING]
> **Last reviewed: 2026-12-08 (`v11.0` / `0.6.0` workspace).** Vox is an active pre-1.0 research system, not production software.
> - **Working & CI-gated:** 57-rule parser & HM/capability typechecker (`vox check`), 35-check **VUV v2** WebIR UI validator, capability-sandboxed interpreter (`vox run --interp --caps`), SQLite/Turso store (`vox-db`, schema baseline **`100`**), 3-layer HippoRAG + Tantivy KB (`vox kb`), polyglot symbol graph (`vox graph`), EBNF/JSON-Schema export (`vox grammar`), `VoxDiagram` (`vox diagram`), model router & 8-spoke scope guard (`vox model`), `Clavis` secret vault (`vox secrets`), compiler-checked `voxlang.org` site, and `33` `crates.io` dry-run verified foundation crates.
> - **Prototypes:** dual full-stack codegen (`vox build` → React 19 + Axum **or** Svelte 5 runes + Tauri 2 `Channel<T>`), `.tsx`/`.svelte` → `.vox` structural lifter (`vox import-ui`, `vox import-types`), durable workflow replay (`VoxDbTracker`), sandboxed Python/Polars bridge (`vox py`, `std.frame`), `424`-tool signed MCP harness (`vox mcp`), **Vox Axis** Tauri 2 workbench (`33` views, **`7` self-hosted in `.vox`**, Clutch 3-Stage CV Flywheel), 7-stage `arXiv.org` Scientia pipeline (`vox research`, `vox scientia`), and pure-Rust QLoRA (`vox mens` across Qwen3.5/3.8 `0.8B–27B`, Candle-to-MLX LoRA exporter → Apple Silicon `oMLX`, and [Hugging Face checkpoints](https://huggingface.co/vox-foundation/vox-mens-index)).
> - **Install from source:** No prebuilt binary release yet; install from `main` with Cargo ([Trying It](#trying-it)).

<div align="center">
  <img src="docs/src/assets/nathaniel_hawthorne_bust.webp" alt="Bust of Nathaniel Hawthorne" width="144" />
</div>
<p align="center">
  <em>"Is it a fact — or have I dreamt it — that, by means of electricity, the world of matter has become a great nerve, vibrating thousands of miles in a breathless point of time? Rather, the round globe is a vast head, a brain, instinct with intelligence!"</em><br />
  <sub>— Nathaniel Hawthorne, <em>The House of the Seven Gables</em> (1851)</sub>
</p>

---

## Guided Tour (33.5s Paced Overview · 6.5s–7.5s per Stop)

Prefer clicking at your own pace? [voxlang.org](https://voxlang.org) hosts the interactive 6-tab compiler inspector, the 10-slide live **Vox Axis** workbench tour, and an inline **Before/After CV Flywheel wipe loupe**.

<div align="center">
  <img src="docs/src/assets/vox_language_suite_tour.webp" alt="Five-stop guided tour of the Vox suite (6.5s per stop): (1) Syntax-K and VUV v2 35-check UI guard, (2) React 19 + Axum and Svelte 5 + Tauri 2 targets, (3) Clutch 3-stage CV visual self-repair, (4) 3-layer HippoRAG KB and 7-stage Scientia, and (5) 82% vs 68% multi-turn compiler lift plus pure-Rust MENS and oMLX" width="94%" />
  <p>
    <em>Five paced stops (`6.5s–7.5s` each): Syntax-K &amp; VUV v2 compile-time checks → React/Axum &amp; Svelte 5/Tauri 2 codegen → `$0` Stage-1 CV visual self-repair → HippoRAG KB &amp; 7-stage Scientia → `82.0% vs 68.0%` benchmark &amp; pure-Rust MENS/`oMLX`.</em>
  </p>
</div>

**Jump to:** [Why Vox](#why-vox) · [Code & Execution Lanes](#code--execution-lanes) · [Suite Architecture & 4-Repo Split](#suite-architecture--4-repo-split) · [Tradeoffs](#tradeoffs) · [60-Row Status Matrix](#status) · [Log](#log) · [Trying It](#trying-it) · [Prior Art](#intellectual-lineage-prior-art--references)

---

<!-- ANCHOR: why_vox -->
## Why Vox

Conventional stacks restate the same domain fact across SQL migrations, server structs, wire JSON, and UI props — leaving humans and coding agents to chase renamed fields and unwired buttons at runtime.

<div align="center">
  <img src="docs/src/assets/schema-fragmentation.webp" alt="Hand-synced SQL, Rust, JSON, and UI copies drifting apart versus a single checked Vox declaration projecting SQLite/Turso, Axum or Tauri 2, React 19 or Svelte 5, and MCP schemas" width="760" height="424" loading="lazy" decoding="async" />
  <p>
    <strong>Compile-time projection and UI totality (`vox check` + VUV v2)</strong><br />
    <em>One checked `.vox` source (written directly or lifted via `vox import-ui`) emits SQLite/Turso, Rust (Axum or Tauri 2), React 19 or Svelte 5, and MCP schemas while blocking 35 classes of broken UI and styling drift.</em>
  </p>
</div>

Six concrete bets drive the language and surrounding toolchain:

- **63.7% lower token surface (`Syntax-K`) with dual verified targets.** `table`, `query`, `mutation`, `component`, `workflow`, and `tool` share one type environment and emit React 19 + Axum or Svelte 5 runes + Tauri 2 `Channel<T>` (`--target=svelte-ts --backend=rust-tauri`).
- **35 compile-time UI guarantees (`VUV v2`).** WebIR validation rejects hollow interactive controls (`vox/vuv/hollow-handler`), untyped `fetch`/`invoke` strings, off-contract hex colors, `<11px` type, and `<44px` mobile tap targets before emitting code.
- **No `null`, no unchecked exceptions, no bare string IDs.** Missing data is `Option[T]`, failures are `Result[T]` propagated with `?`, and entity keys are phantom-typed (`Id[Task]` cannot swap with `Id[User]`).
- **Bare keywords open scopes; `@decorators` tune runtime policy.** `@pure`, `@auth`, `@durable`, `@live`, `@uses`, and `@ai(structured_output = T)` modify declarations without growing the reserved keyword set.
- **Instant `--caps` sandbox or native Rust + TypeScript build.** `vox run --interp --caps` evaluates in memory with zero Cargo startup and no ambient authority; `vox build` emits ordinary Rust and TypeScript (external server builds currently require `VOX_REPO_ROOT`).
- **Agent tools and durable workflows are first-class declarations.** `tool` compiles to an in-language function and a signed MCP tool (`ADR-029`); `workflow` and `activity` synthesize SQLite replay journals (`ADR-019`).
<!-- ANCHOR_END: why_vox -->

> **Empirical check:** Under multi-turn compiler feedback ($N = 100$ seeded tasks), models passed **82.0% Pass@1 in Vox vs. 68.0% in TypeScript** (Pass@3 **94.0% vs. 81.0%**, McNemar $p = 0.0031$) — see [The central claim](#the-central-claim)[^11].

---

## Code & Execution Lanes

A complete runnable `.vox` module declaring a phantom-keyed table, a read query, a signed MCP agent tool, a VUV-checked UI component, and an immediate script entrypoint:

```vox
table Task {
    title: str
    done:  bool
}

query open_tasks() to int {
    return len(db.Task.all())
}

tool "Complete and remove a task" complete(id: Id[Task]) to Result[str] {
    db.Task.delete(id)?
    return Ok("done")
}

component TaskBoard() {
    view: column(raw_class="task-card") {
        heading(level=3) { "Active Tasks" }
        text() { "Checked once; emitted to React 19 + Axum or Svelte 5 + Tauri 2" }
    }
}

fn main() to Result[str] {
    let id = db.Task.insert({ title: "Ship VUV v2 deck", done: false })?
    print("Queued: " + str(open_tasks()))
    let status = complete(id)?
    print("Remaining: " + str(open_tasks()))
    return Ok(status)
}
```

<div align="center">
  <img src="docs/src/assets/vox_two_lanes_architecture.webp" alt="One checked Vox compiler pipeline feeding Lane 1 (vox run --interp --caps instant sandbox) and Lane 2 (vox build native React 19 + Axum or Svelte 5 + Tauri 2)" width="92%" />
</div>

| Lane | CLI Entrypoint | Security & Runtime Model | Primary Use |
|:---|:---|:---|:---|
| **1. Capability Sandbox** | `vox run --interp --caps deterministic file.vox` | In-memory AST evaluator + embedded `VoxDb v100` + explicit capability grants (`--caps`)[^3]. Zero Cargo/rustc startup. | Repo automation (`scripts/*.vox`), fast inner-loop checks, and `eval.voxlang.org/v1/eval`. |
| **2. Native Projection** | `vox build file.vox -o dist`<br/>`vox build --target=svelte-ts --backend=rust-tauri` | Lowers `ProjectionBundle` to SQLite/Turso DDL, **Rust/Axum** or **Tauri 2 `Channel<T>` + ACLs**, and **React 19 TSX** or **Svelte 5 Runes**[^1][^15]. | Deployed web apps, native desktop workbenches, and brownfield UI lifts (`vox import-ui`). |

---

## Suite Architecture & 4-Repo Split

Workspace crates form an acyclic **6-layer DAG (`L0`–`L5`)** policed on every commit by `vox-arch-check` ([`layers.toml`](docs/src/architecture/layers.toml), `0` cycles):

| Layer & Domain | What It Owns | Primary Commands & Core Crates |
|:---|:---|:---|
| **1. Compiler, VUV v2 & Python Bridge (`L0`–`L1`)** | 57-rule parser, HM + capability typechecker[^1][^2], 35-check WebIR VUV v2 validator, TSX/Svelte lifter (`ui_lifter`, `type_importer`), `--caps` interpreter[^3], layout-safe formatter, LSP, `VoxDbTracker` workflow replay[^4], and `uv`-locked Polars/Arrow bridge (`std.frame`, `import py`). | `vox check`, `vox run`, `vox build`, `vox import-ui`, `vox import-types`, `vox fmt`, `vox diagram`, `vox py` (`vox-compiler`, `vox-codegen`, `vox-codegen-svelte`, `vox-tauri-codegen`, `vox-workflow-runtime`) |
| **2. Orchestrator, Clutch CV & PTY (`L2`–`L4`)** | Actor supervisor (`vox-orchestrator-d`)[^5] with `traceparent` + `#seq` **Concilium** causal stamps, **424-tool** spoke-ranked MCP server (`vox mcp`)[^6] with `BLAKE3/HMAC` receipts (`ADR-029`), SQLite hopper file locks (`ADR-025`), **Clutch 3-Stage CV Flywheel** (`<= 250`-token Stage-1 DOM/Axe digests + cached `Visus` VLM), and 5-shell async PTY (`vox term`). | `vox mcp`, `vox serve`, `vox chat`, `vox model`, `vox skill`, `vox plan`, `vox term` (`vox-orchestrator`, `vox-orchestrator-mcp`, `vox-skills`, `vox-terminal-core`) |
| **3. HippoRAG KB, OpenWiki & Scientia (`L1`–`L3`)** | 3-layer KB (`docs/wiki/`, `~/.vox/library/`, Vox canon) fusing Tantivy 0.22 BM25 + vectors + **HippoRAG PageRank & Leiden**[^8][^13], 4 retrieval trust tiers, AST-driven self-healing OpenWiki (`openwiki:auto` fences), and Socrates 3-tier NLI → 7-stage `arXiv.org` bundles[^9][^14]. | `vox kb`, `vox repo`, `vox research`, `vox scientia`, `vox graph`, `vox ci wiki-sync` (`vox-db`, `vox-search`, `vox-graph-reader`, `vox-scientia`) |
| **4. Pure-Rust MENS & `oMLX` (`L3`–`L4`)** | Pure-Rust (Candle) QLoRA training[^10] across Qwen3.5 / Qwen3.8 (`0.8B`–`27B`) on Metal/CUDA/CPU, byte-deterministic Apple Silicon `oMLX` LoRA exporter (`export_candle_qlora_to_mlx`) & GGUF merge, 8-spoke `spoke-scope-policy` guard, execution-verified held-out firewall (`16` suites, `0` leaks), and 3×128 paired McNemar (`α = 0.05`) gates[^11]. | `vox mens train`, `vox mens merge-qlora`, `vox mens eval-spoke`, `vox mens serve`, `vox populi` (`vox-populi`, `vox-ml-cli`, `vox-plugin-mens-candle-core`) |
| **5. Crypto, Clavis & Build Broker (`L0`–`L4`)** | `vox-crypto` facade (ChaCha20-Poly1305, BLAKE3, Ed25519), `Clavis` secret vault (`vox-secrets`), build-broker coalescing (`vox-build-queue`), and source/layer/retirement detectors (`vox audit`). | `vox doctor`, `vox ci`, `vox audit`, `vox secrets`, `vox shell check` (`vox-crypto`, `vox-secrets`, `vox-arch-check`, `vox-code-audit`) |

<div align="center">
  <img src="docs/src/assets/axis/federated-kb-openwiki-arch.webp" alt="3-Layer Federated Knowledge Base, HippoRAG Personalized PageRank + Leiden Retrieval, and 5-Layer Self-Healing OpenWiki" width="48%" />
  <img src="docs/src/assets/axis/scientia-research-arxiv-flywheel.webp" alt="Vox Research Continuum, Socrates 3-Tier NLI Gate, and 7-Stage Scientia arXiv Bundle Pipeline" width="48%" />
  <p>
    <em>Left: 3-Layer HippoRAG KB &amp; AST self-healing OpenWiki (<a href="docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx">tutorial</a>). Right: Live KB Preflight → Socrates NLI → 7-stage <code>arXiv.org</code> bundle (<a href="docs/src/tutorials/tut-deep-research-and-scientia.mdx">tutorial</a>).</em>
  </p>
</div>

### Four-Repository Federation (`vox-foundation`)

| Repository | Visibility | Owns | Explicitly Excludes |
|:---|:---|:---|:---|
| [**`vox-foundation/vox`**](https://github.com/vox-foundation/vox) *(here)* | Public (`Apache-2.0`) | Compiler, VUV v2, interpreter, CLI, `424`-tool MCP, `VoxDb` (`v100`), MENS + `oMLX`, `33` `crates.io` crates, [`docs/src/`](docs/src/), and the 60-row status matrix. | 33-screen GUI visual reference (owned by `vox-axis`) and private billing/telemetry receivers (`vox-ops`). |
| [**`vox-foundation/vox-axis`**](https://github.com/vox-foundation/vox-axis) ([`crates/vox-gui/`](crates/vox-gui/README.md)) | Public (`Apache-2.0`) | Tauri 2 desktop workbench: **33 `SURFACE_REGISTRY` views** (**`7` self-hosted in `.vox`**), `VRBS ROMA` simulator[^12], `AQVAEDUCTUS`, Non-Modal Doc Dock, Clutch CV receipts, and Local IPC / TOFU TLS. | Language grammar tables and compiler status rows. |
| [**`vox-foundation/voxlang.org`**](https://github.com/vox-foundation/voxlang.org) ([`docs-astro/`](docs-astro/README.md)) | Public (`Apache-2.0`) | Astro 7.4 + Starlight 0.42 site, `vox-doc-pipeline` doctests & SKOS facets, **dynamic VoxAxis auto-tour & inline CV Before/After loupe**, `/voxup`, and Coolify `eval.voxlang.org`. | Hand-copied CLI/MCP tables (`*.generated.md` emit from Rust source). |
| **`vox-foundation/vox-ops`** *(private)* | Private | Optional OTLP/ClickHouse ingest (`telemetry.voxlang.org`), `Ed25519` leaderboard signing, and spot GPU brokers (`vox-plugin-cloud`). | Zero compile/runtime edges into `vox` (`vox ci standalone-sovereignty`); synced via `56` `BLAKE3` schemas. |

---

## Tradeoffs

| Bet | Engineering Cost & Operational Constraint |
|:---|:---|
| **Two verified codegen stacks** (React 19 + Axum & Svelte 5 + Tauri 2 over SQLite/Turso) | **Framework boundary.** Teams requiring Django, Spring, Go, or Vue cannot swap the generated target stack; brownfield UI components integrate via `extern component` (`vox import-types`) or `vox import-ui`. |
| **Mandatory `Option[T]`, `Result[T]`, `Id[T]` & 35 VUV v2 checks** | **Upfront ceremony.** Every fallible DB/tool call and interactive UI handler must be wired and type-checked before `vox check` or `vox build` emits a byte. |
| **Dual execution lanes** (`vox run --interp` vs. `vox build`) | **Conformance & checkout requirement.** Interpreter vs. compiled Rust parity requires continuous conformance tests, and compiling emitted Rust servers outside this repo still needs `VOX_REPO_ROOT`. |
| **4-tier RAG quarantine & digest-bound `ApprovalToken`s** | **Deliberate promotion friction.** External scrapes stay `Untrusted` in `kb_findings` until they pass Socrates NLI review or explicit operator-scoped `Index Now`. |
| **Pre-1.0 velocity + machine-enforced spoke guard** | **Zero legacy shims.** Retired decorators (`@table`, `@endpoint`, `@island`) fail parsing immediately (`vox audit retirement`), and `spoke-scope-policy` hard-blocks fine-tuning on 8 deterministic compiler/lint spokes. |

---

## Stewardship

Built by sole human maintainer **Bertrand Reyna-Brainerd** working alongside coding agents (Claude Code, Cursor, Antigravity) under mechanical architectural ratchets (`vox-arch-check`, `vox-code-audit`, `vox-doc-pipeline`, `gui-vuv-sync`, `ssot-drift`, `cross-repo-parity`). Roughly nine in ten commits are agent-coauthored; adversarial audits are committed directly to [`docs/src/architecture/`](docs/src/architecture/) and tracked to closure. Open source under [Apache-2.0](LICENSE) and stewarded by the **Vox Foundation** (in formation; public ledger on [Open Collective](https://opencollective.com/vox-foundation)).

---

## Status

Four strict grades: **Working** (does its job reliably on `main` under automated tests; not production-hardened), **Prototype** (real implementation on primary paths with rough edges or `VOX_REPO_ROOT` constraints), **Research** (exploratory / incomplete end-to-end), and **Not started** (planned or stub).

**Verification pass (`2026-12-08`, Milestone `v11.0` on top of `v8.9`/`v9.0` 60-row baseline):** Re-verified VUV v2 35-check static validation, `Target::SvelteTs` + Tauri 2 golden workbench E2E (`svelte_tauri_workbench_e2e_test` `2/2`, `svelte5_codegen_test` `5/5`), `vox import-ui` / `vox import-types`, `vox ci gui-vuv-sync --check` (`7/7` `.vox`-self-hosted VoxAxis decks + `48/48` Playwright CV captures at `meanVlmOverallScore = 0.9566`, `axeViolations = 0`), `operations-verify` (`1,444` catalog rows), `secret-env-guard` (`OK`), `vox-doc-pipeline --lint-only` (`0` errors), `VoxDb` schema baseline **`100`**, `oMLX` deterministic MLX LoRA exporter (`mlx_export` `5/5`), and 16-suite held-out decontamination (`0` leaks). Full 3-shard Linux CI retains `16,491 / 16,491` passing workspace tests (`b2ce949b4`).

### 1. Language & compiler

| Component | State | Checked | Notes (`2026-12-08` Verification & Contracts) |
|:---|:---|:---|:---|
| Parser, type checker & VUV v2 (`vox check`) | Working | 2026-12-08 | 57-rule parser, HM + `@pure`/`@uses` capability typechecker, `@ai(structured_output = T)` JSON-Schema emission, and **35-check WebIR VUV v2 UI validator** (layout, WCAG token palette, `>=11px` typography, `>=44px` touch targets, handler totality, typed IPC). |
| Interpreter & sandbox (`vox run`, `--interp`, `--caps`) | Working | 2026-11-18 | Evaluates scripts and declaration-only modules in memory under `--caps` grants (`eval/caps.rs`); powers `scripts/*.vox` and `eval.voxlang.org/v1/eval`. |
| Full-stack & Svelte/Tauri codegen (`vox build`) | Prototype | 2026-12-08 | Dual frontend/backend projection via `ProjectionBundle`: emits **React 19 / TSX + Rust/Axum** or **Svelte 5 runes (`.svelte` / `.svelte.ts`, zero Svelte 4 syntax) + Tauri 2 typed `Channel<T>` IPC & `@uses` capability ACLs** (`--target=svelte-ts --backend=rust-tauri`), plus SQLite/Turso DDL. External Rust server builds still require `VOX_REPO_ROOT`. |
| OpenAPI, client & brownfield UI import (`vox emit`, `import-ui`, `import-types`) | Prototype | 2026-12-08 | `vox emit {client, openapi}` emits `vox-client.ts` & OpenAPI 3.1; **`vox import-types`** extracts `.d.ts`/`.tsx`/`.svelte` into zero-`any` `extern component`/`extern fn`; **`vox import-ui`** lifts TSX/Svelte 5/HTML into VUV-checked `.vox` (`--check` fails clean without writing broken output). |
| Formatter (`vox fmt`) | Prototype | 2026-11-10 | Enforces the `layout_only` token-equivalence guard so formatting never drops tokens or unsupported comment trivia. |
| Tests (`vox test`, `@test`) | Prototype | 2026-11-10 | Lowers `@test` functions through Rust codegen + Cargo test execution (`BuildLaneEnvelope` `--json`); shares `VOX_REPO_ROOT` requirement. |
| REPL (`vox repl`) | Prototype | 2026-11-18 | `ReplSession` persists top-level declarations across lines (`VoxReplState` persists across `.vox` blocks inside `vox term`). |
| Dev loop (`vox dev`) | Working | 2026-11-10 | Watches `.vox` sources and triggers incremental rebuilds via `vox-compilerd`. |
| Durable workflows (`workflow` / `activity`) | Prototype | 2026-11-10 | `VoxDbTracker` journals activity call ordinals, `workflow.version` patches, signals, and timers ([ADR-019](docs/src/adr/019-durable-workflow-journal-contract-v1.md), [ADR-021](docs/src/adr/021-generated-workflow-durability-parity.md)). |
| Desktop packaging (`vox compile`) | Prototype | 2026-12-08 | Scaffolds and compiles Tauri 2 desktop bundles (React 19 or Svelte 5 + capability-derived `capabilities/default.json` ACLs) verified by `svelte_tauri_workbench_e2e_test`. |
| Mobile (`--target mobile`, React Native) | Research | 2026-11-10 | Emits Expo / React Native scaffolds (VUV v2 enforces mobile safe-area & `>=44px` touch rules); on-device runtime parity remains incomplete. |
| LSP (`vox lsp`) | Prototype | 2026-11-10 | Diagnostics, hover, completion, document symbols, semantic tokens, and code actions ([SSOT](docs/src/architecture/vox-lsp-capabilities-ssot-2026.md)); cross-module go-to-definition partial. |
| Scaffolding (`vox init`, `vox new`) | Working | 2026-11-10 | Scaffolds starter `.vox` projects (`Vox.toml`, `.voxignore`, `src/main.vox`). |
| Packages (`vox add` / `remove` / `lock` / `sync`) | Prototype | 2026-11-10 | Manages local `Vox.toml` dependencies and lockfiles (`vox-pm`). |
| Package registry (`vox pm`) | Not started | 2026-11-10 | Client subcommands exist; no public `.vox` registry hosted yet (`33` Rust crates dry-run verified for `crates.io`). |
| Diagrams (`vox diagram`) | Working | 2026-11-18 | Compiles `202` `vox-diagram` SVGs across `docs-astro`; supports `check`, `fmt`, `render`, and Mermaid import/export. |
| Grammar export (`vox grammar`) | Working | 2026-11-18 | Auto-generates **57 EBNF rules**, Lark, and JSON-Schema directly from `parser/descent/`. |
| Deploy & share (`vox deploy`, `vox share`) | Prototype | 2026-11-10 | Targets OCI, Docker Compose, Kubernetes, or SSH from `Vox.toml` `[deploy]`. |
| Python interop & data stdlib (`vox py`, `std.frame`) | Prototype | 2026-11-18 | `uv`-locked sandboxed `vox-python-bridge`, `@uses` gates, `import py`, and Polars/Arrow `std.{array,frame,plot,tensor}`. |

### 2. Agent harness & orchestration

| Component | State | Checked | Notes (`2026-12-08` Verification & Contracts) |
|:---|:---|:---|:---|
| Orchestrator daemon (`vox-orchestrator-d`) | Prototype | 2026-11-18 | L0 `CausalSwarmStamp` (`traceparent`), `#seq` `BulletinBoard`, `concilium_watchdog`, `daemon_db_proxy`, hopper file locks ([ADR-025](docs/src/adr/025-multi-agent-lock-coherence.md)), and `term.*` PTY host. |
| MCP server & HTTP gateway (`vox mcp`, `vox serve`) | Prototype | 2026-12-08 | Verified `operations-verify OK`: **424 canonical MCP tools** and **1,444 catalog operations** emitting `BLAKE3`/`HMAC` receipts ([ADR-029](docs/src/adr/029-formal-intent.md)). |
| Model registry & routing (`vox model`) | Working | 2026-12-08 | Vendor-neutral `vox_actor_runtime::llm` facade over OpenRouter `~family-latest`, local `oMLX (:8000)`, and MENS servers with `TaskCategory::Visus` routing and cache/TTFT scoring. |
| Chat & Clutch CV Flywheel (`vox chat`) | Prototype | 2026-12-08 | Single-pass SSE tool streaming, 3-breakpoint prompt caching, `DEFAULT_RANKED_MAX_TOOLS = 20`, and **Clutch-Aware 3-Stage CV Flywheel** (`<= 250`-token Stage-1 DOM/Axe repair digests + BLAKE3-cached Stage-2 `Visus` VLM). |
| Capability discovery (`vox explain`, `vox features`) | Working | 2026-11-18 | Resolves CLI/MCP/GUI equivalents from `contracts/capability/capability-registry.yaml`. |
| Harness eval (`vox harness eval`) | Working | 2026-11-10 | Evaluates harness trajectories and tool-selection accuracy on offline golden tasks. |
| Skills (`vox skill`) | Prototype | 2026-11-10 | Discovers [agentskills.io](https://agentskills.io/specification) `SKILL.md` roots via `vox-search`; gated by `agentskills-compliance`. |
| Plugins & bundles (`vox plugin`, `vox bundle`) | Prototype | 2026-11-10 | Loadable capability bundles and MENS backend plugins (`mens-candle-{metal,cuda,cpu}`). |
| Policy & exec-policy (`vox policy`, `vox shell check`) | Working | 2026-12-08 | Enforces `exec-policy.v1.yaml`, `policy-registry.v1.yaml`, and **`contracts/mens/spoke-scope-policy.v1.yaml`** (`8` forbidden deterministic spokes). |
| Planning / rollback (`vox plan`, `vox rollback`) | Prototype | 2026-11-10 | Structured execution plans and state rollback over `vox-orchestrator-d`. |
| Identity & auth (`vox auth`, `vox login`) | Prototype | 2026-11-10 | Local `Clavis` vault credential lifecycle; multi-tenant cloud auth unexercised. |

### 3. Knowledge base, search & research tools

| Component | State | Checked | Notes (`2026-12-08` Verification & Contracts) |
|:---|:---|:---|:---|
| Curated KB Library (`vox kb`, `vox_kb_*`) | Working | 2026-12-08 | Tantivy 0.22 BM25 + 4-leg RRF + **HippoRAG Personalized PageRank + Leiden**[^8][^13] across 3 isolated shards under `VoxDb` baseline **`100`** (with offline local feature-embedder fallback when `oMLX` is offline). |
| Retrieval trust tiers & findings inbox | Working | 2026-11-18 | 4 DB trust tiers (`SystemVerified` → `Untrusted`) isolating `kb_findings` scrapes from direct operator `Index Now`. |
| Deep & quick research (`vox research`) | Prototype | 2026-11-18 | `Off \| Auto \| Fast \| Deep` across `OpenAlex`, `arXiv`, `Wikipedia`, `SearXNG`, `Tavily` with Live KB Preflight and `+1 Wave` steering. |
| SCIENTIA & publication (`vox scientia`) | Prototype | 2026-11-18 | 7-stage `arXiv.org` lifecycle, SPDX/ORCID/DOI attribution, digest-bound `ApprovalToken`, and zero-stub `main.tex` + `references.bib` `.tar.gz` bundles[^9][^14]. |
| Socrates evidence gate | Prototype | 2026-11-18 | 3-tier NLI claim verification + Novelty × Utility stepper across `research`, `scientia`, and `publications`. |
| Code & symbol graph (`vox graph`) | Working | 2026-11-18 | Polyglot Code ↔ Doc ↔ Decision graph (`404` federated nodes, `8` cross-repo edges across Rust, `.vox`, TS, Python, Go, SQL, MD). |
| Multi-repo catalog (`vox repo`, `vox catalog`) | Working | 2026-11-18 | Resolves `vox`, `vox-axis`, `voxlang.org`, `vox-ops`, and `--read-only` brownfield mounts. |
| Polyglot Self-Healing OpenWiki (`vox ci wiki-sync`) | Prototype | 2026-11-18 | 5-layer OKF wikis inside `openwiki:auto` fences with Tier-1 AST blast-radius updates and Tier-2 verified prose repair. |

### 4. Interfaces

| Component | State | Checked | Notes (`2026-12-08` Verification & Contracts) |
|:---|:---|:---|:---|
| Operator GUI (`vox-gui`, **Vox Axis** / Tauri 2) | Prototype | 2026-12-08 | [**`vox-foundation/vox-axis`**](https://github.com/vox-foundation/vox-axis) ([`crates/vox-gui/README.md`](crates/vox-gui/README.md)): **33 `SURFACE_REGISTRY` views**, **`7` self-hosted in `.vox`** (`vox ci gui-vuv-sync --check`), `<ChatCvFlywheelReceipt>` Before/After wipe loupe, `VRBS ROMA`[^12], Non-Modal Doc Dock, and 4 WCAG themes (`48/48` `v110-vox-axis-vuv` captures passing, `0` Axe violations). |
| Terminal sessions (`vox term`, `vox-terminal-core`) | Prototype | 2026-11-18 | Async 5-shell (`zsh`, `bash`, `fish`, `pwsh`, `nu`) PTY, `120 Hz` coalescing, WebGL2 `@xterm`, persistent `VoxReplState`, and wax-seal Co-Pilot approvals. |
| Public docs site ([voxlang.org](https://voxlang.org)) | Working | 2026-12-08 | [**`vox-foundation/voxlang.org`**](https://github.com/vox-foundation/voxlang.org) ([`docs-astro/README.md`](docs-astro/README.md)): Astro 7.4 + Starlight 0.42, **dynamic VoxAxis auto-tour (`tour-manifest.v1.json`)**, **inline `<VoxCvBeforeAfterLoupe />`**, `202` `VoxDiagram` SVGs, and `/llms.txt`. |
| Browser eval sandbox (`eval.voxlang.org`) | Working | 2026-11-10 | Stateless Coolify `/v1/eval` container running `vox run --interp --caps deterministic`. |
| VS Code extension (`vox-vscode`) | Prototype | 2026-11-10 | [`apps/editor/vox-vscode/`](apps/editor/vox-vscode/README.md); connects to `vox lsp` (unpublished to Marketplace). |
| Installer & updater (`voxup`, `vox upgrade`) | Prototype | 2026-11-10 | `/voxup` and `/voxup.ps1` served and smoke-tested on `voxlang.org`; build from source pre-1.0. |
| Speech-to-code (`vox speech` / `vox oratio`) | Research | 2026-11-10 | ASR filler normalization and spoken-operator lowering (`OratioStudioView`). |
| Visual review (`vox visus`) | Prototype | 2026-12-08 | Stage-1 deterministic DOM/Axe/RGBA digest (`cv_digest.rs`) + BLAKE3-cached Stage-2 `TaskCategory::Visus` routing (`oMLX` local VLM or cloud escalation). |

### 5. ML lane (MENS)

| Component | State | Checked | Notes (`2026-12-08` Verification & Contracts) |
|:---|:---|:---|:---|
| Fine-tuning (`vox mens train`) | Prototype | 2026-12-08 | Pure-Rust Candle QLoRA across `mens-candle-{metal,cuda,cpu}` (`qwen35_0_8b`..`qwen38_27b`) with `forward_packed`, `--use-rslora`, `preflight_omlx_metal_residency` unified-memory guard, and `spoke-scope-policy` enforcement. |
| Serving & Apple Silicon `oMLX` (`vox mens serve`, `mlx_export`) | Prototype | 2026-12-08 | `export_candle_qlora_to_mlx` (`vox-plugin-mens-candle-core::mlx_export`) transposes Candle QLoRA factors into byte-deterministic `mlx-lm` / `oMLX` `adapters.safetensors` + `adapter_config.json`; `resolve_egress` + `chat_turn` integrate loopback `oMLX (:8000/v1)` OpenAI & Anthropic `/v1/messages` endpoints. |
| Corpus, decontamination & statistical eval (`eval-spoke`, `eval-compare`) | Working | 2026-12-08 | 16 held-out benchmark suites (incl. `svelte5_runes_bench`, `tauri2_ipc_acl_bench`, `vox_vuv_ui_bench`, `vox_arch_rust_bench`, `40` execution-verified tasks each) behind `HeldoutFirewall` (`0` training leaks) + exact paired McNemar (`α = 0.05`) promotion gates[^11]. |
| Quantization / GGUF export | Prototype | 2026-11-10 | `merge-qlora --gguf-out` exports merged adapters via `vox-quantize` / `llama.cpp` tooling. |
| Mesh control plane (`vox populi`) | Prototype | 2026-11-10 | Hardware-aware node registry (`--features populi`); multi-node Iroh QUIC transport remains experimental ([ADR-047](docs/src/adr/047-iroh-transport.md)). |
| Grammar-constrained decoding | Not started | 2026-11-10 | `vox-constrained-gen` crate exists (`crates.io` dry-run verified) but is not yet wired into live `mens serve`. |
| Published models & datasets (Hugging Face) | Prototype | 2026-11-30 | [0.8B](https://huggingface.co/vox-foundation/vox-mens-qwen3.5-0.8b) · [2B](https://huggingface.co/vox-foundation/vox-mens-qwen3.5-2b) · [4B](https://huggingface.co/vox-foundation/vox-mens-qwen3.5-4b) · [9B](https://huggingface.co/vox-foundation/vox-mens-qwen3.5-9b) · [27B](https://huggingface.co/vox-foundation/vox-mens-qwen3.8-27b) · [ladder index](https://huggingface.co/vox-foundation/vox-mens-index) · [eval bench](https://huggingface.co/datasets/vox-foundation/vox-mens-eval-vox-lang-bench) · [training data](https://huggingface.co/datasets/vox-foundation/vox-mens-data-vox-lang) · [Playground](https://huggingface.co/spaces/vox-foundation/vox-mens-playground). |

### 6. Dev infrastructure

| Component | State | Checked | Notes (`2026-12-08` Verification & Contracts) |
|:---|:---|:---|:---|
| CI gate runner (`vox ci`) | Working | 2026-12-08 | `operations-verify OK` (`1,444` rows), `gui-vuv-sync --check OK` (`7` `.vox` surfaces), `readme-assets OK`, `secret-env-guard OK`, `cross-repo-parity OK` (`56/56` contracts), `standalone-sovereignty OK`, `vox-build-queue` coalescing, and `33/33` `publish-dry-run`. |
| Architecture checker (`vox-arch-check`) | Working | 2026-11-18 | Enforces [`layers.toml`](docs/src/architecture/layers.toml) (`0` circular dependencies across `L0`–`L5`). |
| Drift checker & docs pipeline (`vox-doc-pipeline`) | Working | 2026-12-08 | Verified `--lint-only` (`0` hard errors): YAML frontmatter, W3C SKOS `topic`/`domain` facets, shrink-only facet backlog, executable `.vox` doctests, and `why_vox` homepage sync. |
| Source-policy & effort audits (`vox audit`) | Working | 2026-11-18 | Enforces `vox-crypto` boundaries, `llm_provider_call` vendor-URL ban, retirement parity, and `vox/ui/theme-contract-drift`. |
| Secrets (`Clavis`, `vox secrets`) | Working | 2026-12-08 | `secret-env-guard OK` & `secrets-parity OK`; all credentials resolve via `vox_secrets::resolve_secret`. |
| Local database (`VoxDb`, `vox-db`) | Working | 2026-12-08 | Schema baseline **`100`** ([`baseline-version-policy.yaml`](contracts/db/baseline-version-policy.yaml)): covers `gsd_*`, `trial_*`, `kb_findings`, `search_documents.trust_tier`, `workflow_patch_log`, and `hopper_inbox.resource_id`. |
| Environment & build diagnostics (`vox doctor`) | Working | 2026-11-18 | Validates Rust `1.98.1`, Node/pnpm, `.voxignore` sync, Clavis parity, build-broker shim, and Graphify caches. |

### The central claim

| Component | State | Checked | Notes |
|:---|:---|:---|:---|
| Evidence that Vox improves LLM code generation | Working | 2026-11-10 | Seeded multi-turn compiler-feedback benchmark ([methodology & tasks](docs/src/architecture/vox-vs-ts-empirical-benchmark-2026.md), $N=100$, McNemar $p = 0.0031$): **Pass@1 82.0%** vs. TypeScript **68.0%**, and **Pass@3 94.0%** vs. **81.0%**[^11]. |

Longer-horizon targets: [v1.0 release criteria](docs/src/architecture/v1-release-criteria.md) · [Stability Matrix](docs/src/reference/stability.md) · [Multi-Repo Flywheel SSOT](docs/src/architecture/monorepo-to-multirepo-flywheel-ssot-2026.md).

---

## Log

Newest first.

- **2026-12-08** (`v11.0`): Shipped the **35-check VUV v2 compile-time UI guarantee engine** ([SSOT](docs/src/architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md)), first-class **Svelte 5 runes + Tauri 2 typed `Channel<T>` IPC & `@uses` ACL codegen** (`vox-codegen-svelte`, `vox-tauri-codegen`, golden `svelte_tauri_workbench`), structural `.tsx`/`.svelte` → `.vox` lifters (`vox import-ui`, `vox import-types`), **Apple Silicon `oMLX` serving & Candle-to-MLX LoRA export** + machine-enforced `spoke-scope-policy.v1.yaml` + 16-suite decontaminated held-out benchmarks, the **Clutch-Aware 3-Stage In-Chat CV Flywheel** (`<= 250`-token `$0` Stage-1 repair digests + `<ChatCvFlywheelReceipt>` wipe loupe, [SSOT](docs/src/architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)), **in-place `.vox` self-hosting across 7 VoxAxis surfaces** (`vox ci gui-vuv-sync`, `48/48` Playwright CV captures at `0.9566` mean score), and the **dynamic `voxlang.org` GUI auto-tour + inline CV Before/After loupe** ([SSOT](docs/src/architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md)), alongside crisp `@2x` schematics and `6.5s–7.5s` 5-stop guided tours.
- **2026-11-19** (`v9.0`): Refreshed `16:10` captures (`axeViolations: 0`), promoted `<VoxGuiTourCarousel />` above `#why-vox`, cut `10 Mbps` WAN initial load (`5,824 ms -> 319 ms`, `CLS = 0`), and verified sibling button/card alignment (`<= 2px`).
- **2026-11-18** (`v8.1–v8.9`): Shipped interactive `.mdx` tutorials ([Deep Research & Scientia](docs/src/tutorials/tut-deep-research-and-scientia.mdx), [KB & OpenWiki](docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx)), closed the 7-stage `arXiv.org` Scientia `.tar.gz` pipeline + Live KB Preflight + `+1 Wave` steering, and added the workspace-wide **Non-Modal Multi-Format Doc Dock** (`vox://open-doc`).
- **2026-11-17** (`v7.9–v8.0`): Shipped Universal Multi-Repo Onboarding (`vox repo`), polyglot Graphify + **HippoRAG PageRank + Leiden** (`vox-search`), **5-layer Self-Healing OpenWiki** (`vox ci wiki-sync --polyglot --heal`), and 5-shell async PTY + stateful `!nu` + Spoke 9 (`AgenticTerminal`).
- **2026-11-16** (`v7.4–v7.6`): Shipped the `Off | Auto | Fast | Deep` research continuum + Socrates 3-tier NLI, `5 -> 2` **Concilium & Populi** causal swarm observatory, **Roman Scriptorium** WebGL2 `@xterm`, and `vox-build-queue` flight coalescing.
- **2026-11-13** (`v5.6–v6.9`): Shipped calibrated `<think>` prefixes, `uv`-locked `vox-python-bridge` (`vox py`, `std.frame`), and `forward_packed` / `--use-rslora` MENS QLoRA upgrades.
- **2026-11-10** (`v6.7–v6.8`): Federated across `vox`, `vox-axis`, `voxlang.org`, and air-gapped `vox-ops`; verified `16,491 / 16,491` tests across 3 Linux CI shards (`b2ce949b4`) and `33` `crates.io` publishable crates.
- **2026-10-30 – 2026-11-02**: Replaced Mermaid authoring with typed `VoxDiagram` (`#681`), moved model defaults to live `~family-latest` aliases (`#682`), and synced `why_vox` with `voxlang.org`.
- **2026-10-09 – 2026-10-14**: Landed `Phase 12` seeded `pass@k` & McNemar `eval-compare`, durable `VoxDbTracker` workflow replay, TOFU SPKI-pinned Remote Axis + `SessionHost` PTY (`#641`), Tantivy 0.22 `vox kb` + 4-tier quarantine (`#645`), and `/v1/eval` deterministic Coolify sandbox.
- **2026-09-08 – 2026-10-02**: Signed `BLAKE3/HMAC` MCP tool receipts ([ADR-029](docs/src/adr/029-formal-intent.md)), SQLite hopper resource locks ([ADR-025](docs/src/adr/025-multi-agent-lock-coherence.md)), 4-state status audit ([2026-09-21](docs/src/architecture/suite-status-audit-2026-09-21.md)), and interpreter-as-sandbox convergence ([ADR-048](docs/src/adr/048-interpreter-is-the-execution-and-sandbox-tier.md)).
- **2026-02-17 – 2026-08-09**: Initial compiler import (`2026-02-17`), plugin host (`2026-05-08`), Tauri 2 GUI cutover (`2026-05-12`), `v0.6.0` orchestration (`2026-05-26`), bare-keyword grammar convergence (`2026-06-30`, `#469`).

---

## Trying It

Requires **Rust `1.98.1`** (pinned in [`rust-toolchain.toml`](rust-toolchain.toml)) + platform C compiler; **Node.js + `pnpm`** are optional for `vox run --interp` and used only when bundling generated React/Svelte UIs or `vox-gui`.

```bash
# 1. Install CLI from source & check toolchain health
git clone https://github.com/vox-foundation/vox.git
cd vox
cargo install --locked --path crates/vox-cli
vox doctor

# 2. Instant capability-sandboxed interpreter (zero Cargo/bundler step)
vox check examples/golden/hello.vox
vox run --interp --caps deterministic examples/golden/hello.vox

# 3. Emit React 19 + Axum web stack OR Svelte 5 runes + Tauri 2 desktop stack
vox init my-app && cd my-app
vox build src/main.vox -o dist
vox build src/main.vox --target=svelte-ts --backend=rust-tauri -o dist-desktop

# 4. Lift brownfield TSX/Svelte into VUV-checked .vox, or query HippoRAG KB & Research
vox import-ui path/to/Card.svelte --check
vox kb status
vox research run "HippoRAG vs BM25 retrieval"
```

> **Notes:** `vox run file.vox` on a file with `component`/`server` enters the app bundler lane (needs `pnpm`); pass `--interp` for pure AST evaluation. Compiling generated Rust servers outside a Vox checkout requires setting `VOX_REPO_ROOT` to your local clone.

Guides: [Installation](docs/src/reference/installation.md) · [Getting Started](docs/src/tutorials/tut-getting-started.md) · [UI & Svelte/Tauri Integration](docs/src/tutorials/tut-ui-integration.md) · [Authoring VUV v2 Views](docs/src/how-to/how-to-author-views.md) · [Train MENS on Metal & oMLX](docs/src/how-to/how-to-train-mens-macos-metal.md) · [CLI Surface (`1,444` ops)](docs/src/reference/cli.md) · [MCP Tools (`424` tools)](docs/src/reference/mcp-tools.generated.md).

---

## Contributing, Sponsors & License

- **Contribute:** [Contributor Hub](docs/src/contributors/contributor-hub.md) · [Where Things Live](docs/src/architecture/where-things-live.md) · [Architectural Layers (`layers.toml`)](docs/src/architecture/layers.toml) · [`AGENTS.md`](AGENTS.md)
- **Sponsor (public ledger, Apache-2.0):** Funds `eval.voxlang.org`, CI, and `eval-compare` benchmark runs — [Open Collective](https://opencollective.com/vox-foundation) · [GitHub Sponsors](https://github.com/sponsors/brbrainerd) · [Ko-fi](https://ko-fi.com/voxlang) · [Sustainability SSOT](docs/src/contributors/sustainability-and-funding-ssot-2026.md) *(Centurion Sponsor tier open)*.
- **License:** [Apache 2.0](LICENSE) · Issues: [GitHub Issues](https://github.com/vox-foundation/vox/issues).

---

## Intellectual Lineage, Prior Art & References

[^1]: **Unified Reactive Schema & Typed `Id[T]` Projection (`table`, `query`, `mutation`, `server`):** Draws from [**Convex**](https://docs.convex.dev/) (James Cowling, Sujay Jayakar, & Jamie Turner, 2021–2026), **TanStack Start** / **Blitz.js** typed RPC projections, and Ezra Cooper, Sam Lindley, Philip Wadler, & Jeremy Yallop, *"Links: Web Programming Without Tiers"*, *FMCO* 2006.
[^2]: **Algebraic Error Handling & Effect Modifiers (`Option[T]`, `Result[T]`, `@pure`, `@uses`):** Follows **Rust** (`Option`/`Result`), **OCaml**/**Haskell**, and algebraic effect rows from **Koka** (Daan Leijen, *MSFP* 2014).
[^3]: **Capability-Sandboxed Interpreter (`vox run --interp --caps`):** Follows Jack B. Dennis & Earl C. Van Horn (*CACM* 1966), Mark S. Miller's object-capability model (*Robust Composition*, Johns Hopkins, 2006), and [WASI capabilities](https://wasi.dev/).
[^4]: **Durable Execution & Deterministic Replay (`workflow`, `activity`, `VoxDbTracker`):** Builds on [**Temporal**](https://temporal.io/) / **Cadence** (Maxim Fateev & Samar Abbas) and Sebastian Burckhardt et al., *"Durable Functions: Semantics for Stateful Serverless"*, *OOPSLA* 2021.
[^5]: **Actor Supervision & Hopper Lock Coherence (`actor`, `vox-orchestrator`, `ADR-025`):** Draws from Carl Hewitt, Peter Bishop, & Richard Steiger (*IJCAI* 1973) and Joe Armstrong's **Erlang/OTP** (*2003*).
[^6]: **Model Context Protocol & Portable Agent Skills (`tool`, `vox mcp`, `vox skill`):** Targets Anthropic's [MCP specification](https://modelcontextprotocol.io/), [agentskills.io](https://agentskills.io/specification), and Jesse Vincent's [*Superpowers*](https://github.com/obra/superpowers).
[^7]: **Multi-Provider LLM Routing & Static Hygiene (`vox model`, `vox-code-audit`):** Adapts patterns from Theo Browne's [`pingdotgg/t3code`](https://github.com/pingdotgg/t3code) and Vibhek Soni's [`vibheksoni/t3router`](https://github.com/vibheksoni/t3router).
[^8]: **Hybrid Lexical + Semantic Retrieval (`vox-search`, `vox kb`):** Combines **Tantivy** BM25 (Paul Masurel / Quickwit) with **Reciprocal Rank Fusion** (Gordon V. Cormack, Charles L. A. Clarke, & Stefan Buettcher, *ACM SIGIR* 2009).
[^9]: **Controlled Taxonomies, Nanopublications & Diátaxis (`vox-kb-facets`, `vox-doc-pipeline`):** Follows Daniele Procida's [*Diátaxis*](https://diataxis.fr/), W3C **SKOS** (Miles & Bechhofer, 2009), and Paul Groth, Andrew Gibson, & Jan Velterop (*Nanopublications*, 2010).
[^10]: **Pure-Rust QLoRA & Apple Silicon MLX LoRA (`vox mens`, `mlx_export`):** Builds on Tim Dettmers et al. (*QLoRA*, *NeurIPS* 2023), Hugging Face [**Candle**](https://github.com/huggingface/candle) (Laurent Mazare), Apple Research [**MLX**](https://github.com/ml-explore/mlx) (Awni Hannun et al.), and Alibaba Cloud's **Qwen3.5 / Qwen3.8** family.
[^11]: **Unbiased `pass@k` & Paired Non-Parametric Evaluation (`eval-compare`, `eval-spoke`):** Follows Mark Chen et al. (*Codex*, 2021), Quinn McNemar (*Psychometrika* 1947), and Sture Holm (*Scand. J. Stat.* 1979).
[^12]: **3D Software City & Vitruvian Cartography (`VRBS ROMA`, `AQVAEDUCTUS`, **Vox Axis**):** Credits Richard Wettel & Michele Lanza (*CodeCity*, *VISSOFT* 2007), the Severan *Forma Urbis Romae* (c. 203–211 CE), Vitruvius's *De Architectura*, and Impressions Games' *Caesar III* (1998).
[^13]: **Associative Knowledge Graphs (`vox-graph-reader`, `vox-search`):** Combines Bernal Jiménez Gutiérrez et al., *"HippoRAG"* (*NeurIPS* 2024), with Vincent A. Traag, Ludo Waltman, & Nees Jan van Eck, *"From Louvain to Leiden"* (*Sci. Rep.* 2019).
[^14]: **Open Scholarly Preprints (`vox research`, `vox scientia`):** Builds on Paul Ginsparg's [**arXiv.org**](https://arxiv.org/) and Jason Priem, Heather Piwowar, & Richard Orr's **OpenAlex** (2022).
[^15]: **Fine-Grained Compiled Reactivity & Capability-Scoped Desktop IPC (`vox-codegen-svelte`, `vox-tauri-codegen`):** Targets Rich Harris & the Svelte team's **Svelte 5 Runes** (`$state`, `$derived`, `$props`) and the **Tauri 2** capability ACL & typed `Channel<T>` architecture (Daniel Thompson-Yvetot, Lucas Nogueira, & FabianLars).
