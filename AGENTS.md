---
title: "AGENTS.md"
description: "Cross-tool, always-loaded base policy and single source of truth for coding agents in the Vox repo; tool overlays (GEMINI.md, CLAUDE.md, copilot-instructions.md) narrow it but never replace it."
category: "architecture"
status: "current"
training_eligible: true
training_rationale: "Project architecture context."
---
# Agents Policy (Cross-Tool, Session-Critical)

Keep this always-loaded policy surface compact, stable, and enforceable. Detailed rationale, historical notes, and reference tables live in [`docs/src/contributors/agent-policy-companion-2026.md`](docs/src/contributors/agent-policy-companion-2026.md).

## Navigation & Context Placement

- **Where code goes:** Consult [`docs/src/architecture/where-things-live.md`](docs/src/architecture/where-things-live.md) before adding code (update it in the same PR for new concepts) and [`docs/src/architecture/layers.toml`](docs/src/architecture/layers.toml) (enforced by `cargo run -p vox-arch-check`).
- **Contributor & governance hubs:** [`docs/src/contributors/contributor-hub.md`](docs/src/contributors/contributor-hub.md), [`docs/src/contributors/agent-instruction-architecture.md`](docs/src/contributors/agent-instruction-architecture.md), [`docs/src/contributors/documentation-governance.md`](docs/src/contributors/documentation-governance.md), [`docs/src/architecture/docs-system-ssot.md`](docs/src/architecture/docs-system-ssot.md), [`docs/agents/governance.md`](docs/agents/governance.md), [`docs/src/.well-known/llms.txt`](docs/src/.well-known/llms.txt), and [`crates/vox-gui/README.md`](crates/vox-gui/README.md).
- **Research & docs storage:** Write all Vox research (`*-research-2026.md`) and architecture SSOTs (`*-ssot.md`) under `docs/src/`; never store project knowledge in IDE-private knowledge bases.
- **Archival Protocol (LLM Guard):** Never read, ingest, or copy from `archive/` or `docs/src/archive/` when planning features or writing new code.
- **Generated files:** Never hand-edit `docs/src/SUMMARY.md`, `docs/src/feed.xml`, `docs/src/**/*.generated.md`, or `.cursorignore`/`.aiignore`/`.aiexclude` (edit `.voxignore` and run `vox ci sync-ignore-files`). Let CI `ssot-autoregen` regenerate mechanical SSOT drift on PRs rather than opening post-merge fixup commits.

## Authored Markdown & Diagrams

- Every doc created or substantially authored under `docs/src/` (excluding generated/archive) requires YAML frontmatter. Minimum required keys (`title`, `description`, `category`, `topic`, `domain`, `authorship`, plus `authorship_model` when LLM-authored) and a 40–120 word `<!-- kb:summary -->` block directly under H1 live in [`documentation-governance.md`](docs/src/contributors/documentation-governance.md). Never write unverified `authorship` or set `human_attested_by` as an agent.
- Do **not** hand-add `last_updated` (derived from Git) and never expand `contracts/documentation/kb-facet-backlog.v1.yaml` without explicit user authorization.
- Always write inline ````vox``` blocks that compile cleanly (mark genuine excerpts `// vox:skip` + reason); do NOT use mdBook `{{#include}}` directives for new code.
- Author new diagrams as `vox-diagram` fences validated by `vox --json diagram check <file>`; never add `mermaid` fences.

## Secrets, Crypto & Model-Agnostic LLM

- **Secrets (Clavis):** Define metadata in `crates/vox-secrets/src/spec/` (`ids.rs` + `registry/`) and resolve via `vox_secrets::resolve_secret(...)`; never read new secret env vars directly in consumers. Verify changes with `vox ci secret-env-guard` and `vox ci secrets-parity`.
- **Application crypto (`vox-crypto`):** All hashing/signing/AEAD/KDF MUST call `vox-crypto`; never import `chacha20poly1305`, `ed25519-dalek`, `x25519-dalek`, `blake3`, `sha2`, or `sha3` directly (`vox/crypto/banned-crate-import`), and never use MD5, SHA-1, AEGIS, DES/3DES, RC4, ECB, or manual nonce management.
- **Transport crypto & build deps:** TLS/QUIC providers are ledgered in [`contracts/crypto/transport-providers.v1.json`](contracts/crypto/transport-providers.v1.json) (edits are USER-AUTHORIZED-ONLY). Clean clones must build using only Rust, the platform C compiler, and Node+pnpm (no `cmake`, `nasm`, `Go`, `perl`, or `libclang`).
- **Model-agnostic LLM boundary:** All LLM calls MUST route through `vox_actor_runtime::llm`; never hardcode vendor URLs or instantiate provider SDKs directly (`vox-code-audit` `llm_provider_call`). Overrides require `// vox-deprecated-since="..." retire-by="..." reason="..." canonical="vox_actor_runtime::llm"`.
- **Telemetry & Audit:** Follow [`docs/src/architecture/telemetry-trust-ssot.md`](docs/src/architecture/telemetry-trust-ssot.md). New `vox audit` subcommands MUST emit schema-versioned JSONL.

