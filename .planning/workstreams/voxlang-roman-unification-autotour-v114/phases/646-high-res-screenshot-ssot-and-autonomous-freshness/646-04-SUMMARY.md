---
phase: 646-high-res-screenshot-ssot-and-autonomous-freshness
plan: 04
subsystem: docs-screenshots
tags: [screenshots, gui-tour-parity, coverage, playwright, manifest]
requires: [646-03]
provides:
  - "`surface coverage` violation in check_consumers: every SURFACE_REGISTRY viewKey must be the `view` of a shot"
  - "genericSurface(page, view) choreography for `default`-state shots without a bespoke entry; `command-palette` bespoke entry"
  - "manifest shots[] now covers all 33 registry views (38 shots total); 20 new hd/*-light-1280.webp"
affects: [646-05, 646-06, 646-07]
key-files:
  modified:
    - crates/vox-cli-ci/src/screenshot_consumers.rs
    - crates/vox-gui/ui/e2e/review/frontpage-tour-capture.spec.ts
    - docs-astro/src/data/tour-manifest.v1.json
  created:
    - "docs/src/assets/axis/hd/{dashboard,tasks,sub-agents,flow,mesh,runs,needs-you,approvals,policies,mercatus,console,catalog,skills,repository,browser,coderabbit,populi,oratio,explorer,command-palette}-light-1280.webp"
decisions:
  - "sidebar-wide dropped: the wide sidebar is the app default, so the capture matched `dashboard` except for the live/offline status chip. 646-05 points the `_sidebar-wide` README row at `dashboard`."
  - "Coverage check lives in screenshot_consumers::check_consumers (per plan) and reads keys through registry_view_keys; gui_tour_parity.rs needed no change (its seeded fixture already covers every stub view, hero uses `harness`)."
metrics:
  duration: "about 45 min wall, 25 of it waiting on the shared cargo build broker"
  completed: 2026-12-18
status: complete
actuals:
  tokens: 22000
  tasks: 2
  commits: 3
plan_head_before: 60d031b122c119956b052bda8d213300a551ef1a
plan_head_after: 04439721c9a95efa7b9a68a6705487ac78929ed9
---

# Phase 646 Plan 04: All 33 surfaces covered, coverage gate Summary

Every registered Axis view now has a manifest shot, a missing one fails `vox ci gui-tour-parity --check` with `surface coverage: registered view ... has no shot`, and the 20 new captures are real 2880x1800 masters encoded to 1280 WebP.

## Commits

- fefeae382 feat(646): fail the gate when a registered surface has no shot (Task 1: gate check, genericSurface, `command-palette` entry, manifest shots)
- c66bdb254 fix(646): drop the sidebar-wide shot, settle generic surfaces (spec only)
- 04439721c docs(646): capture every remaining Axis surface at true 2x (Task 2: 20 binaries + manifest, no code)

## The 21 ids

19 generic (`state: default`, id = view): dashboard, tasks, sub-agents, flow, mesh, runs, needs-you, approvals, policies, mercatus, console, catalog, skills, repository, browser, coderabbit, populi, oratio, explorer. Chrome: `command-palette` (view dashboard, state `palette-open`, bespoke: `ControlOrMeta+K`, wait for the "Command palette" dialog; `resetBetweenShots` presses Escape to close it). `sidebar-wide` was declared, captured, compared and dropped (see below). So 20 shots shipped, all `themes: [light]`, `outputs: [1280]`, no `readme_mirror_themes` (646-05 adds that).

No generic shot needed a bespoke entry. Each loads under `main[data-view]`, waits for no `[data-slot=skeleton]`, no bare "Loading" text, plus a 700 ms settle (added after the first run).

## Capture wall time

Playwright, 21 ids in one run: 2.4 min. Encode, restamp: about 20 s. Single-id recapture (`flow`): 15 s. Done through the spec and encoder directly (the same two steps `refresh-axis-tour.vox --only` runs), not through `vox run`, because the `vox` binary was still queued in the shared build broker; tokens:build and gui-vuv-sync were not re-run (idempotent syncs, no source change).

