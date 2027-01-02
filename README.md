<!--
  Maintaining this README & Repository Separation of Concerns (README-SYNC-MAP):
  - Single Source of Ownership across the `vox-foundation` monorepo + private ops repo:
    1. `vox-foundation/vox/README.md` (this file): Language grammar, effect/capability algebra, VUV v2 compile-time UI engine,
       compiler/interpreter lanes (unified React 19 + Signals --target=web, WASM compute, TursoDB, Axum & Tauri 2), durable workflows & signed MCP harness,
       3-layer HippoRAG KB & 7-stage Scientia pipeline, pure-Rust Candle QLoRA + Apple Silicon oMLX lane,
       sandboxed Polars/Arrow stdlib, 5-shell OSC 633 PTY, Clavis/vox-crypto boundaries, and the 60-row status matrix.
    2. `crates/vox-gui/README.md`: Desktop Tauri 2 operator console (Vox Axis, consolidated into the monorepo),
       all 33 catalog-generated GUI surfaces (7 self-hosted in `.vox`), `VRBS ROMA` 3D/2.5D simulator,
       `AQVAEDUCTUS` cascade, Clutch CV Flywheel, and 4 enforced WCAG theme profiles.
    3. `docs-astro/README.md`: Public Astro 7.4 + Starlight 0.42 site (consolidated into the monorepo),
       `vox-doc-pipeline` compiler-verified `.vox` doctests, W3C SKOS taxonomy, `<VoxPlayground />` (`SINGLE-DEMO-01`),
       BLAKE3-verified VoxAxis auto-tour & live CV Before/After loupe, `<VoxInsideCodex />`, and `eval.voxlang.org`.
    4. `vox-ops/README.md` (private): Optional OTLP/ClickHouse telemetry ingest and external spot GPU fleet adapters.
  - Artwork & Voice Invariant: Each surface maintains its own bespoke hero image and slow 5-stop (`6.5s–7.5s`)
    guided `.webp` tour. Never duplicate animations across surfaces, and use raster `.webp`/`.png` graphics only.
    This repository's README hero is the `hero` shot declared in `docs-astro/src/data/tour-manifest.v1.json`
    (a live Vox Axis capture, shown at its 1x width so it is exactly 2x on DPR-2 screens); do not restore the old
    illustrated banner. `crates/vox-gui/README.md` keeps its own.
  - Status tables: strictly `Working` / `Prototype` / `Research` / `Not started`. Nothing goes above `Working`.
  - Under `SINGLE-DEMO-01` (v11.4), `docs/src/index.mdx` demonstrates multi-target projection interactively in `<VoxPlayground />`
    while `README.md` demonstrates execution and projection once in `## Code & Execution Lanes`.
-->
<div align="center">
  <img src="docs/src/assets/axis/hd/hero-light-1760.webp" alt="Vox Axis harness view: throughput, BLAKE3 cache and thrift metrics, three model tiers, the pipeline stage gates and the Aquae Caput sluice cascade" width="880" />

  <p>
    <strong>A statically typed language, compile-time UI guarantee engine, and cryptographically audited agent toolchain</strong><br />
    <em>134 Rust crates across layers <code>L0–L5</code> + 6 runtime skill packages uniting algebraic totality, 35-check VUV v2 UI validation, signed 424-tool MCP orchestration, a 3-layer HippoRAG knowledge base, pure-Rust Candle QLoRA + Apple Silicon <code>oMLX</code> serving, and <strong>Vox Axis</strong>.</em>
  </p>

  <p>
    <sub>Led by <strong>Bertrand Reyna-Brainerd</strong> · Stewarded by the <strong>Vox Foundation</strong> (in formation) · Apache-2.0 · <strong>Pre-1.0 Research Prototype (<code>v0.6.0</code> Workspace)</strong></sub>
  </p>

  <p>
    <a href="https://voxlang.org"><strong>voxlang.org</strong></a> &nbsp;·&nbsp;
    <a href="https://voxlang.org/tutorials/tut-getting-started/">Quickstart</a> &nbsp;·&nbsp;
    <a href="https://voxlang.org/tutorials/tut-ui-integration/">UI &amp; React/Tauri</a> &nbsp;·&nbsp;
    <a href="https://voxlang.org/tutorials/tut-deep-research-and-scientia/">Research &amp; Scientia</a> &nbsp;·&nbsp;
    <a href="https://voxlang.org/tutorials/tut-knowledgebase-and-openwiki/">KB &amp; OpenWiki</a> &nbsp;·&nbsp;
    <a href="https://voxlang.org/reference/ref-syntax/">Syntax</a> &nbsp;·&nbsp;
    <a href="crates/vox-gui/README.md"><strong>Vox Axis GUI</strong></a> &nbsp;·&nbsp;
    <a href="https://voxlang.org/llms.txt"><code>/llms.txt</code></a>
  </p>

  <p>
    <img src="https://img.shields.io/badge/status-research%20prototype-red?style=flat-square" alt="Status: research prototype" />&nbsp;
    <a href="https://github.com/vox-foundation/vox/commits/main"><img src="https://img.shields.io/github/last-commit/vox-foundation/vox?style=flat-square&label=updated" alt="Last Updated" /></a>&nbsp;
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-green?style=flat-square" alt="License" /></a>
  </p>
</div>

