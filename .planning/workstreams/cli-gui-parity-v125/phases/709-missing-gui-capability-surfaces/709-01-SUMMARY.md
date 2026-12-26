# Phase 709 Summary: Missing Capability Representation in Vox Axis GUI

**Plan:** `709-01-PLAN.md`  
**Status:** Complete (2026-12-25)  
**Requirements Verified:** `SURF-01`, `SURF-02`, `SURF-03`, `SURF-04`, `SURF-05`

## Artifacts Modified

- `crates/vox-gui/ui/src/components/surfaces/Flow/AgentFlow.tsx` — Added **Durable Workflows (`vox workflow {ls, preview, signal, drain}`)** panel alongside the **Sub-Agent Swimlanes (`ConciliumView`)** tab toggle (defaults to `swimlanes` with `tabIndex={0}` for compatibility with existing callers and tests).
- `crates/vox-gui/ui/src/components/surfaces/Models/ModelsView.tsx` — Added `ModelCostsPricingCard` (`vox model costs --json` / `vox model pricing --json`) with `voxTransport` import, replacing retired `Mercatus`.
- `crates/vox-gui/ui/src/components/surfaces/Populi/PopuliPeerMasterPanel.tsx` — Added `populi-iroh-pairing-card` (`vox mesh id · vox mesh join <ticket> · vox mesh verify-live`) and updated enrollment hint to `vox mesh join`.
- `crates/vox-gui/ui/src/components/surfaces/Settings/SettingsView.tsx` — Updated mesh peer hint to `vox mesh join` and added read-only `Localization coverage` row (`vox l10n status` / `vox l10n sync --dry-run`).
- `crates/vox-gui/ui/src/components/surfaces/DocReader/DocReaderPanels.tsx` — Added `doc-diagram-check-card` (`vox diagram check`).

## Verification Outputs

- Targeted Vitest suites across Phase 709 & 710: **`20/20` files, `211/211` tests passed** (including `AgentFlow.test.tsx` **`6/6`**).
- `pnpm --dir crates/vox-gui/ui typecheck` (`task-784`): **0 errors** in all Phase 709 modified files (6 pre-existing errors remain in untouched HEAD files: `FreePoolRiskStrip.tsx:80`, `TaskCockpit.tsx:120`, `HarnessRiver.tsx:50,64`, `ParallelBatchConfirm.tsx:32,109`).
- `cargo run --broker-run-timeout 900 -p vox-cli -- ci gui-cli-claims`: **`gui-cli-claims: OK (0 findings)`**.
