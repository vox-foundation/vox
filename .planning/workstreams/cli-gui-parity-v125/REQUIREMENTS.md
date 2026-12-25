# Requirements: Two-Way CLI ↔ GUI Parity, Honest Surface Curation, Reverse CLI Closure & Drift-Proof Agent/Human Telemetry

**Milestone:** `v12.5` (`--ws cli-gui-parity-v125`)  
**Phases:** `706–711`  
**Defined:** 2026-12-25  
**Core Value:** Maintain strict, machine-verified two-way truth between `vox-cli` / `vox-ml-cli`, Vox Axis (`vox-gui`), and MCP/Tauri operator capabilities so neither humans nor agents encounter dead surfaces, hanging commands, or hallucinated CLI invocations.

---

## v12.5 Requirements

### Phase 706 — Two-Way Parity SSOT, `vox-ml-cli` Deep Schema Export & `gui-cli-claims` Gate (`SSOT`, `GATE`)

- [ ] **SSOT-01**: Publish `docs/src/architecture/cli-gui-two-way-parity-ssot-2026.md` documenting the 5-pass audit ledger, 6 systemic root causes, `execution_profile` taxonomy, and two-way Tauri/MCP/CLI parity invariants with verified `vox-diagram` blocks.
- [ ] **GATE-01**: Export `contracts/cli/ml-cli-surface.v1.json` from `vox-ml-cli` (`mens`, `populi`, `oratio`, `mesh`) clap `CommandFactory` and merge into `CliSurface` so `docs_cli_claims` and `Catalog` validate delegated subcommands and flags (closing the `is_delegated` blind spot).
- [ ] **GATE-02**: Implement `vox ci gui-cli-claims` scanning `crates/vox-gui/ui/src/**/*.{ts,tsx}` (non-test) and `crates/vox-gui/vox_src/**/*.vox` for `$ vox ...` claims, `cli_command` props, `FALLBACK_ROWS`, `WORKFLOW_RECIPES`, and `executeCommand` / `execute_command` call sites against `CliSurface` + sidecar feature flags + required positionals.
- [ ] **GATE-03**: Add `execution_profile` (`oneshot | interactive_tty | long_lived_daemon | stdin_secret`) to `command-registry.yaml` / `CommandCatalogEntry` and replace the blind `effective_tier` `None -> GenericForm` auto-pass in `gui_coverage_gate.rs` with profile-aware validation.
- [ ] **GATE-04**: Extend `command-backends.v1.yaml` and `capability-index` with `parity_disposition` (`cli_paired | host_shell_only | internal_plumbing | waived_with_rationale`) and ratchet unpaired operator Tauri/MCP capabilities via `contracts/capabilities/two-way-parity-ratchet.v1.json`.

### Phase 707 — GUI Surface Curation, Broken `execute_command` Remediation & Zero-Hallucination Sweep (`CURATE`, `FIX`)

