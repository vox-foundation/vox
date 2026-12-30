---
title: "Agent policy companion (2026)"
description: "Detailed rationale, workflows, historical bug-pattern notes, and federation guides supporting AGENTS.md."
category: "Contributors"
status: "current"
topic: "doc-governance"
domain: "documentation"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
---

# Agent policy companion (2026)

<!-- kb:summary -->
This companion page holds detailed rationale, historical incident notes, step-by-step workflows, and reference tables extracted from `AGENTS.md` so the always-loaded agent policy stays concise. It covers documentation generation and diff filtering, cryptography provider history, skills discovery and licensing, Graphify code-intelligence usage, perennial bug patterns, CodeRabbit review budgets, Vox language enforcement rules, build broker tuning, and multi-repository federation across the `vox-foundation` organization.
<!-- /kb:summary -->

Normative rules and non-negotiable invariants live in [AGENTS.md](../../../AGENTS.md). This page provides the supporting context.

## Generated documentation and cheap diffs

Tracked generated artifacts are marked `linguist-generated`/`-diff` in `.gitattributes`, collapsing in GitHub and local diffs (`docs/src/**/*.generated.md`, `contracts/reports/gui-surface-{coverage,registry}.v1.json`, `crates/vox-cli/tests/fixtures/command_catalog_paths_baseline.txt`, and `Cargo.lock`). Starlight-generated files (`docs/src/SUMMARY.md`, `docs/src/feed.xml`, `docs/src/architecture/architecture-index.md`) are `.gitignore`d. When reviewing a diff, read generator inputs rather than regenerated output, and let CI's `ssot-autoregen` job regenerate mechanical drift on PRs rather than opening post-merge fixup commits.

For documentation governance and KB taxonomy rules, see [Documentation governance](documentation-governance.md) and [How Vox documentation works](../architecture/docs-system-ssot.md). Note: LLM-authored pages must set `authorship: "llm-assisted"` / `"llm-generated"` with `authorship_model` and must never fabricate `human_attested_by` or set `training_eligible: true` without human review.

## Cryptography provider background

Two concerns are separated under [Cryptography SSOT](../architecture/cryptography-ssot-2026.md):

1. **Application crypto** must route through `vox-crypto` (`ChaCha20-Poly1305`, `BLAKE3`, `SHA3-256`, `ed25519`, `X25519`); direct imports of banned primitives are caught by `vox-code-audit` (`vox/crypto/banned-crate-import`).
2. **Transport crypto** (TLS/QUIC) lives in vetted dependencies recorded in [`contracts/crypto/transport-providers.v1.json`](../../../contracts/crypto/transport-providers.v1.json). The workspace intentionally carries `ring` (via `reqwest 0.12`) alongside `aws-lc-rs` (via `chromiumoxide` and `gix`→`jj-lib`→`vox-vcs`), checked against the resolved lockfile rather than manifest text.
3. **Build toolchain invariant:** clean clones must build using only pinned Rust, the platform C compiler, and Node+pnpm without requiring `cmake`, `nasm`, `Go`, `perl`, or `libclang`.

## Agent skills and Graphify details

