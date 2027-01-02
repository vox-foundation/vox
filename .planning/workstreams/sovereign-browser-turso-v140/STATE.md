---
gsd_state_version: "1.0"
milestone: v14.0
milestone_name: "Path A Lean Sovereign Browser Architecture, Canonical WASM Compute, Unified TursoDB & 2-Lane Python AI"
current_phase: 786
current_phase_name: "Docs, voxlang.org, Federated READMEs, Codex Audit & Closure"
status: shipped
last_activity: 2027-01-02
progress:
  total_phases: 7
  completed_phases: 7
  total_plans: 7
  completed_plans: 7
  percent: 100
---

# Project State

## Project Reference

See: `.planning/PROJECT.md` (shared; `## Current Milestone` unchanged while workstream is active)  
Workstream: `sovereign-browser-turso-v140`  
Phase Range: `780–786` (Path A Lean consolidation; continues after Milestone `v13.6` Phase `779`)  
Branch: `feat/v14.0-sovereign-browser-turso` (PR #1059)  
Target Isolation: `VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=sovereign-browser-turso-v140`

**Core value:** Delete `vox-codegen-svelte` (`Target::SvelteTs`), unify browser UI emission on compiler-optimized **React 19 + Fine-Grained Signals** (`Target::TypeScript` / `--target=web` alias), wire all **35 VUV v2 checks + `Vox.toml` topology guards** into `vox check`, ship canonical **`@place(compute)` WASM compute**, unify **TursoDB** (native `INSERT ... RETURNING` + `flush_sync` + browser `local-first` OPFS / `client-server` / `ephemeral` topologies), deliver **2-Lane Python AI** (WebGPU/ONNX/SafeTensors + host Arrow IPC + 7 curated AI `.vox.pyi` sidecars), measure all **12 empirical dimensions**, and update docs/`voxlang.org`/READMEs under Doubt-Driven Development.

## Current Position

Phase: 786 (`Docs, voxlang.org, Federated READMEs, Codex Audit & Closure`) — COMPLETE
Plan: 7 of 7 phases executed
Status: Milestone v14.0 shipped — PR #1059 (`28/28` requirements verified, `786-REVIEW.md`/`786-REVIEW-FIX.md` `19/19` CR+WR fixed, `786-SECURITY.md` `threats_open: 0`, `v14.0-MILESTONE-AUDIT.md` `status: passed`).
Last activity: 2027-01-02 — Completed all follow-ups (`layers.toml` cleanup, 4 clippy/dead-code fixes, 3 remaining KB docs, `commands::build` e2e tests), `/gsd-code-review --fix`, `ship:pre` security gate, and shipped PR #1059 (https://github.com/vox-foundation/vox/pull/1059) from clean branch off `origin/main`.

## Path A Decisions (Owner-Approved Relaxations)

1. **Unified React 19 + Fine-Grained Signals (`Target::TypeScript` / `--target=web`):** Delete `vox-codegen-svelte` (`Target::SvelteTs`) immediately; drop bespoke `@vox/web-signals` DOM reconciler, bespoke pure-Rust JS bundler, and dual-Fiber `createPortal` seam.
2. **2-Lane Python AI (Drop Pyodide):** Drop 60 MB CPU-bound browser Pyodide wheels; ship Browser WebGPU/ONNX/SafeTensors (`E-WEBGPU-F64-UNSUPPORTED`) + Native/Server `vox-python-bridge` Arrow IPC + 7 curated AI `.vox.pyi` sidecars.
3. **Unified TursoDB (Drop Custom Tier-B IndexedDB Snapshot Pager & Browser `@durable workflow`):** Native `GuardedConnection` + `INSERT ... RETURNING` + `last_insert_rowid` ban + `flush_sync` (`db.push().await`). Browser 3 topologies: `local-first` (OPFS + `@tursodatabase/sync-wasm` under COOP/COEP), `client-server` (typed RPC to server TursoDB), `ephemeral` (`:memory:` demo). Enforce `E-WORKFLOW-SERVER-ONLY` on browser-only topologies.
4. **Playground:** Keep precomputed static output + stateless `eval.voxlang.org` (no `#[cfg(feature = "native")]` slicing across `vox-compiler`/`vox-codegen`).

## Blockers and Concerns (`USER-AUTHORIZED-ONLY` Gates)

- Do **NOT** edit `docs/src/architecture/layers.toml` (record proposed removal of `projection-bundle-svelte-emit-boundary` for owner sign-off), `contracts/ci/crate-edges.allow.v1.json`, `contracts/ci/fan-in-snapshot.v1.json`, `contracts/crypto/transport-providers.v1.json`, or `contracts/documentation/kb-facet-backlog.v1.yaml`.
- No git mutations (`git add/commit/push/reset/checkout/restore/stash/clean`).
- Keep `VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=sovereign-browser-turso-v140` on every Cargo command.