- [ ] **CURATE-01**: Retire `coderabbit` from primary navigation (`coderabbit -> policies` redirect alias), delete `CodeRabbitView.tsx` and `crates/vox-gui/src/commands/coderabbit.rs`, and reconcile `surface-registry.v1.yaml` + `coverage-exemptions.v1.yaml` + `dedicated-floor-ratchet.v1.json`.
- [ ] **CURATE-02**: Retire standalone `mercatus` (`mercatus -> models` redirect alias), delete `Mercatus.tsx` and `crates/vox-gui/src/commands/mercatus.rs` (`storage-tier/price-watch.config.json`), and remove the `view_key: null` ghost row (`surface-0`) plus dead `Matrix.tsx` and legacy `Activity/` files.
- [ ] **CURATE-03**: Repair all 18 missing/wrong `cli_group` bindings in `contracts/gui/surface-registry.v1.yaml` (`chat -> chat`, `console -> term`, `harness -> harness`, `policies -> policy`, `flow -> workflow`, `mesh -> mesh`, `vox-search -> graph`, `approvals -> approvals`, `tasks -> tasks`, etc.).
- [ ] **FIX-01**: Fix all 7 broken `execute_command` call sites: `App.tsx` (`/audit` -> `['audit', 'core']`), `RepositoryProbeGrid.tsx` (`['repo', 'status', '--json']`, `['audit', 'core']`, `['vcs', 'status']`/`['status']`), `ImperiumInspector.tsx` & `LudusSandbox.tsx` (use brokered crate audit/test IPC or valid `vox` commands instead of `vox check -p` / `--crate`), `MensTrainingView.tsx` (`handleHotSwapServeCell` -> `mens_serve_start`; `mens-kiln-tree-btn` -> valid `mens corpus` invocation without nonexistent `--spoke`), and `CommandCatalogForm.tsx` (`WORKFLOW_RECIPES` + profile-gated `Catalog` execution).
- [ ] **FIX-02**: Eliminate all 10 hallucinated CLI strings across `ApprovalsView.tsx`, `ModelsView.tsx`, `PoliciesView.tsx`, `GsdStudioView.tsx`, `HarnessHealthView.tsx`, `DocReaderPanels.tsx`, `TerminalTab.tsx`, `ExplorerView.tsx` (`FALLBACK_ROWS`), `SettingsView.tsx`, and `PopuliPeerMasterPanel.tsx` so `vox ci gui-cli-claims` passes with `0` violations.

### Phase 708 — Reverse Parity Closure: GUI/MCP-Only Operator Workflows Exposed in `vox-cli` (`REV`)

- [ ] **REV-01**: Ship `vox approvals {list, show, approve, reject, allowlist}` backed by the same orchestrator/MCP approval store as `ApprovalsView`, paired in `contracts/operations/catalog.v1.yaml`.
- [ ] **REV-02**: Ship `vox tasks {list, submit, reprioritize, rename, cancel, done}` (visible alias `hopper`) backed by the same Hopper queue RPCs as `TasksView`, paired in `catalog.v1.yaml`.
- [ ] **REV-03**: Ship `vox model {active, set <model_id>}` backed by `vox_models_preference_set` / `vox_models_preference_get`, matching `ModelsView` 1-click active model selection.
- [ ] **REV-04**: Extend `vox chat` (preserving bare `vox chat "<message>"` compatibility) with `sessions`, `history`, `fork`, `rewind`, and `posture` subcommands matching `Loquela` session controls.
- [ ] **REV-05**: Forward top-level `vox mesh` in `crates/vox-cli/src/lib.rs` to `vox-ml-cli` (`MensSubcommand::Mesh`) and add ergonomic `vox status` (`vox repo status` + VCS summary) so CLI, GUI, and docs share identical top-level nouns.

### Phase 709 — Missing Capability Representation in Vox Axis GUI (`SURF`)

- [ ] **SURF-01**: Repurpose `AgentFlow.tsx` (`view_key: flow`, **Durable Workflows**) into a genuine `vox workflow {ls, preview, signal, drain}` inspector with content-hash drain status, dry-run activity schedule preview, signal sender, and cross-link to `Sub-Agents` (`ConciliumView`).
- [ ] **SURF-02**: Add **Iroh QUIC Peer Pairing (`vox mesh id` / `vox mesh join <ticket>` / `untrust` / `rotate`)** and **`vox mesh verify-live` Hardware/Residency Reality Probe** panels to `Populi` (`Mesh`) and `Settings -> Mesh`.
- [ ] **SURF-03**: Add real **Model Costs, Pricing & Spend Burn (`vox model costs` / `vox model pricing`)** tab inside `ModelsView` (replacing retired `Mercatus`).
- [ ] **SURF-04**: Register `l10n` in `domains.v1.yaml` / `command-registry.yaml` and add a **Localization Coverage & Dry-Run Delta (`vox l10n status` / `sync --dry-run`)** panel in `Settings -> Appearance & Locale`.
- [ ] **SURF-05**: Add a **VoxDiagram Validator & Live SVG Preview (`vox diagram check` / `render`)** workbench drawer in `DocReader` (`Doc Dock`).

