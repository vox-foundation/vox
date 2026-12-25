# Roadmap: Two-Way CLI ↔ GUI Parity, Honest Surface Curation, Reverse CLI Closure & Drift-Proof Agent/Human Telemetry

**Milestone:** `v12.5`  
**Workstream:** `cli-gui-parity-v125`  
**Phase Numbering:** Continuing cleanly after `v12.4` (`Phases 701–705`) → `Phases 706–711`

## Overview

Eliminate two-way drift between `vox-cli` / `vox-ml-cli` and Vox Axis (`vox-gui`): close the CI blind spots (`is_delegated`, `docs_cli_claims` ignoring GUI code, `effective_tier` blind auto-pass, unjoined Tauri IPC), retire/fold dishonest surfaces (`coderabbit`, `mercatus`, `Matrix`, `Activity`, `surface-0`), repair every runtime-broken `execute_command` call and hallucinated CLI claim, expose missing GUI and reverse CLI capabilities symmetrically, and surface live parity/freshness warnings to every human and coding agent.

## Phases

- [x] **Phase 706: Two-Way Parity SSOT, `vox-ml-cli` Deep Schema Export & `gui-cli-claims` Gate** — `SSOT-01`, `GATE-01..04`
- [x] **Phase 707: GUI Surface Curation, Broken `execute_command` Remediation & Zero-Hallucination Sweep** — `CURATE-01..03`, `FIX-01..02`
- [x] **Phase 708: Reverse Parity Closure: GUI/MCP-Only Operator Workflows Exposed in `vox-cli`** — `REV-01..05`
- [x] **Phase 709: Missing Capability Representation in Vox Axis GUI** — `SURF-01..05`
- [x] **Phase 710: Multi-Channel Drift Warnings & Parity Intelligence for Agents and Humans** — `WARN-01..04`
- [x] **Phase 711: End-to-End Mutation Verification, Vitest/Playwright Gate & Documentation Sync** — `VER-01..03`

## Phase Details

### Phase 706: Two-Way Parity SSOT, `vox-ml-cli` Deep Schema Export & `gui-cli-claims` Gate

**Goal:** Codify the 5-pass audit ledger in the Architecture SSOT and build the missing automated gates (`ml-cli-surface.v1.json`, `vox ci gui-cli-claims`, `execution_profile`, and `two-way-parity-ratchet.v1.json`) before touching GUI/CLI behavior so every subsequent phase is machine-verified.  
**Model Routing:** `Carbon` / `Neon`  
**Depends on:** Nothing  
**Requirements:** `SSOT-01`, `GATE-01`, `GATE-02`, `GATE-03`, `GATE-04`  
**Doubt Hypotheses:**
- Delegated `vox-ml-cli` groups (`mens`, `populi`, `oratio`, `mesh`) hide flag drift (like `--spoke` on `mens corpus generate`) unless exported via clap `CommandFactory`.
- Promoting `None -> GenericForm` without an `execution_profile` passes CI while hanging `execute_command` on daemons and TTY commands.  
**Success Criteria:**
1. `docs/src/architecture/cli-gui-two-way-parity-ssot-2026.md` passes `vox --json diagram check` and contains the complete verified audit tables.
2. `contracts/cli/ml-cli-surface.v1.json` enumerates real `vox-ml-cli` subcommands/flags and is loaded by `CliSurface`.
3. `vox ci gui-cli-claims` detects all known hallucinated GUI CLI strings and broken `execute_command` call sites in report mode (ready to flip blocking after Phase 707).
4. `command-registry.yaml` / `CommandCatalogEntry` carries `execution_profile`, and `two-way-parity-ratchet.v1.json` records the current baseline of unpaired operator capabilities.

### Phase 707: GUI Surface Curation, Broken `execute_command` Remediation & Zero-Hallucination Sweep