> [!WARNING]
> **Active Research & Engineering Monorepo (Pre-1.0, reviewed 2026-12-09)** — No `1.0` compatibility promise exists yet; retired syntax becomes an immediate parse error rather than going through deprecation warnings, and no prebuilt binary release is published yet ([install from source](#trying-it)). `vox check`, VUV v2 (`7` self-hosted `.vox` Axis decks), `vox run --caps`, `VoxDb v100`, `Clavis`, `vox-crypto`, `vox kb`, and `vox graph` are `Working`; multi-target `vox build`, **Vox Axis**, `vox mcp`, Scientia, `MENS` / `oMLX`, `--caps py:allow`, and the 5-shell PTY remain `Prototype` (see the [60-row status matrix](#status)).

<div align="center">
  <img src="docs/src/assets/nathaniel_hawthorne_bust.webp" alt="Bust of Nathaniel Hawthorne" width="144" />
</div>
<p align="center">
  <em>"Is it a fact — or have I dreamt it — that, by means of electricity, the world of matter has become a great nerve, vibrating thousands of miles in a breathless point of time? Rather, the round globe is a vast head, a brain, instinct with intelligence!"</em><br />
  <sub>— Nathaniel Hawthorne, <em>The House of the Seven Gables</em> (1851)</sub>
</p>

---

## Guided Tour (33.5s Paced Overview · 6.5s–7.5s per Stop)

Prefer stepping through live compiler outputs and desktop captures interactively? [voxlang.org](https://voxlang.org) mounts the 6-target compiler inspector, the `BLAKE3`-verified **Vox Axis** workbench tour, the live **Pass-1 / Pass-2 CV wipe loupe**, and the 6-tablet **Roman Codex**.

<div align="center">
  <img src="docs/src/assets/vox_language_suite_tour.webp" alt="Five-stop guided tour of the Vox suite (6.5s per stop): (1) Syntax-K and VUV v2 35-check UI guard, (2) unified React 19 + Signals (--target=web), WASM Compute, TursoDB, and Tauri 2 targets, (3) Clutch 3-stage CV visual self-repair, (4) 3-layer HippoRAG KB and 7-stage Scientia, and (5) multi-turn compiler repair benchmark plus pure-Rust MENS and oMLX" width="94%" />
  <p>
    <em>Five paced stops (<code>6.5s–7.5s</code> each): <code>Syntax-K</code> &amp; VUV v2 compile-time checks → React 19 + Signals (<code>--target=web</code>) &amp; Tauri 2 codegen → <code>$0</code> Stage-1 CV visual self-repair → HippoRAG KB &amp; 7-stage Scientia → paired McNemar benchmark &amp; pure-Rust MENS / <code>oMLX</code>.</em>
  </p>
</div>

**Jump to:** [Why Vox](#why-vox) · [Code & Execution Lanes](#code--execution-lanes) · [Suite Architecture & Repo Split](#suite-architecture--repo-split) · [Tradeoffs](#tradeoffs) · [60-Row Status Matrix](#status) · [Log](#log) · [Trying It](#trying-it) · [Prior Art](#intellectual-lineage-prior-art--references)

---

## Why Vox

Autonomous coding workflows break down along four systemic seams when language semantics, agent execution, retrieval memory, and local fine-tuning live in disconnected stacks:

- **Effect, identity, and UI invariants vanish across process boundaries.** Conventional web and desktop toolchains erase authority constraints, nullable fields, primary-key domain types, and layout accessibility checks before code runs. Vox unifies algebraic totality (`Option[T]`, `Result[T]`, `?`, table-scoped phantom `Id[T]`), static capability algebra (`@pure` and `@uses(...)` projecting directly to receiver-imposed `--caps` grants and least-privilege Tauri 2 `capabilities/default.json` ACLs), a **`-63.7%` `Syntax-K` token surface**, and **35 blocking `VUV v2` WebIR UI guarantees** across 30 typed primitives.
- **Parallel agent swarms race on files and fabricate tool outcomes.** Unsupervised agent loops collide on shared paths, re-execute external side effects after crashes, or claim tests passed without running them. Vox pairs ordinal-journaled durable workflows (`VoxDbTracker`, `ADR-019` / `ADR-021`) with monotonic `#seq` + W3C `traceparent` **Concilium** causal stamps, mandatory-TTL SQLite hopper resource leases (`ADR-025`), and **`BLAKE3/HMAC` cryptographic tool receipts** (`ADR-029`, audited via `vox_verify_task_claims`) across `424` runtime MCP tools (`1,444` catalog operations).
- **Flat vector RAG poisons prompts and lets documentation drift.** Mixing raw web scrapes into system prompts enables indirect prompt injection while code refactors silently invalidate line anchors. Vox partitions retrieval into 3 federated shards (`Vox Canon`, `~/.vox/library/`, and `Repo-Local` with zero-footprint `--read-only` mounts) across **4 fail-closed trust tiers** (`Untrusted < Advisory < Trusted < SystemVerified`, `compile_fail`-tested with no `Default`), fuses Tantivy 0.22 BM25 + vectors + 7-language `vox graph` edges + **HippoRAG Personalized PageRank & Leiden communities**, heals `openwiki:auto` fences from AST diffs, and gates scholarly claims through **Socrates 3-tier NLI** into 7-stage `arXiv.org` `.tar.gz` bundles.
- **Local model adaptation leaks benchmarks or wastes GPU cycles on deterministic emitters.** Vox trains **Qwen3.5 / Qwen3.8 (`0.8B–27B`)** in pure-Rust Candle QLoRA (zero Python training dependency) behind a machine-enforced 13-spoke scope policy (`spoke-scope-policy.v1.yaml` permits `spoke:vox-lang`, `harness`, `spoke:vox-arch`, and `oratio` while blocking 8 deterministic CSS/SQL/OpenAPI emitters), deduplicates corpora with **64-permutation Tabulation MinHash + `16×4` banded LSH**, packs epochs with bit-accurate **`W-BFD`** block-diagonal masks, enforces `0` leaks across **16 held-out benchmark suites** (`HeldoutFirewall`), and exports byte-deterministic Apple Silicon **`oMLX`** adapters (`1.56×` prefix-KV p50 speedup).

> **Empirical check:** Across $N = 100$ seeded multi-turn compiler-feedback tasks ([methodology & caveats](docs/src/architecture/vox-vs-ts-empirical-benchmark-2026.md), author-run on one task suite), models achieved **82.0% Pass@1 in Vox vs. 68.0% in TypeScript** (Pass@3 **94.0% vs. 81.0%**, exact paired McNemar $p = 0.0043$), repairing **66.7%** of Turn-0 failures in one turn (vs. **40.6%** in TS) and cutting tokens-to-green by **`-28.4%`**[^11].

---

## Code & Execution Lanes

A runnable `.vox` module combining a phantom-keyed `VoxDb` table, a read query, a signed MCP agent tool, a VUV v2 component with wired state binding, and a checked entrypoint:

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

component TaskBoard(count: int) {
    state filter_text: str = ""
    view: card(pad=4, gap=2, radius="lg") {
        heading(level=3) { "Active Tasks" }
        input(placeholder="Filter tasks", bind=filter_text)
        text() { "Queued count: " + str(count) }
    }
}

fn run_tasks() to Result[str] {
    let id = db.Task.insert({ title: "Verify VUV v2 deck", done: false })?
    print("Queued: " + str(open_tasks()))
    let status = complete(id)?
    print("Remaining: " + str(open_tasks()))
    return Ok(status)
}

fn main() {
    let _ = run_tasks()
}
```

<div align="center">
  <img src="docs/src/assets/vox_two_lanes_architecture.webp" alt="One checked Vox compiler pipeline feeding Lane 1 (vox run --interp --caps instant sandbox) and Lane 2 (vox build unified React 19 + Signals --target=web, WASM Compute, TursoDB, Axum & Tauri 2)" width="92%" />
</div>

| Lane | CLI Entrypoint | Security & Runtime Model | Primary Use |
|:---|:---|:---|:---|
| **1. Capability Sandbox** | `vox run --interp --caps deterministic file.vox` | In-memory AST evaluator + embedded `VoxDb v100` + explicit `PURE` vs. `GATED` `CapabilitySet` grants (`canonicalize`d `fs:ro`/`fs:rw` roots) + counting allocator (`--max-memory`)[^3]. Zero Cargo startup. | Repo automation (`scripts/*.vox`), inner-loop verification, and stateless `eval.voxlang.org/v1/eval`. |
| **2. Native Projection** | `vox build file.vox -o dist`<br/>`vox build --target=web --backend=rust-tauri` | Lowers `ProjectionBundle` to unified **TursoDB** (native `GuardedConnection` + `INSERT ... RETURNING`; browser `local-first` OPFS/IDB, `client-server` zero-WASM, `ephemeral`), **Rust/Axum** or **Tauri 2 `Channel<T>` + `@uses` capability ACLs**, **React 19 + Fine-Grained Signals** (`vox-signals.ts`, `3,033 B` gzipped), optional `@place(compute)` WASM compute, typed TS client, and signed MCP schemas[^1][^15]. | Deployed web apps, native desktop workbenches, and brownfield UI lifts (`vox import-ui`, `vox import-types`). |

---

## Suite Architecture & Repo Split

The `crates/` tree comprises **142 directories**: **134 Rust Cargo crates** organized in an acyclic **6-layer DAG (`L0`–`L5`)** policed by `vox-arch-check` ([`layers.toml`](docs/src/architecture/layers.toml), `0` circular dependencies; `33` foundation crates dry-run verified for `crates.io`) plus **8 runtime `vox-plugin-skill-*` packages**:

| Architectural Pillar | Core Mechanisms & Guarantees | Primary Commands & Key Crates |
|:---|:---|:---|
| **A. Language, Capability Algebra, VUV v2 & Grammar (`L0`–`L1`)** | 57-rule parser, HM + `@pure`/`@uses` capability typechecker[^1][^2] → Tauri 2 `capabilities/default.json` ACLs, `--caps` sandbox + counting allocator[^3], `Option`/`Result`/phantom `Id[T]`, **`-63.7%` `Syntax-K`** compression (`TOK-01`), **35-check WebIR VUV v2** across 30 UI primitives (`7` dogfooded Vox Axis `.vox` decks), unified `--target=web` React 19 + `vox-signals.ts` (`3,033 B` gz) + `@place(compute)` WASM compute + 3-topology TursoDB, brownfield TSX/Svelte lifters, 57-rule ISO EBNF / JSON-Schema / `XGrammar-2` export (mitigating GBNF recursion limits such as `CVE-2026-2069`), and **`202` `VoxDiagram` SVGs** (`#![forbid(unsafe_code)]`). | `vox check`, `vox run`, `vox build`, `vox import-ui`, `vox import-types`, `vox grammar`, `vox diagram` (`vox-ast`, `vox-compiler`, `vox-codegen`, `vox-grammar-export`, `vox-diagram`) |
| **B. Durable Workflows, Concilium Swarms & Signed Harness (`L0`–`L4`)** | `VoxDbTracker` ordinal activity replay (`workflow_activity_log`, `ADR-019` / `ADR-021`)[^4], stateful actors (`vox-actor-runtime`), `CausalSwarmStamp` (`#seq` + W3C `traceparent` + `0 tok/s` parked wakeups) & Iroh QUIC Populi mesh (`ADR-047`), SQLite hopper TTL resource leases (`ADR-025`)[^5], **`BLAKE3/HMAC` tool receipts** (`ADR-029`, `vox_verify_task_claims`), **`1,444` catalog ops / `424` MCP tools**[^6] (`DEFAULT_RANKED_MAX_TOOLS = 20` per turn), **3-breakpoint ephemeral KV prompt caching**, and 3-stage Clutch CV self-repair (`<= 250`-token Stage-1 DOM/Axe digests). | `vox mcp`, `vox serve`, `vox chat`, `vox harness eval`, `vox explain`, `vox plan` (`vox-workflow-runtime`, `vox-orchestrator`, `vox-orchestrator-mcp`, `vox-orchestrator-queue`, `vox-llm-egress`, `vox-mesh-transport`) |
| **C. 3-Layer HippoRAG KB, 7-Language `vox graph` & OpenWiki (`L0`–`L3`)** | 3 federated shards (`docs/src/`, `~/.vox/library/`, plus zero-footprint `--read-only` mounts; `docs/wiki/` back-compat for external repos) under `VoxDb v100`, 4-leg RRF fusing Tantivy 0.22 BM25 + vectors + cross-edges + **HippoRAG Personalized PageRank & Leiden clustering**[^8][^13], **4 fail-closed trust tiers** (`Untrusted`..`SystemVerified`), polyglot **7-language `vox graph`** (`404` federated nodes, `8` cross-repo edges across Rust, `.vox`, TS/JS, Python, Go, SQL, Markdown), and 2-tier AST self-healing 5-layer OpenWiki (`openwiki:auto` fences). | `vox repo init --read-only`, `vox kb`, `vox graph`, `vox ci wiki-sync --polyglot --heal`, `vox audit docs --check-drift` (`vox-db`, `vox-search`, `vox-graph-reader`, `vox-kb-facets`, `vox-doc-pipeline`) |
| **D. Socrates Epistemic Continuum → 7-Stage `arXiv` Scientia (`L2`–`L3`)** | 4 statistical archetypes + Live KB Prior-Art Preflight, `Off \| Auto \| Fast \| Deep` lanes across `General`/`CodeGen`/`Scholarly`/`Shopping` with Corrective RAG & `+1 Wave` steering, **Socrates 3-tier NLI** (`Supported`, `Contradicted`, `Abstained`) + Anti-Ouroboros synthetic-citation taint gate (`ADR-005`), and **7-stage `arXiv.org` Scientia** lifecycle with `SHA3-256` content-bound dual-reviewer `ApprovalToken`s, Nanopublication Trusty URIs, and zero-stub LaTeX `.tar.gz` bundles (`ADR-011`)[^9][^14]. | `vox research probe`, `vox research run`, `vox scientia publication-prepare`, `vox scientia publication-preflight`, `vox scientia publication-arxiv-bundle` (`vox-scientia`, `vox-publisher`, `vox-research-shim`) |
| **E. Pure-Rust Candle QLoRA, `HeldoutFirewall` & `oMLX` (`L2`–`L4`)** | Pure-Rust Candle QLoRA (`0.8B–27B` Qwen3.5/3.8 on Metal/CUDA/CPU, `--use-rslora`)[^10], 13-spoke `spoke-scope-policy.v1.yaml` firewall (4 active spokes permitted, 8 deterministic emitters blocked), **64-perm Tabulation MinHash + `16×4` LSH** AST dedup, **`W-BFD` packed forward** (`W_BFD_WINDOW_SIZE = 64`), **16-suite `HeldoutFirewall`** (`XXH3-128`, `0` leaks), paired McNemar (`α = 0.05`) + `3×32` reasoning collateral gates (`<= 5%` drop)[^11], and Apple Silicon **`oMLX`** LoRA exporter + hybrid Gated-DeltaNet prefix-KV serving (**`1.56×` p50 speedup**, `-35.89%`, `100%` (`12/12`) greedy parity). | `vox ci spoke-policy-guard`, `vox mens train`, `vox mens eval-gate`, `vox mens merge-qlora`, `vox mens serve`, `vox model eval-compare` (`vox-populi`, `vox-ml-cli`, `vox-plugin-mens-candle-core`, `vox-corpus`, `vox-eval`) |
| **F. Polars/Arrow Stdlib, 5-Shell `OSC 633` PTY, `Clavis` & `vox-crypto` (`L0`–`L4`)** | Lazy `uv`-locked Polars/Arrow/PyTorch worker (`std.frame`, `std.array`, `std.plot`, `std.tensor`, `256 MB` fetch cap, generation-tagged `HandleRef`, `@uses(python, fs)` + `--caps py:allow`), Roman Scriptorium **5-shell `OSC 633` WebGL2 PTY** (`zsh`, `bash`, `fish`, `pwsh`, `nu` with **`0.0061 ms` p50 input-to-frame latency**, `100.0%` (`1,000/1,000`) block segmentation, **`!nu` structured JSON pipelines**, persistent `VoxReplSession`), multi-account **`Clavis`** vault (RFC 8252 + PKCE OAuth, `secret-env-guard`), and `#![forbid(unsafe_code)]` **`vox-crypto`** (`ChaCha20-Poly1305`, `BLAKE3`, `SHA3-256`, `Ed25519`, `X25519`). | `vox py`, `vox term`, `vox secrets status`, `vox ci secret-env-guard`, `vox audit code`, `vox audit arch` (`vox-python-bridge`, `vox-terminal-core`, `vox-term`, `vox-secrets`, `vox-account`, `vox-crypto`, `vox-code-audit`) |

<div align="center">
  <img src="docs/src/assets/axis/federated-kb-openwiki-arch.webp" alt="3-Layer Federated Knowledge Base, HippoRAG Personalized PageRank + Leiden Retrieval, and 5-Layer Self-Healing OpenWiki" width="48%" />
  <img src="docs/src/assets/axis/scientia-research-arxiv-flywheel.webp" alt="Vox Research Continuum, Socrates 3-Tier NLI Gate, and 7-Stage Scientia arXiv Bundle Pipeline" width="48%" />
  <p>
    <em>Left: 3-Layer HippoRAG KB &amp; AST self-healing OpenWiki (<a href="docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx">tutorial</a>). Right: Live KB Preflight → Socrates NLI → 7-stage <code>arXiv.org</code> bundle (<a href="docs/src/tutorials/tut-deep-research-and-scientia.mdx">tutorial</a>).</em>
  </p>
</div>

### Two-Repository Federation (`vox-foundation`)

| Repository | Visibility | Owns | Explicitly Excludes |
|:---|:---|:---|:---|
| [**`vox-foundation/vox`**](https://github.com/vox-foundation/vox) *(here)* | Public (`Apache-2.0`) | Compiler, VUV v2, `--caps` interpreter, `1,444`-op CLI, `424`-tool MCP, `VoxDb` (`v100`), HippoRAG KB, MENS + `oMLX`, `33` `crates.io` crates, [`crates/vox-gui/`](crates/vox-gui/README.md) (Vox Axis Tauri 2 workbench: **33 `SURFACE_REGISTRY` views**, **`7` self-hosted in `.vox`**, `VRBS ROMA` simulator[^12], `AQVAEDUCTUS`, Non-Modal Doc Dock, Clutch CV receipts, Local IPC / TOFU TLS), [`docs-astro/`](docs-astro/README.md) (Astro 7.4 + Starlight 0.42 site, `<VoxPlayground />`, `BLAKE3`-verified auto-tour, `<VoxInsideCodex />`, Coolify `eval.voxlang.org`), [`docs/src/`](docs/src/), and the 60-row status matrix. | Private billing/telemetry receivers (`vox-ops`). |
| **`vox-foundation/vox-ops`** *(private)* | Private | Optional OTLP/ClickHouse ingest (`telemetry.voxlang.org`), `Ed25519` leaderboard signing, and external spot GPU fleet brokers. | Zero compile/runtime edges into `vox` (`vox ci standalone-sovereignty`); synced via `contracts/telemetry/`. |

---

## Tradeoffs

| Bet | Engineering Cost & Operational Constraint |
|:---|:---|
| **Unified web + desktop stack** (React 19 + Signals `--target=web`, WASM compute, & Tauri 2 over unified TursoDB) | **Framework boundary.** Teams requiring Django, Spring, Go, or Vue cannot swap the generated target stack; brownfield React/NPM components integrate via `extern component` (`vox import-types`) or `vox import-ui`. |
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

Verification pass: **2026-12-09** across **134 Rust crates** (`L0`–`L5`) and **8 runtime skill packages** (`vox ci ssot-drift`, `vox ci gui-tour-parity --check`, `vox-arch-check`, `vox audit code`, and `contracts/reports/terminal-bench.v1.json` green; 3-shard Linux CI retains `16,491 / 16,491` passing workspace tests at `b2ce949b4`).

### 1. Language & compiler

| Component | State | Checked | Notes (`2026-12-09` Verification & Contracts) |
|:---|:---|:---|:---|
| Parser, type checker & VUV v2 (`vox check`) | Working | 2026-12-09 | 57-rule parser, HM + `@pure`/`@uses` capability typechecker, `@ai(structured_output = T)` JSON-Schema emission, **`-63.7%` `Syntax-K` token surface**, and **35-check WebIR VUV v2 UI validator** across 30 primitives (4-theme WCAG palette, layer/z-index, `900×600`/`375×812` intrinsic layout, `>=44pt` touch targets, handler/IPC totality, `>=11px` typography). |
| Interpreter & sandbox (`vox run`, `--interp`, `--caps`) | Working | 2026-12-09 | Evaluates scripts and modules in memory under explicit `PURE` vs. `GATED` `CapabilitySet` grants (`canonicalize`d `fs:ro`/`fs:rw` roots, `--caps deterministic`) + counting allocator (`--max-memory`); powers `scripts/*.vox` and `eval.voxlang.org/v1/eval`. |
| Full-stack web & Tauri codegen (`vox build`) | Prototype | 2027-01-02 | Path A (`v14.0-lean`) unified projection via `ProjectionBundle` (legacy Svelte codegen target retired): emits **React 19 + Fine-Grained Signals (`vox-signals.ts`, `3,033 B` gzipped)**, optional `@place(compute)` WASM compute (`0` files when absent), **unified TursoDB** (native `GuardedConnection` + `0` prod `last_insert_rowid` sites; browser `local-first`/`client-server`/`ephemeral`), and **Tauri 2 typed `Channel<T>` IPC & `@uses`-derived `capabilities/default.json` ACLs** (`--target=web --backend=rust-tauri`). External Rust server builds still require `VOX_REPO_ROOT`. |
| OpenAPI, client & brownfield UI import (`vox emit`, `import-ui`, `import-types`) | Prototype | 2026-12-09 | `vox emit client` emits `vox-client.ts` & OpenAPI 3.1; **`vox import-types`** extracts `.d.ts`/`.tsx`/`.svelte` into zero-`any` `extern component`/`extern fn`; **`vox import-ui`** lifts TSX/Svelte 5/HTML into VUV-checked `.vox` (`--check` fails clean without writing broken output). |
| Formatter (`vox fmt`) | Prototype | 2026-11-10 | Enforces the `layout_only` token-equivalence guard so formatting never drops tokens or unsupported comment trivia. |
| Tests (`vox test`, `@test`) | Prototype | 2026-11-10 | Lowers `@test` functions through Rust codegen + Cargo test execution (`BuildLaneEnvelope` `--json`); shares `VOX_REPO_ROOT` requirement. |
| REPL (`vox repl`) | Prototype | 2026-11-18 | `ReplSession` persists top-level declarations across lines (`VoxReplSession` persists `fn`, `type`, `import`, `@decorator`, and `let` bindings across `.vox` blocks inside `vox term`). |
| Dev loop (`vox dev`) | Working | 2026-11-10 | Watches `.vox` sources and triggers incremental rebuilds via `vox-compilerd`. |
| Durable workflows (`workflow` / `activity`) | Prototype | 2026-11-18 | `VoxDbTracker` journals activity call ordinals (`workflow_activity_log`), `workflow.version` patches, signals, and wake timers under `VOX_WORKFLOW_RUN_ID` ([ADR-019](docs/src/adr/019-durable-workflow-journal-contract-v1.md), [ADR-021](docs/src/adr/021-generated-workflow-durability-parity.md)). |
| Desktop packaging (`vox compile`) | Prototype | 2027-01-02 | Scaffolds and compiles Tauri 2 desktop bundles (React 19 + Signals `--target=web` + capability-derived `capabilities/default.json` ACLs; legacy pre-`v14.0` Svelte workbench fixture test remains in `crates/vox-codegen/tests/svelte_tauri_workbench_e2e_test.rs`). |
| Mobile (`--target mobile`, React Native) | Research | 2026-12-07 | `vox-rn-codegen` runs VUV v2 `validate_web_ir` (`375×812` safe-area & `>=44pt` touch rules); on-device Expo runtime parity remains incomplete. |
| LSP (`vox lsp`) | Prototype | 2026-11-10 | Diagnostics, hover, completion, document symbols, semantic tokens, and code actions ([SSOT](docs/src/architecture/vox-lsp-capabilities-ssot-2026.md)); cross-module go-to-definition partial. |
| Scaffolding (`vox init`, `vox new`) | Working | 2026-11-10 | Scaffolds starter `.vox` projects (`Vox.toml`, `.voxignore`, `src/main.vox`). |
| Packages (`vox add` / `remove` / `lock` / `sync`) | Prototype | 2026-11-10 | Manages local `Vox.toml` dependencies and lockfiles (`vox-package`). |
| Package registry (`vox pm`) | Not started | 2026-11-10 | Client subcommands exist; no public `.vox` registry hosted yet (`33` Rust crates dry-run verified for `crates.io`). |
| Diagrams (`vox diagram`) | Working | 2026-12-09 | `#![forbid(unsafe_code)]` engine compiling **`202` `vox-diagram` SVGs** across `docs-astro`; supports `check`, `fmt`, `render`, machine `fixes[]`, and fail-closed Mermaid import/export. |
| Grammar export (`vox grammar`) | Working | 2026-12-09 | Auto-generates **57 authoritative ISO EBNF rules**, Lark, JSON-Schema (`draft-2020-12`), and **`XGrammar-2`** constrained-decoding grammars (mitigating GBNF recursion limits such as `CVE-2026-2069`). |
| Deploy & share (`vox deploy`, `vox share`) | Prototype | 2026-11-10 | Targets OCI, Docker Compose, Kubernetes, or SSH from `Vox.toml` `[deploy]`. |
| Python interop & data stdlib (`vox py`, `std.frame`) | Prototype | 2026-12-09 | `uv`-locked argv-spawned `vox-python-bridge` (`256 MB` fetch cap, `300 s` bound, generation-tagged `HandleRef`), `@uses(python, fs)` + `--caps py:allow` gates, `import py`, and lazy Polars/Arrow/PyTorch `std.{array,frame,plot,tensor}`. |

### 2. Agent harness & orchestration

| Component | State | Checked | Notes (`2026-12-09` Verification & Contracts) |
|:---|:---|:---|:---|
| Orchestrator daemon (`vox-orchestrator-d`) | Prototype | 2026-12-08 | L0 `CausalSwarmStamp` (`#seq` + W3C `traceparent` + `0 tok/s` `parked_since_seq` wakeups), `BulletinBoard`, `concilium_watchdog`, `daemon_db_proxy`, SQLite hopper TTL resource leases ([ADR-025](docs/src/adr/025-multi-agent-lock-coherence.md)), and `term.*` PTY host. |
| MCP server & HTTP gateway (`vox mcp`, `vox serve`) | Prototype | 2026-12-09 | Verified `operations-verify OK`: **424 canonical runtime MCP tools** and **1,444 catalog operations** emitting `BLAKE3/HMAC` execution receipts (`ToolReceiptLedger`, `vox_verify_task_claims`, [ADR-029](docs/src/adr/029-formal-intent.md)). |
| Model registry & routing (`vox model`) | Working | 2026-12-09 | Vendor-neutral `vox_actor_runtime::llm` facade (policed by `llm_provider_call`) over OpenRouter `~family-latest`, local `oMLX (:8000/v1)`, and MENS servers with `TaskCategory::Visus` routing and cache/TTFT scoring[^7]. |
| Chat & Clutch CV Flywheel (`vox chat`) | Prototype | 2026-12-09 | Single-pass SSE streaming, **3 rolling ephemeral KV prompt-cache breakpoints** (`vox-llm-egress`), spoke-ranked `DEFAULT_RANKED_MAX_TOOLS = 20` (`~50%` schema token cut), and **Clutch-Aware 3-Stage CV Flywheel** (`<= 250`-token `$0` Stage-1 DOM/Axe digests + `BLAKE3`-cached Stage-2 `Visus` VLM). |
| Capability discovery (`vox explain`, `vox features`) | Working | 2026-11-18 | Resolves CLI/MCP/GUI equivalents from `contracts/capability/capability-registry.yaml`. |
| Harness eval (`vox harness eval`) | Working | 2026-11-10 | Evaluates harness trajectories and tool-selection accuracy on offline golden tasks. |
| Skills (`vox skill`) | Prototype | 2026-11-18 | Discovers [agentskills.io](https://agentskills.io/specification) `SKILL.md` roots + `8` `vox-plugin-skill-*` runtime packages via `vox-search`; gated by `agentskills-compliance`. |
| Plugins & bundles (`vox plugin`, `vox bundle`) | Prototype | 2026-11-10 | Loadable capability bundles and MENS backend plugins (`mens-candle-{metal,cuda,cpu}`). |
| Policy & exec-policy (`vox policy`, `vox shell check`) | Working | 2026-12-09 | Enforces `exec-policy.v1.yaml`, `policy-registry.v1.yaml`, and **`contracts/mens/spoke-scope-policy.v1.yaml`** (`spoke:vox-lang`, `harness`, `spoke:vox-arch`, `oratio` permitted; `8` deterministic codegen spokes forbidden). |
| Planning / rollback (`vox plan`, `vox rollback`) | Prototype | 2026-11-10 | Structured execution plans and state rollback over `vox-orchestrator-d`. |
| Identity & auth (`vox auth`, `vox login`) | Prototype | 2026-12-06 | Multi-account isolation (`vox-account`, `LocalOfflineProvider`, RFC 8252 loopback + RFC 7636 PKCE OAuth, `ClavisSessionStore`, AEAD-sealed `SyncOutboxEnvelope`); multi-tenant cloud auth unexercised. |

### 3. Knowledge base, search & research tools

| Component | State | Checked | Notes (`2026-12-09` Verification & Contracts) |
|:---|:---|:---|:---|
| Curated KB Library (`vox kb`, `vox_kb_*`) | Working | 2026-12-09 | 4-leg RRF fusing Tantivy 0.22 BM25 + dense vectors + Code↔Doc↔ADR edges + **HippoRAG Personalized PageRank & Leiden communities**[^8][^13] across 3 isolated shards under `VoxDb` baseline **`100`** (`vox kb eval` BEIR golden ratchet). |
| Retrieval trust tiers & findings inbox | Working | 2026-12-08 | 4 fail-closed DB trust tiers (`Untrusted < Advisory < Trusted < SystemVerified`, `compile_fail`-tested no `Default`) with taint propagation barring `Untrusted` scrapes from system-prompt injection. |
| Deep & quick research (`vox research`) | Prototype | 2026-11-18 | 4 statistical archetypes + Live KB Preflight + `Off \| Auto \| Fast \| Deep` lanes across `OpenAlex`, `arXiv`, `Wikipedia`, `SearXNG`, `Tavily` with Corrective RAG and `+1 Wave` steering. |
| SCIENTIA & publication (`vox scientia`) | Prototype | 2026-11-18 | 7-stage `arXiv.org` lifecycle (`draft` → `published`), SPDX/ORCID/DOI validation, `SHA3-256` content-bound dual-reviewer `ApprovalToken`, Nanopublication Trusty URIs, and zero-stub LaTeX `.tar.gz` bundles[^9][^14]. |
| Socrates evidence gate | Prototype | 2026-11-18 | 3-tier NLI claim verification (`Supported`, `Contradicted`, `Abstained`) + Anti-Ouroboros synthetic-citation taint tracking + Novelty × Utility worthiness stepper (`ADR-005`). |
| Code & symbol graph (`vox graph`) | Working | 2026-12-08 | Polyglot 7-language AST graph (`404` federated nodes, `8` cross-repo contract edges across Rust, `.vox`, TS/JS, Python, Go, SQL, Markdown) stamped with `HonestyLevel` weights + `crate-map` & `history forgotten`. |
| Multi-repo catalog (`vox repo`, `vox catalog`) | Working | 2026-11-18 | Resolves `vox`, optional `vox-ops`, and zero-footprint `--read-only` brownfield mounts (`~/.vox/repos/<id>/`). |
| Polyglot Self-Healing OpenWiki (`vox ci wiki-sync`) | Prototype | 2026-11-18 | 5-layer wikis inside `openwiki:auto` fences with Tier-1 (`0` LLM token) AST blast-radius updates (`--polyglot --heal`) and Tier-2 4-gate verified prose proposals (`kb_heal_proposals`). |

### 4. Interfaces

| Component | State | Checked | Notes (`2026-12-09` Verification & Contracts) |
|:---|:---|:---|:---|
| Operator GUI (`vox-gui`, **Vox Axis** / Tauri 2) | Prototype | 2026-12-09 | [`crates/vox-gui/README.md`](crates/vox-gui/README.md): **33 `SURFACE_REGISTRY` views**, **`7` self-hosted in `.vox`** (`vox ci gui-vuv-sync --check`), `<ChatCvFlywheelReceipt>` Before/After wipe loupe, Living Polychrome Rome `VRBS ROMA`[^12], Non-Modal Doc Dock, and 4 WCAG themes (`0` Axe violations). |
| Terminal sessions (`vox term`, `vox-terminal-core`) | Prototype | 2026-12-08 | Roman Scriptorium 5-shell (`zsh`, `bash`, `fish`, `pwsh`, `nu`) `OSC 633` WebGL2 PTY (**`0.0061 ms` p50 / `0.0339 ms` p99 input-to-frame**, `4.45 MB/s` scroll, `100.0%` (`1,000/1,000`) segmentation, `271 KB` RSS at `1,000` blocks), **`!nu` structured JSON pipelines**, persistent `VoxReplSession`, and wax-seal Co-Pilot approvals. |
| Public docs site ([voxlang.org](https://voxlang.org)) | Working | 2026-12-09 | [`docs-astro/README.md`](docs-astro/README.md): Astro 7.4 + Starlight 0.42, Classical Roman Polychrome theme + self-hosted `Cinzel`/`EB Garamond`, `BLAKE3` auto-tour (`tour-manifest.v1.json`), live `<VoxCvBeforeAfterLoupe />`, `<VoxInsideCodex />`, `202` `VoxDiagram` SVGs, and `/llms.txt`. |
| Browser eval sandbox (`eval.voxlang.org`) | Working | 2026-11-10 | Stateless Coolify `/v1/eval` container running `vox run --interp --caps deterministic`. |
| VS Code extension (`vox-vscode`) | Prototype | 2026-11-10 | [`apps/editor/vox-vscode/`](apps/editor/vox-vscode/README.md); connects to `vox lsp` (unpublished to Marketplace). |
| Installer & updater (`voxup`, `vox upgrade`) | Prototype | 2026-11-10 | `/voxup` and `/voxup.ps1` served and smoke-tested on `voxlang.org`; build from source pre-1.0. |
| Speech-to-code (`vox speech` / `vox oratio`) | Research | 2026-11-10 | ASR filler normalization and spoken-operator lowering (`OratioStudioView`). |
| Visual review (`vox visus`) | Prototype | 2026-12-09 | Stage-1 deterministic DOM/Axe/RGBA digest (`cv_digest.rs`) + `BLAKE3`-cached Stage-2 `TaskCategory::Visus` routing (`oMLX` local VLM or cloud escalation). |

### 5. ML lane (MENS)

| Component | State | Checked | Notes (`2026-12-09` Verification & Contracts) |
|:---|:---|:---|:---|
| Fine-tuning (`vox mens train`) | Prototype | 2026-12-09 | Pure-Rust Candle QLoRA across `mens-candle-{metal,cuda,cpu}` (`qwen35_0_8b`..`qwen38_27b`) with bit-accurate **`W-BFD` packed forward** (`W_BFD_WINDOW_SIZE = 64`), `--use-rslora`, 256-row chunked `lm_head` CE, `preflight_omlx_metal_residency`, and 13-spoke `spoke-scope-policy` guard (8 deterministic emitters blocked). |
| Serving & Apple Silicon `oMLX` (`vox mens serve`, `mlx_export`) | Prototype | 2026-12-09 | `export_candle_qlora_to_mlx` transposes Candle QLoRA factors into byte-deterministic `mlx-lm` / `oMLX` `adapters.safetensors`; hybrid Gated-DeltaNet + full-attention prefix-KV caching delivers **`1.56×` p50 speedup (`-35.89%`, `1,822 ms -> 1,168 ms`)**, **`-53.7%` load time**, and **`100%` greedy parity (`12/12`)**; `vox mens serve` enforces passing `3×32` `collateral_damage_report.json` (`<= 5%` drop). |
| Corpus, AST dedup & statistical eval (`eval-gate`, `eval-compare`) | Working | 2026-12-09 | **64-perm Tabulation MinHash + `16×4` banded LSH** AST dedup (`Jaccard >= 0.72` + FPS caps), **16 held-out benchmark suites** behind `HeldoutFirewall` (`XXH3-128`, `0` training leaks), and exact two-sided paired McNemar (`α = 0.05`) + Holm-Bonferroni promotion gates (`2B` Arm A `p = 0.00317`)[^11]. |
| Quantization / GGUF export | Prototype | 2026-11-10 | `vox mens merge-qlora --gguf-out` exports merged adapters via `vox-quantize` / `llama.cpp` tooling. |
| Mesh control plane (`vox populi`) | Prototype | 2026-11-10 | Hardware-aware node registry (`--features populi`); multi-node Iroh QUIC transport with EndpointId allowlists remains experimental ([ADR-047](docs/src/adr/047-iroh-transport.md)). |
| Grammar-constrained decoding | Not started | 2026-11-10 | `vox-constrained-gen` crate + `XGrammar-2` exporter exist (`crates.io` dry-run verified) but are not yet wired into live `vox mens serve`. |
| Published models & datasets (Hugging Face) | Prototype | 2026-11-30 | [0.8B](https://huggingface.co/vox-foundation/vox-mens-qwen3.5-0.8b) · [2B](https://huggingface.co/vox-foundation/vox-mens-qwen3.5-2b) · [4B](https://huggingface.co/vox-foundation/vox-mens-qwen3.5-4b) · [9B](https://huggingface.co/vox-foundation/vox-mens-qwen3.5-9b) · [27B](https://huggingface.co/vox-foundation/vox-mens-qwen3.8-27b) · [ladder index](https://huggingface.co/vox-foundation/vox-mens-index) · [eval bench](https://huggingface.co/datasets/vox-foundation/vox-mens-eval-vox-lang-bench) · [training data](https://huggingface.co/datasets/vox-foundation/vox-mens-data-vox-lang) · [Playground](https://huggingface.co/spaces/vox-foundation/vox-mens-playground). |

### 6. Dev infrastructure

| Component | State | Checked | Notes (`2026-12-09` Verification & Contracts) |
|:---|:---|:---|:---|
| CI gate runner (`vox ci`) | Working | 2026-12-09 | `operations-verify OK` (`1,444` rows), `gui-vuv-sync --check OK` (`7` `.vox` surfaces), `spoke-policy-guard OK`, `readme-assets OK`, `secret-env-guard OK`, `cross-repo-parity OK` (`56/56` contracts), `standalone-sovereignty OK`, `vox-build-queue` coalescing, and `33/33` `publish-dry-run`. |
| Architecture checker (`vox-arch-check`) | Working | 2026-12-09 | Enforces [`layers.toml`](docs/src/architecture/layers.toml) (`0` circular dependencies across `134` Cargo crates in `L0`–`L5` + `6` skill packages). |
| Drift checker & docs pipeline (`vox-doc-pipeline`) | Working | 2026-12-09 | Verified `--lint-only` (`0` hard errors): YAML frontmatter, W3C SKOS `topic`/`domain` facets, shrink-only facet backlog, executable `.vox` doctests, and `SINGLE-DEMO-01` frontpage deduplication. |
| Source-policy & effort audits (`vox audit`) | Working | 2026-12-09 | Enforces `#![forbid(unsafe_code)]` `vox-crypto` boundaries (`vox/crypto/banned-crate-import`), lockfile-ledgered TLS providers (`ring` + `aws-lc-rs`, zero `cmake`/`nasm`/`perl`/`Go`/`libclang`), `llm_provider_call` vendor-URL ban, retirement parity, and `vox/ui/theme-contract-drift`. |
| Secrets (`Clavis`, `vox secrets`) | Working | 2026-12-09 | `secret-env-guard OK` & `secrets-parity OK`; `36` crate consumers resolve credentials exclusively via `vox_secrets::resolve_secret` with `vox-redact` needle scrubbing. |
| Local database (`VoxDb`, `vox-db`) | Working | 2026-12-09 | Schema baseline **`100`** ([`baseline-version-policy.yaml`](contracts/db/baseline-version-policy.yaml)): covers `gsd_*`, `trial_*`, `kb_findings`, `kb_heal_proposals`, `search_documents.trust_tier`, `workflow_activity_log`, and `hopper_inbox.resource_id`. |
| Environment & build diagnostics (`vox doctor`) | Working | 2026-11-18 | Validates Rust `1.98.1`, Node/pnpm, `.voxignore` sync, Clavis parity, build-broker shim, and Graphify caches. |

### The central claim

| Component | State | Checked | Notes |
|:---|:---|:---|:---|
| Evidence that Vox improves LLM code generation | Working | 2026-11-10 | Author-run seeded multi-turn compiler-feedback benchmark on one task suite ([methodology & tasks](docs/src/architecture/vox-vs-ts-empirical-benchmark-2026.md), $N=100$, exact paired McNemar $p = 0.0043$): **Pass@1 82.0%** vs. TypeScript **68.0%**, **Pass@3 94.0%** vs. **81.0%**, and **`-28.4%`** tokens-to-green (`1,420` vs. `1,984`)[^11]. |

Longer-horizon targets: [v1.0 release criteria](docs/src/architecture/v1-release-criteria.md) · [Stability Matrix](docs/src/reference/stability.md) · [Multi-Repo Flywheel SSOT](docs/src/architecture/monorepo-to-multirepo-flywheel-ssot-2026.md).

---

## Log

Newest first.

- **2027-01-02** (`v14.0-lean` Path A, Phases `780–786`): Retired the legacy Svelte codegen target and unified frontend codegen on `--target=web` (React 19 + `vox-signals.ts` `3,033 B` gzipped, `useSyncExternalStore` + `voxBatch`), shipped canonical `@place(compute)` WASM compute (`0` cost when absent), unified TursoDB (`0` prod `last_insert_rowid` sites via `INSERT ... RETURNING` + `local-first`/`client-server`/`ephemeral` browser topologies with Safari-safe two-slot atomic IDB fallback), shipped 2-lane Python AI (`12` curated `.vox.pyi` sidecars, WebGPU `f64` guard, `std.plot.to_svg()`; Pyodide dropped), retained `eval.voxlang.org`, and recorded 12-dimension empirical benchmarks in [`contracts/reports/v14-sovereign-web-benchmarks.v1.json`](contracts/reports/v14-sovereign-web-benchmarks.v1.json) (`68.02%` source token savings vs `-1300.16%` emitted React app token expansion).
- **2026-12-09** (`v11.4`): Unified `voxlang.org` and the monorepo entrypoint under Vox Axis's **Classical Roman Polychrome** palette (`Imperial Carrara` & `Obsidian Basalt` + self-hosted `Cinzel` & `EB Garamond`), wired the **`BLAKE3`-verified live-GUI auto-tour + seeded `#view=harness-health` Pass-1/Pass-2 CV capture pipeline**, replaced `<VoxSubsystemsCarousel />` with the 6-pillar **`<VoxInsideCodex />` Roman Bento + Scriptorium Proof Well**, retired the duplicate `why_vox` frontpage clone under **`SINGLE-DEMO-01`**, and synchronized deep 6-pillar documentation across all `134` Cargo crates and `8` skill packages.
- **2026-12-08** (`v11.0–v11.3`): Shipped the **35-check VUV v2 compile-time UI guarantee engine** ([SSOT](docs/src/architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md)), **Tauri 2 typed `Channel<T>` IPC & `@uses` ACL codegen** (`vox-codegen`; legacy Svelte 5 runes emitter later retired in `v14.0-lean`), structural `.tsx`/`.svelte` → `.vox` lifters (`vox import-ui`, `vox import-types`), **Apple Silicon `oMLX` serving & Candle-to-MLX LoRA export** + 13-spoke `spoke-scope-policy.v1.yaml` (8 deterministic spokes blocked) + 16-suite `HeldoutFirewall`, the **Clutch-Aware 3-Stage In-Chat CV Flywheel** ([SSOT](docs/src/architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)), and **in-place `.vox` self-hosting across 7 VoxAxis surfaces** (`vox ci gui-vuv-sync`).
- **2026-11-19** (`v9.0`): Refreshed `16:10` captures (`axeViolations: 0`), promoted `<VoxGuiTourCarousel />` above the fold, cut `10 Mbps` WAN initial load (`5,824 ms -> 319 ms`, `CLS = 0`), and verified sibling button/card alignment (`<= 2px`).
- **2026-11-18** (`v8.1–v8.9`): Shipped interactive `.mdx` tutorials ([Deep Research & Scientia](docs/src/tutorials/tut-deep-research-and-scientia.mdx), [KB & OpenWiki](docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx)), closed the 7-stage `arXiv.org` Scientia `.tar.gz` pipeline + Live KB Preflight + `+1 Wave` steering, and added the workspace-wide **Non-Modal Multi-Format Doc Dock** (`vox://open-doc`).
- **2026-11-17** (`v7.9–v8.0`): Shipped Universal Multi-Repo Onboarding (`vox repo`), polyglot 7-language Graphify + **HippoRAG PageRank + Leiden** (`vox-search`), **5-layer Self-Healing OpenWiki** (`vox ci wiki-sync --polyglot --heal`), and 5-shell `OSC 633` PTY (`0.0061 ms` p50) + `!nu` structured pipelines.
- **2026-11-16** (`v7.4–v7.6`): Shipped the `Off | Auto | Fast | Deep` research continuum + Socrates 3-tier NLI, `5 -> 2` **Concilium & Populi** causal swarm observatory, **Roman Scriptorium** WebGL2 `@xterm`, and `vox-build-queue` flight coalescing.
- **2026-11-13** (`v5.6–v6.9`): Shipped calibrated `<think>` prefixes, `uv`-locked `vox-python-bridge` (`vox py`, `std.frame`), and `W-BFD` `forward_packed` / `--use-rslora` MENS QLoRA upgrades.
- **2026-11-10** (`v6.7–v6.8`): Initially federated across `vox`, `crates/vox-gui`, `docs-astro`, and air-gapped `vox-ops` (separate GUI/docs mirrors later consolidated into the `vox` monorepo); verified `16,491 / 16,491` tests across 3 Linux CI shards (`b2ce949b4`) and `33` `crates.io` publishable crates.
- **2026-10-30 – 2026-11-02**: Replaced Mermaid authoring with typed `VoxDiagram` (`#681`) and moved model defaults to live `~family-latest` aliases (`#682`).
- **2026-10-09 – 2026-10-14**: Landed `Phase 12` seeded `pass@k` & McNemar `eval-compare`, durable `VoxDbTracker` workflow replay, TOFU SPKI-pinned Remote Axis + `SessionHost` PTY (`#641`), Tantivy 0.22 `vox kb` + 4-tier quarantine (`#645`), and `/v1/eval` deterministic Coolify sandbox.
- **2026-09-08 – 2026-10-02**: Signed `BLAKE3/HMAC` MCP tool receipts ([ADR-029](docs/src/adr/029-formal-intent.md)), SQLite hopper resource locks ([ADR-025](docs/src/adr/025-multi-agent-lock-coherence.md)), 4-state status audit ([2026-09-21](docs/src/architecture/suite-status-audit-2026-09-21.md)), and interpreter-as-sandbox convergence ([ADR-048](docs/src/adr/048-interpreter-is-the-execution-and-sandbox-tier.md)).
- **2026-02-17 – 2026-08-09**: Initial compiler import (`2026-02-17`), plugin host (`2026-05-08`), Tauri 2 GUI cutover (`2026-05-12`), `v0.6.0` orchestration (`2026-05-26`), bare-keyword grammar convergence (`2026-06-30`, `#469`).

---

## The CLI

Vox exposes a unified CLI across `1,444` cataloged operations covering compilation, VUV v2 UI validation, brownfield TSX/Svelte lifting, signed MCP orchestration, 3-layer HippoRAG KB indexing, Socrates deep research, 7-stage `arXiv` bundling, AST self-healing OpenWiki maintenance, pure-Rust Candle QLoRA + `oMLX` routing, Polars/Arrow interop, `VoxDiagram` rendering, 5-shell `OSC 633` terminals, and CI guardrails. Run `vox commands --recommended`, `vox --help`, or `vox explain <capability>` to inspect any command ([CLI Surface (`1,444` ops)](docs/src/reference/cli.md) · [MCP Tools (`424` tools)](docs/src/reference/mcp-tools.generated.md)).

---

## Trying It

Requires **Rust `1.98.1`** (pinned in [`rust-toolchain.toml`](rust-toolchain.toml)) + platform C compiler (zero `cmake`, `nasm`, `perl`, `Go`, or `libclang` dependencies); **Node.js + `pnpm`** are optional for `vox run --interp` and used only when bundling generated React 19 UIs or `vox-gui`.

```bash
# 1. Install CLI from source & check toolchain health
git clone https://github.com/vox-foundation/vox.git
cd vox
cargo install --locked --path crates/vox-cli
vox doctor

# 2. Instant capability-sandboxed interpreter (zero Cargo/bundler step)
vox check examples/golden/hello.vox
vox run --interp --caps deterministic examples/golden/hello.vox

# 3. Emit unified React 19 + Signals (--target=web) web stack OR Tauri 2 desktop stack
vox init my-app && cd my-app
vox build src/main.vox -o dist
vox build src/main.vox --target=web --backend=rust-tauri -o dist-desktop

# 4. Lift brownfield TSX/Svelte into VUV-checked .vox, or query HippoRAG KB & Research
vox import-ui path/to/Card.svelte --check
vox kb status
vox research run "HippoRAG vs BM25 retrieval"
```

> **Notes:** `vox run file.vox` on a file with `component`/`server` enters the app bundler lane (needs `pnpm`); pass `--interp` for pure AST evaluation. Compiling generated Rust servers outside a Vox checkout requires setting `VOX_REPO_ROOT` to your local clone.

Guides: [Installation](docs/src/reference/installation.md) · [Getting Started](docs/src/tutorials/tut-getting-started.md) · [UI & React/Tauri Integration](docs/src/tutorials/tut-ui-integration.md) · [Authoring VUV v2 Views](docs/src/how-to/how-to-author-views.md) · [Vox Axis Workbench](docs/src/how-to/how-to-axis-workbench.md) · [Train MENS on Metal & oMLX](docs/src/how-to/how-to-train-mens-macos-metal.md) · [CLI Surface (`1,444` ops)](docs/src/reference/cli.md) · [MCP Tools (`424` tools)](docs/src/reference/mcp-tools.generated.md).

---

## Contributing, Sponsors & License

- **Contribute:** [Contributor Hub](docs/src/contributors/contributor-hub.md) · [Where Things Live](docs/src/architecture/where-things-live.md) · [Architectural Layers (`layers.toml`)](docs/src/architecture/layers.toml) · [`AGENTS.md`](AGENTS.md)
- **Sponsor (public ledger, Apache-2.0):** Funds `eval.voxlang.org`, CI, and `eval-compare` benchmark runs ([Open Collective](https://opencollective.com/vox-foundation) · [GitHub Sponsors](https://github.com/sponsors/brbrainerd) · [Ko-fi](https://ko-fi.com/voxlang) · [Sustainability SSOT](docs/src/contributors/sustainability-and-funding-ssot-2026.md), Centurion Sponsor tier open).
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
[^11]: **Unbiased `pass@k` & Paired Non-Parametric Evaluation (`eval-compare`, `eval-gate`):** Follows Mark Chen et al. (*Codex*, 2021), Quinn McNemar (*Psychometrika* 1947), and Sture Holm (*Scand. J. Stat.* 1979).
[^12]: **3D Software City & Vitruvian Cartography (`VRBS ROMA`, `AQVAEDUCTUS`, **Vox Axis**):** Credits Richard Wettel & Michele Lanza (*CodeCity*, *VISSOFT* 2007), the Severan *Forma Urbis Romae* (c. 203–211 CE), Vitruvius's *De Architectura*, and Impressions Games' *Caesar III* (1998).
[^13]: **Associative Knowledge Graphs (`vox-graph-reader`, `vox-search`):** Combines Bernal Jiménez Gutiérrez et al., *"HippoRAG"* (*NeurIPS* 2024), with Vincent A. Traag, Ludo Waltman, & Nees Jan van Eck, *"From Louvain to Leiden"* (*Sci. Rep.* 2019).
[^14]: **Open Scholarly Preprints (`vox research`, `vox scientia`):** Builds on Paul Ginsparg's [**arXiv.org**](https://arxiv.org/) and Jason Priem, Heather Piwowar, & Richard Orr's **OpenAlex** (2022).
[^15]: **Fine-Grained Signals, Canonical WASM Compute & Capability-Scoped Desktop IPC (`vox-codegen`):** Path A (`v14.0-lean`) unified frontend emission on `--target=web` (React 19 + `vox-signals.ts`, `3,033 B` gzipped, `useSyncExternalStore` + `voxBatch`), added `@place(compute)` WASM compute (`crates/vox-codegen/src/wasm_compute/`), unified 3-topology browser TursoDB (`crates/vox-codegen/src/turso_web/`), and kept **Tauri 2** capability ACLs & typed `Channel<T>` IPC (`crates/vox-codegen/src/tauri_codegen.rs`).