### Phase 710 — Multi-Channel Drift Warnings & Parity Intelligence for Agents and Humans (`WARN`)

- [ ] **WARN-01**: Add a `< 150 ms` `cli_gui_parity` check to `vox doctor` (reporting broken GUI CLI claims, unpaired operator capabilities, and stale `graph-coverage.v1.json` / `gui-surface-coverage.v1.json` git SHAs with exact regeneration commands).
- [ ] **WARN-02**: Wire path-scoped `gui-cli-claims` + `two-way-parity-ratchet` + `ml-cli-surface` sync checks into fast `vox ci pre-push` and `vox ci ssot-drift`.
- [ ] **WARN-03**: Enrich `vox explain`, `vox features --json`, and MCP tool discovery responses with `cli_equivalent`, `gui_surface`, `execution_profile`, and `parity_warnings` so coding agents never guess nonexistent CLI verbs or invoke TTY-only commands headlessly.
- [ ] **WARN-04**: Surface a **Two-Way Parity & Graph Freshness Strip** + `Unpaired / Drift` filter in `ExplorerView` and a 1-click **GUI ↔ CLI Parity Audit** card in `HarnessHealthView`, plus update `Catalog` to route `interactive_tty` commands to `Scriptorium Console` and `long_lived_daemon` commands to supervised service controls.

### Phase 711 — End-to-End Mutation Verification, Vitest/Playwright Gate & Documentation Sync (`VER`)

- [ ] **VER-01**: Prove every new security/parity guard (`gui-cli-claims`, `execution_profile` gate, `two-way-parity-ratchet`, `ml-cli-surface` validator) by adversarial mutation test (planted hallucinated CLI flag, planted daemon `executeCommand`, planted unpaired Tauri command all fail closed).
- [ ] **VER-02**: Update `crates/vox-gui/README.md` and `docs/src/architecture/where-things-live.md` to reflect the curated view inventory (`coderabbit` & `mercatus` retired/folded, `flow` durable workflows, new `vox approvals`/`tasks`/`mesh` twins) with `0` `docs-cli-claims` or `audit docs` findings.
- [ ] **VER-03**: Pass targeted Rust tests (`vox-cli`, `vox-cli-ci`, `vox-cli-research`, `vox-ml-cli`, `vox-gui`), `pnpm --dir crates/vox-gui/ui typecheck`, related Vitest suites, Playwright E2E navigation/surface honesty specs, and fast `vox ci pre-push` (`<= 60s`).

---

## Out of Scope

| Feature | Reason |
|---------|--------|
| Re-introducing external CodeRabbit integration in default builds | Explicitly retired by `contracts/gui/coverage-exemptions.v1.yaml`; native `vox audit code` replaces it. |
| Retaining `storage-tier/price-watch.config.json` hardware price watcher | Unrelated external config masquerading as `vox model costs`; real model costs/pricing move into `ModelsView`. |
| Changing `layers.toml`, `crate-edges.allow.v1.json`, or `transport-providers.v1.json` | User-authorized-only baselines; all parity gates fit existing layer boundaries. |

---

## Traceability

| Requirement | Phase | Status |
|---|---|---|
| `SSOT-01`, `GATE-01`, `GATE-02`, `GATE-03`, `GATE-04` | Phase 706 | Pending |
| `CURATE-01`, `CURATE-02`, `CURATE-03`, `FIX-01`, `FIX-02` | Phase 707 | Pending |
| `REV-01`, `REV-02`, `REV-03`, `REV-04`, `REV-05` | Phase 708 | Pending |
| `SURF-01`, `SURF-02`, `SURF-03`, `SURF-04`, `SURF-05` | Phase 709 | Pending |
| `WARN-01`, `WARN-02`, `WARN-03`, `WARN-04` | Phase 710 | Pending |
| `VER-01`, `VER-02`, `VER-03` | Phase 711 | Pending |

**Coverage:**
- v12.5 requirements: `27` total
- Mapped to phases: `27`
- Unmapped: `0`

---
*Requirements defined: 2026-12-25*
*Last updated: 2026-12-25 after milestone v12.5 initialization*