**Goal:** Remove dishonest/dead GUI surfaces (`coderabbit`, `mercatus`, `Matrix.tsx`, legacy `Activity/`, `surface-0`), repair `surface-registry.v1.yaml` `cli_group` bindings, fix all 7 runtime-broken `execute_command` call sites, and scrub all 10 hallucinated CLI strings.  
**Model Routing:** `Neon` / `Helium`  
**Depends on:** Phase 706  
**Requirements:** `CURATE-01`, `CURATE-02`, `CURATE-03`, `FIX-01`, `FIX-02`  
**Doubt Hypotheses:**
- Removing `coderabbit` or `mercatus` could break `dedicated-floor-ratchet.v1.json` or navigation tests unless redirect aliases (`coderabbit -> policies`, `mercatus -> models`) and registry counts update atomically.
- Fixing `execute_command` silently swallowed `.catch(() => {})` sites may surface real backend/permission errors that need honest toast/inline error states.  
**Success Criteria:**
1. Zero references to `CodeRabbitView`, `coderabbit.rs`, `Mercatus.tsx`, `mercatus.rs`, `Matrix.tsx`, legacy `Activity/`, or `view_key: null` remain in active GUI routing or `SURFACE_REGISTRY`.
2. All 18 missing/wrong `cli_group` links in `surface-registry.v1.yaml` match canonical CLI groups.
3. All 7 broken `execute_command` sites execute valid non-daemon commands or supervised Tauri IPC (`mens_serve_start`).
4. `vox ci gui-cli-claims` exits `0` with zero violations across non-test `.ts`/`.tsx`/`.vox` GUI files.

### Phase 708: Reverse Parity Closure: GUI/MCP-Only Operator Workflows Exposed in `vox-cli`

**Goal:** Expose the 5 highest-value GUI/MCP operator workflows as first-class `vox-cli` commands (`vox approvals`, `vox tasks`, `vox model active|set`, `vox chat` session/posture subcommands, top-level `vox mesh` forwarding & `vox status`).  
**Model Routing:** `Neon` (orchestrator/CLI command wiring) + `Helium` (catalog pairing & unit tests)  
**Depends on:** Phase 707 (can parallelize non-overlapping CLI modules carefully with Phase 709 UI design)  
**Requirements:** `REV-01`, `REV-02`, `REV-03`, `REV-04`, `REV-05`  
**Doubt Hypotheses:**
- Adding subcommands to `vox chat` breaks bare `vox chat "hello"` unless `#[command(args_conflicts_with_subcommands = true)]` preserves positional default parsing.
- Forwarding `vox mesh` to `vox-ml-cli` must remain feature-safe when `vox-cli` builds without optional ML/GPU features.  
**Success Criteria:**
1. `vox approvals`, `vox tasks` (alias `hopper`), `vox model active|set`, `vox chat sessions|history|fork|rewind|posture`, `vox mesh`, and `vox status` parse, execute, emit `--json`, and pass targeted unit tests.
2. Bare `vox chat "ping"` remains backwards-compatible.
3. Each new CLI command is paired with its MCP/GUI twin in `contracts/operations/catalog.v1.yaml`, lowering the unpaired count in `two-way-parity-ratchet.v1.json`.

### Phase 709: Missing Capability Representation in Vox Axis GUI

**Goal:** Give real, dedicated GUI representations to Vox's missing first-class capabilities: Durable Workflows (`flow`), Iroh QUIC Mesh Pairing & `verify-live`, real Model Costs/Pricing/Budget in `ModelsView`, Localization (`vox l10n`), and `VoxDiagram` live validation/preview in `Doc Dock`.  
**Model Routing:** `Neon` / `Helium`  
**Depends on:** Phases 707, 708  
**Requirements:** `SURF-01`, `SURF-02`, `SURF-03`, `SURF-04`, `SURF-05`  
**Doubt Hypotheses:**
- `AgentFlow.tsx` callers/tests may assume `ConciliumView` swimlanes live under `flow`; keep `Sub-Agents` cross-linked clearly and update specs atomically.
- `vox l10n` belongs to in-flight `v12.2` files — read current `l10n.rs` exports before wiring and keep GUI integration strictly read-only status + dry-run delta.  
**Success Criteria:**
1. `flow` renders live `vox workflow {ls, preview, signal, drain}` state and links cleanly to `Sub-Agents`.
2. `Populi`/`Settings -> Mesh` support Iroh ticket pairing (`vox mesh id`, `join`, `untrust`, `rotate`) and `verify-live` probe output.
3. `ModelsView` includes real `vox model costs` & `vox model pricing` views replacing retired `Mercatus`.
4. `Settings -> Appearance & Locale` shows `vox l10n status` coverage & `sync --dry-run` token estimates; `Doc Dock` embeds `vox diagram check|render` live preview.

