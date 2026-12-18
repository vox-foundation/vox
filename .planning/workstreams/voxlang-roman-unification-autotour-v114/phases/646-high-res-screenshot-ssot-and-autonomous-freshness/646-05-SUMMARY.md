---
phase: 646-high-res-screenshot-ssot-and-autonomous-freshness
plan: 05
subsystem: docs-screenshots
tags: [screenshots, gui-tour-parity, readme, mirrors, orphan-rule]
requires: [646-04]
provides:
  - "`readme_mirror_themes` shot field: byte copies of hd/{id}-{theme}-1280.webp in crates/vox-gui/assets/screens/ ({id}.webp light, {id}-{theme}.webp otherwise)"
  - "gate violations: missing mirror, mirror drift, unused mirror, orphan shot theme; screens dir scanned (orphan file)"
  - "`pending_consumer` shot field: stated reason waives the orphan rule for a registered surface whose capture is not shown yet"
affects: [646-06, 646-07]
key-files:
  modified:
    - crates/vox-cli-ci/src/screenshot_consumers.rs
    - crates/vox-cli-ci/src/gui_tour_parity.rs
    - docs-astro/scripts/encode-axis-tour.mjs
    - docs-astro/tests/unit/encode-axis-tour.test.mjs
    - docs-astro/src/data/tour-manifest.v1.json
    - crates/vox-gui/README.md
  created:
    - "crates/vox-gui/assets/screens/*.webp (37 files)"
  deleted:
    - "crates/vox-gui/assets/screens/*.png (62 files, 46,018,265 B)"
    - "docs/src/assets/axis/hd/{hero,models,vox-search,discovery,scientia}-dark-*.webp (10 files, 952,804 B)"
decisions:
  - "Task 1 decided by the owner (646-DECISIONS.md): webp-mirrors."
  - "flow stays out of the README (GUI layout bug) and carries a pending_consumer reason instead of a consumer; needed because 646-04's coverage rule requires a shot per registered view while this plan's orphan rule requires every captured theme to be shown."
  - "Mirror and orphan rules need no second name list: the mirror name is derived from the shot id and theme."
metrics:
  duration: "about 1 h 15 min wall"
  completed: 2026-12-18
status: complete
actuals:
  tokens: 17500
  tasks: 3
  commits: 4
plan_head_before: 6a572f7f81609d4266fe98c5a4d0401bc64e2cf4
plan_head_after: 249904e1c0d607dad7c61c6bddde3a83083243f7
---

# Phase 646 Plan 05: README screens from the SSOT, stale PNGs gone Summary

The vox-gui README now shows 37 WebP files that are byte copies of the site's 1280 captures, hash-locked by `vox ci gui-tour-parity`; the 62 stale 1x PNGs (46.0 MB) are deleted, and the gate fails on any captured (shot, theme) that nothing shows.

## Commits

- f9d16ff99 feat(646): mirror README screens from hd/ and gate every shot theme (Task 2: gate, encoder, tests)
- 42bad6aa9 feat(646): let a shot keep an unshown capture with a stated reason (`pending_consumer`, see deviations)
- a417917d5 docs(646): replace 44 MB of 1x README PNGs with 37 SSOT WebP mirrors (Task 3 binaries only)
- 249904e1c docs(646): point the vox-gui README at SSOT mirrors, declare them (Task 3 README and manifest)

## Bytes

