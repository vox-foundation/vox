---
title: "AGENTS.md"
description: "Cross-tool, always-loaded base policy and single source of truth for coding agents in the Vox repo; tool overlays (GEMINI.md, CLAUDE.md, copilot-instructions.md) narrow it but never replace it."
category: "architecture"
status: "current"
training_eligible: true
training_rationale: "Project architecture context."
---
# Agents Policy (Cross-Tool, Session-Critical)

Keep this file compact, stable, and enforceable. Detailed rationale, history, and tables live in [`docs/src/contributors/agent-policy-companion-2026.md`](docs/src/contributors/agent-policy-companion-2026.md).

## Navigation & Context Placement

- **Where code goes:** [`docs/src/architecture/where-things-live.md`](docs/src/architecture/where-things-live.md) (update in the same PR when adding concepts) and [`docs/src/architecture/layers.toml`](docs/src/architecture/layers.toml) (enforced by `cargo run -p vox-arch-check`).
- **Contributor & governance hubs:** [`docs/src/contributors/contributor-hub.md`](docs/src/contributors/contributor-hub.md), [`docs/src/contributors/agent-instruction-architecture.md`](docs/src/contributors/agent-instruction-architecture.md), [`docs/src/contributors/documentation-governance.md`](docs/src/contributors/documentation-governance.md), [`docs/src/architecture/docs-system-ssot.md`](docs/src/architecture/docs-system-ssot.md), [`docs/agents/governance.md`](docs/agents/governance.md), and [`docs/src/.well-known/llms.txt`](docs/src/.well-known/llms.txt).
- **Research & docs storage:** Write all Vox research (`*-research-2026.md`) and architecture SSOTs (`*-ssot.md`) under `docs/src/`; never store project knowledge in IDE-private directories. Never read or copy from `archive/` or `docs/src/archive/` (§Archival Protocol).
- **Generated files:** Never manually edit `docs/src/SUMMARY.md`, `docs/src/feed.xml`, `docs/src/**/*.generated.md`, or `.cursorignore`/`.aiignore`/`.aiexclude` (derived from `.voxignore` via `vox ci sync-ignore-files`). Let CI `ssot-autoregen` handle mechanical SSOT updates on PRs.

## Authored Markdown & Diagrams

- Every doc created or substantially edited under `docs/src/` (except generated/archive) requires YAML frontmatter. Minimum required keys (`title`, `description`, `category`, `topic`, `domain`, `authorship`) plus a 40–120 word `<!-- kb:summary -->` block under H1; see [`documentation-governance.md`](docs/src/contributors/documentation-governance.md).
- Do **not** hand-add `last_updated` (derived from Git) and never expand `contracts/documentation/kb-facet-backlog.v1.yaml` without explicit user authorization.
- Always write inline ````vox``` blocks (validatable via doctests; mark excerpts `// vox:skip` + reason); do NOT use mdBook `{{#include}}` directives for new code. New diagrams use `vox-diagram` fences validated by `vox --json diagram check` (never add `mermaid` fences).

## Secrets, Crypto & Model-Agnostic LLM

- **Secrets (Clavis):** Define metadata in `crates/vox-secrets/src/spec/` and resolve exclusively via `vox_secrets::resolve_secret(...)`; never read new secret env vars directly in consumers. Verify changes with `vox ci secret-env-guard` and `vox ci secrets-parity`.
- **Crypto:** Application hashing/signing/AEAD/KDF MUST call `vox-crypto` (never direct `chacha20poly1305`/`ed25519-dalek`/`blake3`/`sha2`/`sha3`, nor banned MD5/SHA-1/DES/RC4/ECB). Transport TLS/QUIC providers are pinned in `contracts/crypto/transport-providers.v1.json` (ledger edits are USER-AUTHORIZED-ONLY). Clean clones require only Rust, platform C compiler, and Node+pnpm (no cmake/nasm/Go/perl/libclang).
- **LLM boundary:** All LLM calls MUST go through `vox_actor_runtime::llm`; never hardcode vendor URLs or instantiate provider SDKs directly (`vox-code-audit` `llm_provider_call`).
- **Telemetry & Audit:** Follow [`docs/src/architecture/telemetry-trust-ssot.md`](docs/src/architecture/telemetry-trust-ssot.md). New `vox audit` subcommands emit schema-versioned JSONL.

## VoxLang Glue, Grammar & Code Intelligence

