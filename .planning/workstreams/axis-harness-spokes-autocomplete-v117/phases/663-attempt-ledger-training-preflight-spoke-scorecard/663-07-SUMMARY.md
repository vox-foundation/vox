---
phase: 663-attempt-ledger-training-preflight-spoke-scorecard
plan: 07
subsystem: axis-ui
tags: [cell-scorecard, mens-training-view, gate-badge, playwright, mutation-proof]
status: complete
requires:
  - phase: 663-06
    provides: "mens_cell_scorecard Tauri command and the CellScorecard JSON shape"
provides:
  - "CellScorecard.tsx: parseCellScorecard (IPC boundary validator) and the CellScorecard component"
  - "Training view cell grid is the backend scorecard; invented ladder data and fabricated writes deleted"
  - "mens_cell_scorecard mock default (15 not_trained rows) and a nine-state Playwright stepper"
affects: [663-08]
actuals:
  tokens: 21000
  tasks: 3
  commits: 3
plan_head_before: d8881af543b6f966bd405b46d91ed2c68fbb0a25
plan_head_after: 62e4289b58113626a3fa0758b9258c0f5f60527e
key-files:
  created:
    - crates/vox-gui/ui/src/components/surfaces/Models/CellScorecard.tsx
    - crates/vox-gui/ui/src/components/surfaces/Models/CellScorecard.test.tsx
    - crates/vox-gui/ui/e2e/mens-cell-scorecard.spec.ts
  modified:
    - crates/vox-gui/ui/src/components/surfaces/Models/MensTrainingView.tsx
    - crates/vox-gui/ui/src/components/surfaces/Models/MensTrainingView.test.tsx
    - crates/vox-gui/ui/e2e/lib/tauriMock.ts
key-decisions:
  - "The scorecard component never derives a verdict from counts; an unrecognised verdict or an unreadable gate flag becomes unknown"
  - "An active-spoke select replaces the matrix as the way to pick the spoke, because the matrix header was the only general spoke picker"
requirements-completed: [LEDG-06]
---

# Phase 663 Plan 07: Axis cell scorecard Summary

The Training view's spoke x size grid is now `mens_cell_scorecard`, validated at the IPC boundary and rendered as text (`not trained`, `Gate: pass`, `Gate: FAIL`, n/cap counts, logged-not-counted, EXHAUSTED, ENDED, diagnosis); the seeded ladder, the cell-state type and glyph, the matrix and all five fabricated state writes are gone.

## Commits

| Hash | Message |
|---|---|
| `2c564389b` | feat(663-07): CellScorecard renders the backend spoke x size grid in the Training view |
| `cafa7b218` | feat(663-07): remove the invented ladder matrix and the fabricated cell-state writes |
| `62e4289b5` | test(663-07): mock default and Playwright stepper for the cell scorecard |

## What was built

- Task 1 (tracer): `CellScorecard.tsx` (261 lines). `parseCellScorecard` checks `schema`, `spokes`, `sizes`, every row field by field; any structural fault returns `'malformed'`. A row with an unrecognised verdict becomes `unknown` with reason `unrecognised verdict`; a malformed gate flag becomes `unknown` too. Non-pass gate states render through `GateBadge` (fed `{ gate_flag }`; an unknown row with no flag gets a synthesised unknown flag carrying the reason); `Gate: pass` is the only pass text and only for a `passed` verdict. Load states: `Loading scorecard…`, `role="alert"` `Scorecard unavailable: <reason>` with no table, `Refresh` button, `reloadToken` prop. Tracer gate: the vitest files and typecheck were re-run end to end after the commit (36 passed) before expanding.
- Task 2: `MensTrainingView.tsx` 2851 -> 2524 lines. Deleted: `INITIAL_LADDER` cell maps (the constant is now `INITIAL_RUNGS`, rung metadata only: size, name, sha, version badge, sync badge and label, floor GB), `CellStateKind`, the `cells` fields (rung type and the backend DTO), `MatrixCellGlyph`, `matrixFilter`, `filteredLadderRows`, the Segment filter and its import, the matrix table and its missing-cell render fallback, and the five `setLadderRows` writes. The scorecard sits where the matrix was and takes `reloadToken={scorecardReload}`, a counter bumped after update-master, train-cell, eval-gate and rollback dispatches resolve.
- Task 3: `mens_cell_scorecard` mock case (15 rows, all `not_trained`, counted 0, cap 3) and `e2e/mens-cell-scorecard.spec.ts` with nine states.

