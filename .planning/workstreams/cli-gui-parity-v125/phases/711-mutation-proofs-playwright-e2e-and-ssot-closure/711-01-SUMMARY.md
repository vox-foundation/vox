# Phase 711 Summary: End-to-End Verification, Code Review, Playwright E2E & Milestone Closure

**Plan:** `711-01-PLAN.md`  
**Review:** [711-REVIEW.md](file:///Users/brbrainerd/dev/vox/.planning/workstreams/cli-gui-parity-v125/phases/711-mutation-proofs-playwright-e2e-and-ssot-closure/711-REVIEW.md) (`WR-01`..`WR-04` and `IN-01` fixed; `IN-02` noted)  
**Status:** Complete — all deferred items resolved (2026-12-25)  
**Requirements Verified:** `VER-01`, `VER-02`, `VER-03`

## Artifacts Modified

- `crates/vox-gui/README.md` — Reconciled view table rows for `flow` (Durable Workflows), retired `mercatus -> Models`, and retired `coderabbit -> Policies / vox audit code`.
- `docs/src/architecture/where-things-live.md` — Added `gui_cli_claims.rs`, `ml-cli-surface.v1.json`, `two-way-parity-ratchet.v1.json`, `cli_gui_parity.rs`, `approvals.rs`, `tasks.rs`, `status.rs`, `model/mod.rs`, and `chat.rs`.
- `docs/src/how-to/how-to-train-mens-macos-metal.md:37-38` — Fixed real doc drift caught by `ml-cli-surface.v1.json` (`vox mens download` → `vox mens hub download`).
- `crates/vox-gui/ui/e2e/cli-gui-parity.spec.ts` — Added Playwright E2E spec verifying `coderabbit -> policies` / `mercatus -> models` redirects, `flow` tabs, `models` costs/pricing card, `explorer-parity-strip`, and `harness-health` `GUI ↔ CLI Claims Audit`.
- **Pre-existing unrelated failures resolved:**
  - `tsc`: `FreePoolRiskStrip.tsx:80`, `TaskCockpit.tsx:120`, `HarnessRiver.tsx:54,68`, `ParallelBatchConfirm.tsx:32,109`.
  - Vitest: `ProvenanceHoverPopover.tsx` (`Clutch:` → `Mode:`, `Cascade & Escalation` → `Fallbacks & Escalation`), `Sidebar.tsx:734-738` (localized `settings` `ariaLabel`), `Sidebar.test.tsx:307-335` (passed POL-01 `onSessionChange`/`onCreateSession` props).
- **Code-review fixes (`711-REVIEW.md`):**
  - `tasks.rs:64` (`WR-01`): propagate `orch.hopper.list` error instead of swallowing to empty list.
  - `approvals.rs:78` (`WR-02`): forward `--mode` to `vox_pending_approvals`.
  - `cli_gui_parity.rs:32` (`WR-03`): compare `graph-coverage.v1.json` `source.git_sha` against `HEAD` and report stale snapshots.
  - `CommandCatalogForm.tsx:288` (`WR-04`): guard `stdin_secret` execution profile.
  - `gui_cli_claims.rs` (`IN-01`): hoisted 5 regexes to `std::sync::LazyLock<Regex>`.

## Verification Outputs (ALL PASSED)

- **`contracts/cli/ml-cli-surface.v1.json` (`populi` + `mesh`):** `cargo run --broker-run-timeout 900 -p vox-ml-cli --features mens-base,gpu,oratio,populi -- export-surface --out contracts/cli/ml-cli-surface.v1.json` exited `0` (`mesh`, `mesh id`, `mesh join`, `mesh verify-live`, `populi` confirmed present).
- **Strict GUI Claims Gate:** `cargo run --broker-run-timeout 900 -p vox-cli -- ci gui-cli-claims` exited `0` — **`gui-cli-claims: OK (0 findings)`**.
- **`vox-cli` unit tests:** `cargo test --broker-run-timeout 900 -p vox-cli --lib -- approvals tasks docs_cli_claims gui_cli_claims` → **`20 passed; 0 failed` (`0.35s`)** (including `real_tree` and `real_tree_reader_facing_clean`); earlier full `v12.5` slice passed **`186/186`**.
- **`vox-cli-research` unit tests:** **`203/203` passed**.
- **`vox-gui` check:** Copied existing release sidecars (`target/release/vox` [Dec 24], `target/release/vox-ml-cli` [Dec 25]) to triple-suffixed paths and ran `VOX_GUI_SKIP_SIDECAR_AUTOBUILD=1 cargo check --broker-run-timeout 900 -p vox-gui` → exited **`0` (`53.19s`)**.
- **TypeScript (`tsc --noEmit`):** `pnpm --dir crates/vox-gui/ui typecheck` → exited **`0` (0 errors)**.
- **Vitest:** `englishVocabulary.test.ts` + `Sidebar.test.tsx` + `OratioStudioView.test.tsx` → **`3/3` files, `47/47` tests passed**; `CommandCatalogForm.test.tsx` → **`6/6` passed**; Phases `709–710` slice → **`20/20` files, `211/211` passed**.
- **Playwright E2E:** `/opt/homebrew/bin/timeout 300s pnpm --dir crates/vox-gui/ui exec playwright test e2e/cli-gui-parity.spec.ts --project=chromium` → **`5 passed (10.9s)`**.

## Remaining Note
- Copied release sidecars in `target/release/{vox,vox-ml-cli}-aarch64-apple-darwin` are from the Dec 24 / Dec 25 release builds already on disk (rebuild fresh sidecars on release packaging).
- `crates/vox-gui/ui/e2e/coderabbit.spec.ts` (`IN-02` in `711-REVIEW.md`) is a stale spec for the retired `coderabbit` surface, left untouched to avoid unrequested deletions.