Removed 46,018,265 B (62 PNGs) plus 952,804 B (10 unused dark `hd/` files); added 2,584,196 B (37 WebP mirrors). Net about 44.4 MB smaller (the plan's "44 MB" was the on-disk figure).

## Mapping used (the published path contract)

README path -> shot: `{id}.webp` is the light capture of shot `{id}`.
- Same-name rows (24 views plus `urbs-civilization`, `urbs-imperium-inspector`, `chat-multidock`, `harness`, `command-palette`): `X.png` -> `X.webp`.
- Renamed: `chat.png` -> `chat-multidock.webp`, `gamify.png` -> `urbs-civilization.webp`, `settings.png` -> `theme.webp`, `activity.png` -> `discovery.webp`, `_command-palette.png` -> `command-palette.webp`, `_sidebar-wide.png` -> `dashboard.webp` (646-04 dropped `sidebar-wide`), `theme-arcane` -> `theme.webp`, `theme-slate` -> `theme-dark.webp`, `theme-glacier` -> `theme-travertine.webp`, `theme-high-contrast` -> `theme-high-contrast.webp`.
- `flow`: no image; the row cell reads "screenshot pending a GUI layout fix".
- The theme row now shows all four themes as images (the old text links to glacier and high-contrast were not image syntax, so the gate would have called those mirrors unused).
- Alt text rewritten after opening the captures: the settings, theme, chat, sidebar and activity rows describe what the new capture shows.

## Task 2: gate

`check_consumers` now takes the per-(shot, theme) rows instead of a flat output set. New violations: `missing mirror`, `mirror drift` (one shared loop with the non-shot mirrors, BLAKE3 via vox-crypto), `unused mirror` (declared, no README image shows it), `orphan shot theme` (no consumer on any output or mirror), and `orphan file` for anything in `crates/vox-gui/assets/screens` that is not a declared mirror. `readme_mirror_themes` entries must name a captured theme and the shot needs a 1280 output (parse error otherwise). `--write-fingerprint` records mirrors in `assets{}`; the check verifies each mirror against its recorded hash and header size. In `gui_tour_parity.rs` only the seeded fixture changed (a fixture page that shows the hero and CV frames) so the seeded workspace stays green.

Encoder: `encodeShot` byte-copies the declared mirrors (exported, so unit-tested); the `gsd.png` 1440x900 refresh step is gone.

## Verification evidence

- `cargo nextest run -p vox-cli-ci screenshot_consumers gui_tour_parity`: 38 run, 38 passed (6 new: orphan-until-mirrored, missing/drifted mirror, unused mirror, screens-dir orphan file, mirror of an uncaptured theme, pending_consumer waiver and blank-reason rejection).
- Mutation proofs (each restored byte-identical afterwards): `if false && !...any(...)` on the orphan rule failed exactly `shot_theme_with_no_consumer_is_an_orphan_until_a_readme_mirror_shows_it`; `if false && a != b` on the mirror compare failed `readme_mirror_missing_or_with_different_bytes_fails` and the older `mirror_whose_bytes_differ_from_its_source_fails`; replacing the waiver condition with `if true` failed exactly `pending_consumer_reason_waives_the_orphan_rule_but_a_blank_one_does_not`.
- `node --test docs-astro/tests/unit/encode-axis-tour.test.mjs`: 8 pass, 0 fail (new: mirror bytes identical to the 1280 output, light unsuffixed, unknown theme refused).
- Real repo (binary rebuilt at HEAD with `cargo build -p vox-cli`, `VOX_SKIP_FRESHNESS_CHECK=1` because later doc commits move HEAD): `vox ci gui-tour-parity --write-fingerprint` then `--check`: OK, no `missing mirror` / `mirror drift` / `orphan file` / `orphan shot theme` lines. `vox ci readme-assets`: ok. `vox ci evidence-asset-ban`: ok (18,599 paths).
- The first real-repo run (before pruning) reported exactly 10 violations: 5 orphan dark themes plus `flow`, 2 orphan `theme` themes and 2 unused mirrors (the text-link case above); each was resolved as described, nothing else.
- Encoder is deterministic: `--only` for the 34 mirrored shots re-encoded every `hd/` file and `git status` showed zero changes to them (masters under `crates/vox-gui/ui/tour-captures/` were present, so no new capture was needed).

## Zero-reference proof for the deleted files

Search: `git grep -l -F <basename>` over tracked files excluding `.planning/`, `docs/src/archive/` and the screens dir itself, for all 62 PNG basenames (script `/private/tmp/claude-501/s/740569608775/scratchpad/zeroref5.sh`, output `/private/tmp/claude-501/s/740569608775/scratchpad/p646/zeroref5.txt`, run after the README repoint). 38 returned no hit. The other 24 hit only files that name a different path, checked line by line (`hits5.sh`):
- `contracts/eval/gui-visual-review/cases.v1.json` (activity, approvals, catalog, chat, console, coverage, dashboard, explorer): substrings of `fixtures/defect-*.png` and `fixtures/clean-*.png`, a separate fixtures dir. Its `_comment` still says the clean fixtures are "committed GUI screenshots (crates/vox-gui/assets/screens)"; that sentence is stale (the files it loads are under `fixtures/`), left alone as out of scope.
- `crates/vox-gui/ui/e2e/axis-brand.spec.ts`, `screenshots.spec.ts`, `review/cv-flywheel.spec.ts` (`_axis-brand-*`, `_command-palette`, `mens`): they write or read `e2e/screens/` (`SCREENS_DIR = join(__dirname, '..', 'screens')`), a different directory.
- `cv-flywheel.spec.ts` (`notifications-open`, `urbs-after-click-tier-l3`, `urbs-on-click-orchestrator`): substrings of `v66-p385-*.png` in `SURFACES_OUT_DIR`.
- `crates/vox-cli-ci/src/evidence_asset_ban.rs` (chat): `review-bundle/latest/chat.png`; `apps/build-tools/render-durable-animation/render.js` (flow): `node_workflow.png`; `axis-developer-dogfood.spec.ts` (harness): `01-vox-self-dogfood-chat-harness.png`.
- `docs/superpowers/plans/*.md` (console, tasks, settings, stage-1..5): historical plans naming `e2e/screens/` paths or other artifacts.
Also: `.voxignore` lists the whole `crates/vox-gui/assets/screens/` dir (generated ignore files), unaffected. The 10 pruned dark `hd/` files were checked the same way (plus the carousel bases: none of hero, models, vox-search, discovery, scientia is a `carousels.ts` base) and have no reference outside the manifest.

## Deviations from Plan

1. **[Rule 1/3] `pending_consumer` added (not in the plan).** The orchestrator ruled `flow` must not be shown in the README, but 646-04's coverage rule demands a shot for every registered view and this plan's orphan rule demands a consumer for every captured theme: no legal state. A shot-level authored `pending_consumer` reason (blank is rejected, mutation-proved) waives the orphan rule; `flow` carries the reason. When the layout bug is fixed, re-capture `flow`, add `"readme_mirror_themes": ["light"]`, restore the README image and delete the reason.
2. **[Plan step 5] Five dark themes removed**: `hero`, `models`, `vox-search`, `discovery`, `scientia` (`dark`), with their 10 `hd/` files, because nothing shows them. Future captures for those shots shoot light only.
3. **[Scope] Manifest authoring (`readme_mirror_themes`) landed in the Task 3 commit, not Task 2**, because declaring mirrors before the files exist fails the gate; the code commit stays green on its own.
4. **[Process] My first waiver commit accidentally swallowed the 62 staged PNG deletions; I undid it with `git reset --soft HEAD~1` on the unpushed local commit, unstaged the deletions and recommitted, so the four commits above are clean.** No push was ever made.
5. Encode used `--only` with the manifest ids as the plan says; `vox run scripts/docs/refresh-axis-tour.vox` was not needed (masters were present). `vox windows append` is not a `vox` subcommand here, so the README stub was not logged in `.planning/WINDOWS.md`.
6. STATE.md, ROADMAP.md and REQUIREMENTS.md were not updated (no gsd tooling in this worktree shell, as in 646-01..04). SHOT-03 and SHOT-04 are met by this plan; the orchestrator should mark them.

## Known Stubs

- `crates/vox-gui/README.md` row 5 (`flow`): "screenshot pending a GUI layout fix" instead of an image (deliberate, see deviation 1).

## Follow-up bug for the owner

The GUI `flow` view (`Concilium`) has a real layout defect: with 9 mock workers the "Perfetto W3C traceparent causal swimlanes" rows overlap each other and the Shared sequence board (found in 646-04, reproduced with a 700 ms settle, so it is not timing). Fix the layout in the GUI, run `node docs-astro/scripts/encode-axis-tour.mjs --only flow` after a capture, then undo deviation 1.

## Threat Flags

None new. T-646-10: path change gated by the owner decision (`webp-mirrors`); nothing was pushed or synced. T-646-11: mirror bytes must equal the source (`mirror drift`, mutation-proved) and match the recorded `assets{}` hash and header size.

## Needs a human: vox-axis sync (nothing was pushed)

The public `vox-foundation/vox-axis` repo still has the old `assets/screens/*.png` and a README that links them; old deep links to those PNGs stop resolving once you sync. Run when you are ready (assumes a local vox-axis checkout at `~/dev/vox-axis` with `README.md` and `assets/screens/` at its root, and this branch checked out in `~/dev/vox-wt-646`; adjust if the layout differs):

```bash
SRC=~/dev/vox-wt-646/crates/vox-gui
git -C ~/dev/vox-axis switch -c docs/readme-ssot-screens
git -C ~/dev/vox-axis rm -q 'assets/screens/*.png'
mkdir -p ~/dev/vox-axis/assets/screens
cp "$SRC"/assets/screens/*.webp ~/dev/vox-axis/assets/screens/
cp "$SRC"/README.md ~/dev/vox-axis/README.md
git -C ~/dev/vox-axis add README.md assets/screens
git -C ~/dev/vox-axis commit -m "docs: show README screens from the Vox SSOT captures (WebP)"
git -C ~/dev/vox-axis push -u origin docs/readme-ssot-screens
gh pr create --repo vox-foundation/vox-axis --head docs/readme-ssot-screens --title "README screens from the SSOT captures" --body "WebP byte copies of the site's 1280 captures replace 62 stale 1x PNGs (46 MB -> 2.6 MB). Paths changed: see crates/vox-gui/README.md in vox-foundation/vox."
```
Success: the PR diff shows 62 PNG deletions, 37 WebP additions and a README change, and every image in the PR preview of the README renders.

## Self-Check: PASSED

Commits f9d16ff99, 42bad6aa9, a417917d5, 249904e1c exist on `docs/646-screenshot-ssot-plans` (`git rev-list --count 6a572f7f8..HEAD` was 4 before this SUMMARY, matching `commits: 4`). 37 `*.webp` files exist in `crates/vox-gui/assets/screens/`, no `*.png` is tracked there, and `vox ci gui-tour-parity --check` is OK.