## Tests

| Command | Result |
|---|---|
| `vitest run CellScorecard.test.tsx MensTrainingView.test.tsx GateBadge.test.tsx` | 3 files, 38 passed (CellScorecard 12, MensTrainingView 12 of which 2 are new, GateBadge 14 unchanged) |
| `pnpm typecheck` | clean (after each task) |
| `playwright test e2e/mens-cell-scorecard.spec.ts e2e/mens-gate-badge.spec.ts --project=chromium` | 16 passed (9 new + 7 existing gate badge) |
| `cargo nextest run -p vox-gui mens_cell_scorecard` | 4 run, 4 passed (backend half unchanged) |

Red step (Task 1): with `CellScorecard.tsx` moved aside, `vitest run CellScorecard.test.tsx` failed to import the component ("Test Files 1 failed, no tests"); the file was restored and all 12 passed. The 12 named tests: `accepts_the_backend_shape_and_rejects_everything_else`, `downgrades_an_unrecognised_verdict_to_unknown`, `a_not_trained_cell_says_not_trained_and_nothing_else`, `a_passed_cell_shows_gate_pass_and_counts`, `logged_runs_are_shown_as_not_counted`, `exhausted_and_ended_markers_use_the_payload_cap`, `diagnosis_is_shown_with_cause_fields_and_summary_title`, `failed_inconclusive_stale_and_unknown_use_the_gate_badge`, `a_row_with_a_malformed_gate_flag_is_unknown_never_a_pass`, `cells_are_addressable_and_the_grid_is_a_labelled_table`, `failures_show_unavailable_and_no_table`, `shows_loading_then_reloads_on_refresh_and_token_change`.

## Mutation proofs

Marker `MUTATION-MARKER` on the mutated line, presence check of the original text before editing, original copied aside and restored with a byte-for-byte compare, marker count 1 during and 0 after.

| # | Mutation (in `CellScorecard.tsx`) | Failing test |
|---|---|---|
| 1 | unrecognised verdict passed through (`v = verdict as Verdict`) instead of `unknown` | `downgrades_an_unrecognised_verdict_to_unknown` |
| 2 | `not_trained` cell renders `Gate: pass` | `a_not_trained_cell_says_not_trained_and_nothing_else` and `a_row_with_a_malformed_gate_flag_is_unknown_never_a_pass` |

Verdicts are only mapped to display (`row.verdict ===` appears only in `Cell` rendering), never produced from counts.

## Acceptance greps

- `INITIAL_LADDER`, `CellStateKind`, `MatrixCellGlyph`, `Oracle Gate Verified`, `NEW SPOKE`, and the strings `TRAINED + GATED` / `AFK IN PROGRESS` / `QUEUED IN AFK`: no match in `crates/vox-gui/ui/src` or `e2e` (the negative test in `MensTrainingView.test.tsx` builds those strings from parts so the greps stay clean).
- `setLadderRows` remaining sites: the declaration (L697) and the `mens_ladder_status` metadata merge (sha, floor, sync; L843). `cells` has no match in `MensTrainingView.tsx`.
- Handler toasts now (none claims a result): update-master "Master download dispatched / Requested the repo master snapshot for Qwen3-X; ladder status shows the result once it is read"; train "Dispatched cell training ..." (unchanged text, no result claimed); eval "Dispatched cell gate evaluation ... / The scorecard shows the verdict once a gate receipt exists"; rollback "Dispatched rollback download from master <sha> / Requested the pinned master snapshot ..."; add-custom-spoke "Custom Spoke registered ... added to the spoke list".
- Screenshots: nine `mens-cell-scorecard-<state>.png` exist under `crates/vox-gui/ui/review-bundle/latest/`, git-ignored (`git status --porcelain` on `review-bundle` lists nothing; `check-ignore` confirms the rule).