- **VoxLang-first automation:** Write project scripts as `.vox` files (`vox run scripts/foo.vox`); never add `.sh`, `.ps1`, `.py`, `.bat`, or `.cmd` under `scripts/` (exemptions: thin `scripts/vox-dev.sh`, `scripts/windows/vox-dev.ps1`, and `crates/vox-python-bridge/worker/**`).
- **Formatting Rust:** Never run `cargo fmt --all` on this workspace (overflows Windows `CreateProcess`); run `vox run scripts/fmt.vox` (dirty `.rs`) or `cargo fmt -p <crate>`.
- **Graphify & search:** Refresh with `vox graph refresh --auto` and use `vox graph query` / `vox graph coverage` / `vox graph crate-map` for structural/reachability questions; keep `rg` scoped to subdirectories (`crates/<pkg>/`).
- **Skills:** Check `vox skill list` / `vox skill search`; author skills in [agentskills.io](https://agentskills.io/specification) `SKILL.md` format under `.vox/skills/`, `.agents/skills/`, or `assets/skills/` (licensing verified via `SOURCES.toml`).

## Grammar Unification (Vox Source Syntax)

- **Syntax:** Bare-keyword blocks declare scope (`type`, `fn`, `component`, `state_machine`, `routes`, `module`, `actor`, `workflow`, `activity`, `table`, `query`, `mutation`, `server`, `tool`, `resource`, `form`, `index`); `@`-prefixed decorators modify declarations (`@pure`, `@require`, `@auth`, `@uses`, `@test`, `@durable`, `@scheduled`). Never add new bare keywords where a decorator works, and never emit retired `@endpoint` or `@component fn` forms.
- **Enforcement:** Functions calling network APIs need `@uses(net)`; `@pure fn` forbids I/O/async; `workflow` forbids non-deterministic builtins; boundary IDs require `Id[T]` and named error ADTs; never hand-edit `@generated-hash` files.

## Testing, Dependency Edges & Local CI Discipline

- **Test-first:** Every new Rust `pub fn` in `crates/*/src/**` and golden `fn` in `examples/golden/**/*.vox` requires an adjacent test (`tdd-guard`, `skeleton/untested-pub-api`). Tests feed MENS training rewards.
- **Local CI discipline (Required):** Hosted CI (`Check, Build, and Test (Rust)`) is the workspace gate; the laptop is not. Locally, verify **only touched crates**: `cargo check -p <crate>`, `cargo nextest run -p <crate>`, `cargo clippy -p <crate> -- -D warnings`, `pnpm --dir crates/vox-gui/ui exec vitest related <files> --run`, and fast `vox ci pre-push` (`<= 60s`). Never run `--workspace`, `vox ci pre-push --full`/`--complete`, untargeted UI Vitest, or `act` locally unless `FULL=1` is explicitly requested (enforced by `scripts/ci/test-scope-hook.mjs`).
- **No hardcoded job/CPU caps:** Never hardcode `[build] jobs` or static worker counts; use one `target/` per worktree (never symlink `target/`).
- **Build broker:** Always invoke plain `cargo` on `PATH` so the build broker coordinates machine-wide load; never call the real cargo binary by an explicit resolved path (`~/.cargo/bin/cargo`, `rustup run ... cargo`). Build `crates/vox-cargo-shim` with `--manifest-path crates/vox-cargo-shim/Cargo.toml`.
- **Dependency edges:** Prefer `-types`/`-core` crates or `<50`-line `// vox:defactored-from` helpers before adding workspace deps (`vox ci crate-edges`, `layers.toml`). Adding `exceptions` or updating baselines (`crate-edges.allow.v1.json`) is USER-AUTHORIZED-ONLY.
- **UI & PR hygiene:** Substantial GUI changes require Playwright specs (`crates/vox-gui/ui/e2e/`) and `pnpm --dir crates/vox-gui/ui typecheck`. Do not commit review screenshots outside `contracts/ci/evidence-asset-allowlist.v1.yaml`. Batch commits before pushing, self-review every hunk, never pattern-kill (`pkill -f` — use `vox ci free-binary` / `kill-stuck-tests`), and never edit another agent's worktree.

## Retired Surfaces

Never emit retired crates (`vox-dei` -> `vox-orchestrator`, `vox-ars` -> `vox-openclaw-runtime`, `vox-ludus` -> `vox-gamify`, `vox-lexer`/`vox-parser`/`vox-hir`/`vox-typeck` -> `vox-compiler`), retired `KbStore`/`KbRouter`/CRUD `vox_kb_*` tools, `@component fn`/`@endpoint`/`@py.import`, `TURSO_URL`/`VOX_TURSO_*`, or `Qwen 2.5`. Full table and replacements: [`contracts/documentation/retired-symbols.v1.yaml`](contracts/documentation/retired-symbols.v1.yaml) and [`agent-policy-companion-2026.md`](docs/src/contributors/agent-policy-companion-2026.md).

## Versioning Policy (SSOT)

- Workspace version SSOT is `Cargo.toml [workspace.package] version` (all `Plugin.toml` versions must match). Public GitHub pushes target `vox-foundation/*` (`vox`, `vox-axis`, `voxlang.org`, `vox-ops`); overlays in [`GEMINI.md`](GEMINI.md), [`CLAUDE.md`](CLAUDE.md), and [`.cursor/rules/`](.cursor/rules/) narrow this policy without replacing it.