## Verification evidence

- `cargo nextest run -p vox-cli-ci screenshot_consumers gui_tour_parity`: 32 run, 32 passed (3 new: uncovered view names the view, fully covered manifest has no coverage violation, adding the shot clears it).
- Mutation proof: replacing the coverage condition with `if false && ...` made exactly `registered_view_with_no_shot_is_a_surface_coverage_violation` fail (1 of 13 in the filter); restored, `git diff` shows only my 68 added lines, 32/32 green again.
- Spec: `playwright test e2e/review/frontpage-tour-capture.spec.ts --project=chromium --list` shows the one capture test (spec loads, every shot has a choreography or is `default`). Strict tsc reports only the pre-existing missing-node-types errors and one pre-existing `surfaceId` error; none in the new lines.
- Gate: after rebuilding `vox`, `--write-fingerprint` then `--check`: `gui-tour-parity --check OK` (run with `VOX_SKIP_FRESHNESS_CHECK=1` because HEAD moves past the built commit by non-gate commits).
- Plan's width check (scratch script, `node -e` is blocked here): 20 files are exactly 1280 wide, and all 20 masters are 2880x1800. Output: `20 new shots at 1280 ok (masters 2880x1800)`.
- Visual check: I opened all 21 captures. All show mock data (agents "Federated KB + VUV v2 verification", mock approval `vox_run_shell`, mock branch `feat/roman-scriptorium`, `acme/payments-service` conflict); no real accounts, no error banners, no spinners, no seeded junk. Empty states (repositories 0, coderabbit no plan yet, oratio no utterances) are the mock's real state.

## Deviations from Plan

1. **[Scope] sidebar-wide dropped** (plan Task 2 step 3 allows it). Not byte-equal (the status chip read LIVE in one frame and OFFLINE in the other), but visually the same view, so I judged it a duplicate and removed the shot, its choreography and files.
2. **[Rule 1] Capture settle added**: `genericSurface` waits 700 ms after the skeleton check, to rule out timing as the cause of the `flow` overlap below. It did not change the overlap.
3. **[Env] gui_tour_parity.rs untouched**: the plan expected a fixture edit; the seeded registry stub already lists only covered views.
4. STATE.md, ROADMAP.md, REQUIREMENTS.md not updated (no gsd tooling in this worktree shell, as in 646-01..03). SHOT-03 is met by this plan.

## Known issues (not fixed, outside this plan)

- **`flow` view layout defect in the GUI**: with the mock's 9 workers, the "Perfetto W3C traceparent causal swimlanes" rows overlap each other and the Shared sequence board behind them (rows 1-2 stack over a second panel, "POST @STEER" shows through). Reproduced with and without a 700 ms settle, so it is the app layout, not timing. The shot is committed as the app really looks; a layout fix in `Concilium` followed by `--only flow` would refresh it.
- **LIVE/OFFLINE status chip** in the bottom bar differs between shots (mock connection toggles); cosmetic, same in older shots.
- `mesh` and `populi` render the same nodes grid body under different chrome (breadcrumb and tab strip); both kept since each is its own registry view.

## Known Stubs

None.

## Threat Flags

None. T-646-18: coverage check mutation-proved and reads the registry via the one tested `registry_view_keys` parser. T-646-19: captures ran under `addRichMockInitScript` mock IPC and every file was opened and checked (see visual check).

## Needs a human

Nothing blocks. Optional: whether to fix the `flow` swimlane overlap (see Known issues) before 646-05 puts this shot in the README; nothing was pushed.

## Self-Check: PASSED

Commits fefeae382, c66bdb254, 04439721c exist on `docs/646-screenshot-ssot-plans`; `git rev-list --count 60d031b12..HEAD` was 3 before this SUMMARY and matches `commits: 3`. All 20 `*-light-1280.webp` files exist; `sidebar-wide` is absent from manifest, spec and disk; `gui-tour-parity --check` OK.