## VoxLang Glue, Grammar & Code Intelligence

- **VoxLang-first automation:** Write all project automation as `.vox` scripts (`vox run scripts/foo.vox`); never add `.sh`, `.ps1`, `.py`, `.bat`, or `.cmd` under `scripts/` (exemptions: thin `scripts/vox-dev.sh`, `scripts/windows/vox-dev.ps1`, and `crates/vox-python-bridge/worker/**`). Repo-modifying scripts must be committed before execution, must not bypass the sandbox with `shell_exec`, and must use `vox_secrets` for secrets.
- **Formatting Rust:** Never run `cargo fmt --all` on this workspace (overflows Windows `CreateProcess`); run `vox run scripts/fmt.vox` (dirty `.rs`) or `cargo fmt -p <crate>`.
- **Graphify & search:** Refresh AST graphs with `vox graph refresh --auto` and prefer `vox graph query` / `vox graph coverage` / `vox graph crate-map` for structural/reachability queries; scope `rg` to crate subdirectories (`crates/<pkg>/`).
- **Skills:** Check `vox skill list` / `vox skill search`; author skills in [agentskills.io](https://agentskills.io/specification) `SKILL.md` format under `.vox/skills/`, `.agents/skills/`, or `assets/skills/` (verify redistribution licenses in `assets/skills/SOURCES.toml`).

## Grammar Unification (Vox Source Syntax)

- **Bare keywords vs decorators:** Bare-keyword blocks declare scope (`type`, `fn`, `component`, `state_machine`, `routes`, `module`, `actor`, `workflow`, `activity`, plus soft data keywords `table`, `query`, `mutation`, `server`, `tool`, `resource`, `form`, `index`); `@`-prefixed decorators modify declarations (`@pure`, `@deprecated`, `@require`, `@auth`, `@uses`, `@test`, `@durable`, `@scheduled`). Never add a new bare keyword where a decorator works.
- **Retired syntax forms:** Decorator-prefixed data/endpoint declarations (`@endpoint` and the retired data decorators replaced by bare `table`, `query`, `mutation`, `server`, `tool`, `resource`, `form`, `index`) are hard parse errors; `@mcp.tool` is soft-deprecated in favor of bare `tool`; `@v0` lowers to a no-op and is scheduled for retirement (never emit it). Use `@durable fn` / `@scheduled fn` (never `durable fn` / `scheduled fn`).
- **Language enforcement (`cargo run -p vox-code-audit --bin toestub -- <path>`):** Network callers require `@uses(net)`; `@pure fn` forbids I/O, randomness, time, logging, and `async/await`; `workflow` bodies forbid non-deterministic builtins (`time.now()`, `random.*()`, `uuid()`, `crypto.random_bytes()`); boundary IDs require `Id[T]`; public boundary errors require named ADTs; every `state_machine` state needs an outgoing `->` transition or `// terminal`; never hand-edit `@generated-hash` files.

## Testing, Dependencies, Broker & Local CI

- **Test-first (`tdd-guard`):** Every new Rust `pub fn` in `crates/*/src/**` and golden `fn` in `examples/golden/**/*.vox` requires an adjacent test (`skeleton/untested-pub-api`, `skeleton/no-test-for-pub-fn`); suppressions require explicit inline `// toestub-ignore(...) — <reason>` or `contracts/toestub/suppressions.v1.json`.
- **Local checks:** Run `vox ci check-changed` once before a push. It tests the crates and UI files you changed.
  While editing, use `cargo check -p <crate>` or one test file. Hosted CI runs everything else.
  The guard `scripts/ci/test-scope-hook.mjs` blocks wider local runs, CI reruns and empty commits.
  Use `FULL=1` only when the owner asks for that run; each use is logged.
- **Build broker & target isolation:** Route every build through plain `cargo` on `PATH` and never call the real cargo binary by an explicit resolved path (`~/.cargo/bin/cargo`, `rustup run ... cargo`); never spawn concurrent manual `cargo` runs on one workspace. Use post-queue `--broker-run-timeout` / `VOX_BROKER_RUN_TIMEOUT_SECS` (defaults: 900s fast lane, 1800s heavy lane) instead of wrapping `cargo` in external wall-clock `timeout`, prefer the prebuilt `vox` binary over `cargo run -p vox-cli` for mechanical CI/sync commands, and keep one active agent workstream per worktree. Build `crates/vox-cargo-shim` standalone with `--manifest-path crates/vox-cargo-shim/Cargo.toml`. Never hardcode `[build] jobs` or symlink `target/`; use `VOX_ISOLATED_TARGET=1` + `VOX_WORKSTREAM=<slug>` (`<worktree>/target/ws-<slug>`) for isolated parallel workstreams.
- **Dependency discipline (`vox ci crate-edges`):** Prefer narrower `-types`/`-core` crates or `<50`-line `// vox:defactored-from` helpers before adding workspace deps; new crates must be assigned a layer in `docs/src/architecture/layers.toml` at creation. If a new edge is unavoidable, PROPOSE an `exceptions` entry in the PR and stop — adding `exceptions` or editing baselines (`crate-edges.allow.v1.json`, `fan-in-snapshot.v1.json`) is USER-AUTHORIZED-ONLY.
- **Kill-safety, worktrees & UI hygiene:** Never pattern-kill (`pkill -f` — use `vox ci free-binary` / `kill-stuck-tests`), never write live userdata/home from a secondary worktree (`vox run scripts/worktree-setup.vox`), never edit another agent's worktree, and never bake localhost origins into Tauri/Vite bundles. Substantial GUI changes require Playwright specs (`crates/vox-gui/ui/e2e/`) and `pnpm --dir crates/vox-gui/ui typecheck`; never commit screenshots outside `contracts/ci/evidence-asset-allowlist.v1.yaml`. Batch commits, self-review every hunk, verify security guards by mutation, and inspect committed objects (`git show <sha>:<path>`).

## CI Contract & Caching (Required, SSOT)

- **Required gate & quarantine:** `ci.yml` gates PRs via `Check, Build, and Test (Rust)` (`linux`, sharded `tests` under `ci-gate`, conditional `ui`). Never quarantine a PR failure into `ci-gate`; only remove entries as fixed. Workflow caps are 30 min (PR/merge_group) and 180 min (nightly) via `workflow-policy-guard`, and every push/PR workflow requires `concurrency:` with `cancel-in-progress: true` (`workflow-concurrency-guard`).
- **Caches are `main`-only (`vox ci cache-key-lint`):** `Swatinem/rust-cache`, `actions/cache`, and `setup-node` (`package-manager-cache: false`) save only on `main` to protect the 10 GB LRU budget.

## Retired Surfaces

Do not emit retired symbols, crates, or env vars ([`contracts/documentation/retired-symbols.v1.yaml`](contracts/documentation/retired-symbols.v1.yaml), [`agent-policy-companion-2026.md`](docs/src/contributors/agent-policy-companion-2026.md)): `vox-dei` → `vox-orchestrator`, `vox-ars` → `vox-openclaw-runtime`, `vox-ludus` → `vox-gamify`, `vox-lexer`/`vox-parser`/`vox-hir`/`vox-typeck` → `vox-compiler`, `KbStore`/`KbRouter`/CRUD `vox_kb_*` → `vox_kb_search`/`get`/`cite` + `kb_findings`, `recall()`/`recall_async()` → `MemoryManager::lookup_fact_by_key` (writes: `MemoryManager::persist_fact`), `@component fn`/`@endpoint`/`@py.import`, `TURSO_URL`/`VOX_TURSO_*` → `VOX_DB_URL`/`TOKEN`, `Qwen 2.5` → `Qwen 3+`. Mark remaining migration code with `// vox-deprecated-since="0.6.0" retire-by="0.8.0" reason="..." canonical="..."`.

## Versioning Policy (SSOT)

- Single source of truth is `Cargo.toml [workspace.package] version` (all `Plugin.toml` versions must equal it). Public GitHub pushes target `vox-foundation/vox` (private ops/telemetry lives in `vox-foundation/vox-ops`; `vox-axis` and `voxlang.org` are archived into the `vox` monorepo; `vox.education` is standalone); tool overlays in [`GEMINI.md`](GEMINI.md), [`CLAUDE.md`](CLAUDE.md), and [`.cursor/rules/`](.cursor/rules/) narrow this policy without replacing it.