- **Skills ecosystem:** Vox skills use [agentskills.io](https://agentskills.io/specification) `SKILL.md` directories parsed by `vox-plugin-host::skill_parser` and indexed via `vox-search`. Discovery walks `.vox/skills/`, `.agents/skills/`, `.claude/skills/`, user home equivalents, and `assets/skills/`. Never vendor non-redistributable skills; check `assets/skills/SOURCES.toml` and see [Skill ecosystem interop research](../architecture/skill-ecosystem-interop-research-2026-06-12.md).
- **Graphify (`vox graph`):** Native Rust AST graph (distinct from `scripts/coverage-graph/*.py`). Run `vox graph refresh --auto` after clones or large refactors, then query reachability (`vox graph coverage`), call/symbol lookup (`vox graph query`), crate fan-out (`vox graph crate-map`), or rebuild causes (`vox graph why-rebuilt`).

## VoxLang glue tiers and shell discipline

Automation lives in `.vox` scripts executed via `vox run` (type-checked, cross-platform, `vox.script.*` telemetry, free from shell approval friction):

| Need | Command | Notes |
| --- | --- | --- |
| Pure computation | `vox run --interp scripts/foo.vox` | Interpreter isolation; no compile |
| Script-shaped (default) | `vox run scripts/foo.vox` | Interpreter + repeatable `--caps` |
| Native compile (opt-in) | `vox run --mode script scripts/foo.vox` | Requires cargo + rustc |

Only `scripts/windows/vox-dev.ps1` and `scripts/vox-dev.sh` remain as thin bootstrap launchers, and `crates/vox-python-bridge/worker/**` holds the scoped Python worker exemption. For terminal execution policy and stdlib boundaries, see [Terminal execution policy SSOT](../architecture/terminal-exec-policy-ssot.md) and [Vox shell stdlib SSOT](../architecture/vox-shell-stdlib-ssot-2026.md).

## Perennial bug patterns

Derived from auditing `fix()` history (tracked in [Detector coverage ledger](detector-coverage-ledger.md)):

- **Toolchain-bump lint waves:** Cached clippy masks lints introduced on `rust-toolchain.toml` bumps; run fresh `CARGO_INCREMENTAL=0 cargo clippy --workspace --all-targets -- -D warnings` and `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps` when bumping the toolchain (`FULL=1`).
- **Doc fences as doctests:** Non-compiling Rust snippets fail `rustdoc`; use `text` fences, or `vox` + `// vox:skip` with a reason.
- **Async handler / test regressions:** Re-verify `async` functions and `await` emission after merges touching codegen or tests.
- **`vox-gui` fresh worktree setup:** Each worktree owns `target/`; building `vox-gui` requires building the release `vox` sidecar (`vox run scripts/gui-build.vox`) and `pnpm install && pnpm build` in `crates/vox-gui/ui` once per worktree.
- **Move + reformat merges:** When one branch moves an item and another edits/reformats its old site, git can duplicate definitions without conflict markers; after resolving conflicts, verify single definitions (`rg -c 'fn <name>'`) and `cargo check -p <crate>`.
- **Parallel-agent formatting drift:** Format dirty files via `vox run scripts/fmt.vox`; use `-- --all` only after multi-worktree merges.

## PR review, CodeRabbit, and CI workflow notes

- **CodeRabbit free tier:** Runs on demand (`@coderabbitai review` once when ready) on PRs with `<= 100` changed files; skipped on larger PRs. Always self-review every hunk before merge, verify security guards by mutation testing, and inspect committed objects (`git show <sha>:<path>`) rather than trusting a dirty/parallel working tree.
- **CI architecture & caching:** `ci.yml` gates PRs via `Check, Build, and Test (Rust)` (`linux`, sharded `tests` under `ci-gate`, and conditional `ui` with `typecheck` + Vitest coverage + Playwright). Workflow jobs are capped at 30 min (PR/merge_group) and 180 min (nightly) via `workflow-policy-guard`, require `concurrency:` with `cancel-in-progress: true` (`workflow-concurrency-guard`), and restrict `Swatinem/rust-cache`, `actions/cache`, and `setup-node` writes strictly to `main` (`vox ci cache-key-lint`) to protect the 10 GB LRU budget. Never quarantine PR failures into `ci-gate`. Local development verifies touched crates only (`cargo check -p <crate>`, `cargo nextest run -p <crate>`, `cargo clippy -p <crate> -- -D warnings`, `pnpm --dir crates/vox-gui/ui exec vitest related <files> --run`, and `vox ci pre-push`), while hosted CI runs workspace suites and nightly runs `llvm-cov`. Full tier details live in [Local CI parity (pre-push)](local-ci-pre-push.md) and [CI runner contract](../ci/runner-contract.md).

## Vox language enforcement rules

Applied to `.vox` files and enforced by `vox stub-check` and runtime checks ([Language rules plan](../architecture/vox-language-rules-and-enforcement-plan-2026.md)):

- **Effects:** Functions calling `http.*`, `net.*`, `fetch(`, `populi.*`, or `std.http.*` require `@uses(net)`. `@pure fn` forbids I/O, randomness, time, logging, and `async/await`. `workflow` bodies forbid non-deterministic builtins (`time.now()`, `random.*()`, `uuid()`, `crypto.random_bytes()`).
- **Type boundaries:** Boundary IDs require `Id[T]` (`vox/types/id-required-at-boundary`); public boundary errors require named ADTs (`vox/types/anonymous-error-type`).
- **Decorators vs keywords:** Use `@durable fn`, `@pure fn`, `@scheduled fn`; bare keywords are reserved for scope declarations (`actor`, `workflow`, `activity`, `fn`, `type`, `component`, `routes`, `module`, `state_machine`) plus data-layer heads (`table`, `query`, `mutation`, `server`, `tool`, `resource`, `form`, `index`).
- **State machines & generated headers:** Every state needs an outgoing `->` transition or `// terminal`; never hand-edit `@generated-hash` files.

## Retired Surfaces (Reference)

Do not reintroduce retired crates, syntax, tools, or environment variables. The authoritative machine-enforced registry lives in [Retired symbols SSOT](../../../contracts/documentation/retired-symbols.v1.yaml), with a concise session-critical summary in [`AGENTS.md`](../../../AGENTS.md#retired-surfaces) and enforcement via `vox ci retired-symbol-check`. When marking vestigial migration shims that must remain temporarily, annotate them with `// vox-deprecated-since="0.6.0" retire-by="0.8.0" reason="..." canonical="..."` (`vox ci retirement-audit`).

## Build broker and multi-repository federation

- **Build broker (`cargo` shim):** Always invoke `cargo` via `PATH` (never `~/.cargo/bin/cargo` or `rustup run ... cargo`) so machine-wide admission control works ([Build broker usage](build-broker-usage.md)). `crates/vox-cargo-shim` is built standalone with `--manifest-path crates/vox-cargo-shim/Cargo.toml`.
- **Federation (`vox-foundation` org):** The consolidated ecosystem consists of `vox` (`.`, public monorepo including compiler, runtime, MCP, MENS, `crates/vox-gui`, and `docs-astro`), `vox-ops` (`../vox-ops`, optional private telemetry + Coolify stack), and standalone `vox.education` (kept separate and unfederated). The former mirror repos `vox-axis` and `voxlang.org` are archived into `vox`. Read [Monorepo to multirepo flywheel SSOT](../architecture/monorepo-to-multirepo-flywheel-ssot-2026.md) and [Cross-repo federation SSOT](../architecture/cross-repo-federation-and-standalone-sovereignty-ssot-2026.md) before modifying shared surfaces. Architecture diagrams in READMEs must be raster `.webp`/`.png` (never hand-drawn `.svg`), and public pushes target `vox-foundation/vox.git`.