### Phase 710: Multi-Channel Drift Warnings & Parity Intelligence for Agents and Humans

**Goal:** Make two-way drift impossible to miss by wiring warnings and exact remediation commands across `vox doctor`, `vox ci pre-push`, `vox ci ssot-drift`, `vox explain`, `vox features --json`, MCP discovery metadata, `ExplorerView`, `HarnessHealthView`, and `Catalog`.  
**Model Routing:** `Neon` / `Helium`  
**Depends on:** Phases 706, 707, 708, 709  
**Requirements:** `WARN-01`, `WARN-02`, `WARN-03`, `WARN-04`  
**Doubt Hypotheses:**
- Adding parity checks to `vox doctor` or `pre-push` must stay `< 150 ms` / `<= 60s` total using cached surface JSON and git diff path scoping.  
**Success Criteria:**
1. `vox doctor` runs `cli_gui_parity` in `< 150 ms` and flags stale `graph-coverage.v1.json` / `gui-surface-coverage.v1.json` SHAs with exact rebuild commands.
2. Path-scoped `vox ci pre-push` runs `gui-cli-claims` + `two-way-parity-ratchet` + `ml-cli-surface` check when relevant crates/contracts change.
3. `vox explain` / `vox features --json` / MCP discovery include `cli_equivalent`, `gui_surface`, `execution_profile`, and `parity_warnings`.
4. `Catalog` blocks raw `execute_command` for `interactive_tty` / `long_lived_daemon` commands and routes them to `Scriptorium Console` / supervised service panels; `ExplorerView` shows parity/freshness strip & filter.

### Phase 711: End-to-End Mutation Verification, Vitest/Playwright Gate & Documentation Sync

**Goal:** Prove every guard fails closed under adversarial mutation tests, align README and `where-things-live.md` docs with zero drift, and run targeted Rust, TypeScript, Vitest, Playwright, and fast `pre-push` gates.  
**Model Routing:** `Carbon` Gate  
**Depends on:** Phases 706–710  
**Requirements:** `VER-01`, `VER-02`, `VER-03`  
**Success Criteria:**
1. Adversarial mutation tests prove `gui-cli-claims`, `execution_profile` guard, `ml-cli-surface` check, and `two-way-parity-ratchet` fail closed on planted drift and revert cleanly.
2. `crates/vox-gui/README.md` and `docs/src/architecture/where-things-live.md` match the curated surfaces with `0` `docs-cli-claims` findings.
3. Targeted `cargo nextest run -p <crate>`, `pnpm --dir crates/vox-gui/ui typecheck`, related Vitest, Playwright E2E navigation/honesty specs, and fast `vox ci pre-push` exit `0`.

## Progress

| Phase | Plans Complete | Status | Completed |
|---|---|---|---|
| 706. Two-Way Parity SSOT, `vox-ml-cli` Schema & `gui-cli-claims` Gate | 1/1 | Complete | 2026-12-25 |
| 707. GUI Surface Curation & Broken Command Remediation | 1/1 | Complete | 2026-12-25 |
| 708. Reverse CLI Twins for GUI & MCP Workflows | 1/1 | Complete | 2026-12-25 |
| 709. Missing Capability Representation in Vox Axis GUI | 1/1 | Complete | 2026-12-25 |
| 710. Multi-Channel Drift Warnings & Parity Intelligence | 1/1 | Complete | 2026-12-25 |
| 711. Mutation Proofs, Playwright E2E & Documentation Sync | 1/1 | Complete* | 2026-12-25 |

**Coverage:** `27/27` requirements mapped (`100%`).

---
*Roadmap created: 2026-12-25*