Screenshot review (1440x900): `not-trained` shows the labelled `Spoke × size scorecard` table with 3 spoke columns by 5 size rows, every cell `not trained` in muted text, Refresh at top right, and the Inspector panel intact beside it; no overlap or clipping. `failed` shows harness 27B as a red-outlined `Gate: FAIL` badge, `1/3`, and `diagnosis: hyperparameters (steps, lora_alpha, seq_len)`; the harness column widens to fit and the other cells stay `not trained`; legible, no clipping.

## Deviations from Plan

**1. [Rule 3 - blocking, UX] Active-spoke select added.** The matrix header was the only general way to pick the active spoke (the rung is still cycled by the hub control, spoke presets still set it). Deleting it would have left the Inspector's Train Cell / Eval Gate / Rollback actions stuck on one spoke, so a small `<select data-testid="mens-active-spoke-select">` plus the rung and sha line stands where the matrix was. It lists the Studio's own spokes (`vox_lang`, ...), which differ from the scorecard's three gated spokes (`harness`, `rust`, `vox-lang`); see follow-ups.

**2. [Rule 1 - fabricated claim] update-master and rollback also wrote `syncBadge: 'synced'` into the rung rows.** Those writes were part of the deleted `setLadderRows` calls (they claimed a sync result for every rung or the selected rung after only a download dispatch). They were removed with the cell writes; the badge now changes only through the `mens_ladder_status` merge.

**3. [Note] Plan said "five" `setLadderRows` writes; there were exactly five and all five were removed** (my first scripted removal asserted four by mistake, nothing was written; corrected and rerun).

**4. [Note] Tracer placement.** Task 1 mounted the scorecard above the old matrix; Task 2 moved it to the matrix position under the spoke select, as planned.

**5. [Note] The `invokeCmd('mens_cell_scorecard')` call is made with no second argument**, so the vitest assertion is `toHaveBeenCalledWith('mens_cell_scorecard')`.

## Follow-ups and owner notes

- `crates/vox-gui/README.md` has no entry about the Training matrix or ladder (only unrelated "matrix" mentions), so it needed no edit.
- `../vox-axis` assets: the Training screen catalog screenshot and the Training animated `.webp` tour show the removed matrix and must be re-captured (`assets/screens/*.png`, `assets/tours/*.webp`) per the multi-repo rule; not done here.
- Studio spokes (`INITIAL_SPOKES`: `vox_lang`, `rust_workspace`, ...) and legacy rung sizes (0.6B..32B) do not match the scorecard's three `eval_gate` spokes and five frozen sizes. The active-spoke select and the Inspector still use the legacy lists; unifying them is a separate change.
- Backend: the legacy `cells` derivation in `mens_ladder_status` (`read_ladder_status`) is now unused by the UI and can be removed with its TypeScript mock `cells: {}` entries.
- The AFK-series handler's toast ("Queued 4 missing/stale jobs ...") still states an unverified count; it is outside the five handlers and unchanged.
- `scorecardReload` bumps right after a dispatch resolves; `eval-gate` is fire-and-forget, so the receipt may land later and the operator uses `Refresh`.

## Known Stubs

None. No new network, auth or file-access surface; no package or lockfile change.

## Self-Check: PASSED

Created files exist (`CellScorecard.tsx`, `CellScorecard.test.tsx`, `mens-cell-scorecard.spec.ts`); commits `2c564389b`, `cafa7b218`, `62e4289b5` are ancestors of HEAD; no `MUTATION-MARKER` left; nothing under `review-bundle`, `mens/data` or `.vox/worktree-setup.marker` staged.
