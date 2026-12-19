---
phase: 646-high-res-screenshot-ssot-and-autonomous-freshness
plan: 03
subsystem: docs-screenshots
tags: [screenshots, gui-tour-parity, consumers, docs, hardening]
requires: [646-02]
provides:
  - crates/vox-cli-ci/src/screenshot_consumers.rs (scan_consumers, check_consumers, SCREENSHOT_DIRS, parse_non_shots)
  - tour-manifest.v1.json `non_shots[]` (authored) and `assets{}.consumers` (generated)
  - six docs pages on /assets/axis/hd/ captures with alt text rewritten from the captures
affects: [646-04, 646-05, 646-06, 646-07]
tech-stack:
  added: []
  patterns: [consumer scan over real image syntax, mirror families, computed-not-authored consumers]
key-files:
  created:
    - crates/vox-cli-ci/src/screenshot_consumers.rs
  modified:
    - crates/vox-cli-ci/src/gui_tour_parity.rs
    - crates/vox-cli-ci/src/lib.rs
    - crates/vox-cli/src/commands/ci/pre_push.rs
    - docs-astro/scripts/encode-axis-tour.mjs
    - docs-astro/tests/unit/encode-axis-tour.test.mjs
    - docs-astro/src/data/tour-manifest.v1.json
    - docs/src/how-to/how-to-axis-workbench.md
    - docs/src/tutorials/tut-getting-started.md
    - docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx
    - docs/src/tutorials/tut-deep-research-and-scientia.mdx
    - docs/src/how-to/how-to-scientia-publication.md
    - docs/src/reference/gui-navigation.md
decisions:
  - "The docs copy of axis_hero_tour.webp is KEPT (plan Task 3 said delete): the folded-in hardening rule requires every animated tour to list a docs/src/assets/axis/ entry as the manifest-verified anchor. Orphan-entry is therefore evaluated per tour (any path consumed), and the README copy is the consumer."
  - "how-to hero is the chat-multidock still at 2560, not urbs-civilization: the page's first VRBS ROMA card already uses urbs-civilization, and chat-multidock shows chat, city and harness together."
  - "Consumers are counted per file path; carousels.ts expands each image.base to its four hd files; cv-before-after.v1.json counts as consumer of its URLs."
metrics:
  duration: "about 3 h wall, mostly cargo build broker queues"
  completed: 2026-12-18
status: complete
actuals:
  tokens: 52000
  tasks: 3
  commits: 4
plan_head_before: 5607f4b544c816d766d7609fb8fc6afeb8cf3825
plan_head_after: 8539784d6b811905cbc93c3324258192e7585f47
---

# Phase 646 Plan 03: Consumer-scan gate, SSOT-repointed docs, duplicates deleted Summary

`vox ci gui-tour-parity --check` now fails on any unlisted, orphaned, duplicated, alt-less or relative-path screenshot, records every asset's consumers in the manifest, and the six Axis pages show only live 2x `hd/` captures; 25 duplicate/synthetic/orphan files are gone.

## Commits

- f65875a46 feat(646): gate screenshot consumers, not just the files (Task 1)
- acfe17ef9 fix(646): confine tour output paths and anchor mirrors to the docs entry (hardening, own commit)
- f719f001a docs(646): show tutorials and how-tos from the hd/ SSOT captures (Task 2)
- 8539784d6 docs(646): declare non-shots, delete duplicate and orphan screenshots (Task 3, deletions + manifest, no code)

## Task 1: consumer gate

`screenshot_consumers.rs` scans docs/src (archive skipped), `README.md`, `crates/vox-gui/README.md`, `docs-astro/README.md`, docs-astro components (`.astro`), `carousels.ts` and `cv-before-after.v1.json`. Fenced code, inline code, HTML comments and CSS `url()` are ignored (only `<img src/srcset>`, `<source srcset>` and `![]()` count). Violations: `unlisted screenshot`, `orphan file`, `orphan entry`, `duplicate screenshots`, `mirror drift`, `missing mirror`, `missing alt text`, `must be an absolute /assets/... path`, `escapes the repository root`, `consumer drift`. `--write-fingerprint` writes sorted `consumers` per asset and gives every tour path and non-shot an `assets{}` record; key confinement widened from `docs/src/assets/axis/` to `SCREENSHOT_DIRS` (Normal-components-only and canonicalize guards kept). `gui_tour_relevant` is now the tested `gui_tour_relevant_path` and also fires on docs `*.md(x)`, `README.md`, `docs-astro/README.md`, docs-astro components and `docs-astro/assets/tours/`. Non-test code in the new file is 480 non-blank lines (under the 500 cap; the test module follows it).

Gate worklist on the real repo (run after the Task 2 repoint, before the manifest edit; saved at `/private/tmp/claude-501/s/740569608775/scratchpad/p646/worklist-1.txt`): 4 unlisted (`axis_dual_mode_architecture`, `federated-kb-openwiki-arch`, `scientia-research-arxiv-flywheel`, `voxlang_site_tour`), 29 orphan files (the 4 above plus 19 legacy copies, `non-modal-doc-studio-formats`, docs `axis_five_lanes_diagram`, four Nov-10 tours), 77 consumer-drift lines (cleared by the first stamp), 1 missing `assets` record (README tour copy). 0 duplicates reported because the legacy copies are unlisted, so they show as orphans, as intended. This matches 646-RESEARCH Inventories A and C and found nothing unexpected.

## Task 2: pages (SHOT-04)

All six pages reference only `/assets/axis/hd/` captures plus the declared diagrams. The grep guard from the plan returns 0 on every page. Full-width images (`doc-reader-light-2560`, how-to hero `chat-multidock-light-2560`) are at least 2x at about 796 CSS px; grid cards use `-1280` (about 3.3x). I opened each referenced capture and rewrote alt text from what is visible. One real defect found: the old Scientia alt described a "clickable candidate / quick manuscript pill" dashboard, but `scientia-light` is the Findings dashboard (counters, candidate queue, archive deposit status, quarterly cost); the alt now says that. The Publications alt no longer claims "dual-approval status" (not on screen). The tutorials' relative `../assets/axis/doc-reader-arcane.webp` is now absolute `/assets/axis/hd/doc-reader-light-2560.webp`. The other Vox Axis tutorial (`tut-ui-integration.md`) has no images. Doc lint: `vox-doc-pipeline --lint-only` on the six pages: "no hard errors".

## Task 3: deletions and manifest

`non_shots[]` declares `axis_dual_mode_architecture` (mirror `crates/vox-gui/assets/diagrams/axis_dual_mode_architecture.webp`, byte-identical), `federated-kb-openwiki-arch`, `scientia-research-arxiv-flywheel` (both with a "no generator, 1.76x" reason) and `docs-astro/assets/tours/voxlang_site_tour.webp` (`site-tour`). Deleted (25): the 19 legacy copies, `non-modal-doc-studio-formats`, docs `axis_five_lanes_diagram`, and `crates/vox-gui/assets/tours/axis_{compute_system,develop_lane,knowledge_hitl,operate_lane}_tour.webp`.

Zero-reference proof (`git grep -l -F <basename>` over tracked files excluding `.planning/` and `docs/src/archive/`; full output in `/private/tmp/claude-501/s/740569608775/scratchpad/p646/zeroref.txt`): 21 of 25 returned no hit. The other hits, handled explicitly:
- `urbs-civilization.webp`, `vox-search-arcane.webp`, `discovery-arcane.webp`, `scientia-arcane.webp`: only in two history paragraphs of `docs/src/architecture/voxlang-frontpage-perf-and-gui-tour-cv-ssot-2026.md` (lines 79 and 90), as inline-code names in a perf changelog, not links or embeds. Deleted anyway; the prose describes a past event.
- `axis_five_lanes_diagram.webp`: hit is `crates/vox-gui/README.md`, which embeds `assets/diagrams/axis_five_lanes_diagram.webp` (a different file); the deleted docs copy had no consumer.

After `--write-fingerprint`: `vox ci gui-tour-parity --check` OK (with and without `VOX_SKIP_FRESHNESS_CHECK`), `vox ci readme-assets: ok`.

## Hardening (own commit acfe17ef9)

1. `encodeAnimatedTour` rejects, before encoding or writing anything, any `tour.paths` entry that is absolute, contains `..`, does not end in `.webp`, or whose `resolve(outRoot, rel)` is not under `outRoot/docs/src/assets/axis/` or `outRoot/crates/vox-gui/assets/tours/` (trailing separator compare, so `axis-evil/` fails). Test `encodeAnimatedTour rejects unsafe tour paths before writing anything`: red before (`Missing expected rejection`), green after. Mutations: dropping the trailing `sep` and removing the guard call each fail exactly that test.
2. `check_animated_tours`: every tour must list a `docs/src/assets/axis/` entry (else `lists no ... entry`), that entry is verified against the manifest BLAKE3, and every other path is compared to it with `blake3_hex` (vox-crypto) regardless of order. Tests `animated_tour_must_list_a_docs_entry_as_its_verified_anchor` and `non_docs_mirror_is_compared_to_the_docs_entry_whatever_the_path_order`: both red before, green after. Mutations (1 failing test each, or 2 for the hash compare): disabling the no-docs-entry violation, replacing the docs anchor with `read.first()`, and disabling the hash comparison.

## Verification evidence

- `cargo nextest run -p vox-cli-ci gui_tour_parity screenshot_consumers image_dims`: 34 run, 34 passed (final state).
- Task 1 mutation proofs (each exactly 1 of 10 `screenshot_consumers` tests failed, restored byte-identical): disabling the duplicate check fails `identical_listed_files_that_are_not_mirrors_...`, the unlisted check fails `unlisted_screenshot_ref_fails`, the alt check fails `empty_or_missing_alt_on_a_screenshot_fails`.
- `cargo nextest run -p vox-cli gui_tour_parity_fires_on_screenshot_consumers`: 1 passed. `cargo build -p vox-cli` finished (one pre-existing warning).
- `node --test docs-astro/tests/unit/encode-axis-tour.test.mjs docs-astro/tests/unit/readme-hero.test.mjs`: 8 pass, 0 fail.
- `vox ci gui-tour-parity --check` OK, `vox ci readme-assets: ok`.

## Deviations from Plan

1. **[Folded-in hardening vs Task 3] Docs copy of `axis_hero_tour.webp` kept**, not deleted. The requested rule "every `animated_tours[].paths` list must contain a docs entry" contradicts Task 3's "remove the docs path from `animated_tours[0].paths`". I followed the later, explicit instruction. Cost: one 361 KB file with no page consumer, kept byte-identical to the README tour and checked by hash. To reverse: delete it, remove it from `paths`, and relax the anchor rule to "a manifest-verified entry" (the BLAKE3 in `assets{}` already covers the README copy).
2. **[Rule 1] Orphan-entry for tours is per tour, not per path** (any consumed path satisfies it) so the retained docs anchor does not fail the gate.
3. **[Scope] `gui_tour_relevant` extracted into a tested function** (`gui_tour_relevant_path`) instead of widening the closure; behaviour is the plan's.
4. **[Rule 3] `fmt-fix` hook reformatted `screenshot_consumers.rs` at commit** (553 to 762 lines including tests); the non-test part stays at 480 non-blank lines.
5. Hero choice differs from the plan's default (see decisions). `how-to-axis-workbench.md` caption was rewritten because it described the five tour stops.
6. Per-task commit branch is `docs/646-screenshot-ssot-plans` (as in 646-01/02), not an `agent-*` branch. STATE.md, ROADMAP.md and REQUIREMENTS.md were not updated (no gsd tooling in this worktree shell); the orchestrator should mark SHOT-03 and SHOT-04 met.

## Known Stubs

None.

## Threat Flags

None new. T-646-07 (path resolution): relative refs are normalised and anything escaping the repo root is a violation; manifest `non_shots` paths and mirrors must be plain relative paths and `non_shots` paths must sit inside a screenshot dir; tour output paths are now confined in the encoder. T-646-08: deletions only after the zero-hit search recorded above.

## Needs a human

Nothing blocks. Two optional calls: (a) keep or drop the retained docs copy of `axis_hero_tour.webp` (deviation 1); (b) the hero image on `how-to-axis-workbench.md` is the chat + city + harness view, which you can swap for `urbs-civilization-light-2560` if you prefer the city. The public `vox-foundation/vox-axis` repo was not touched and nothing was pushed.

## Self-Check: PASSED

Commits f65875a46, acfe17ef9, f719f001a, 8539784d6 exist on `docs/646-screenshot-ssot-plans`; `git rev-list --count 5607f4b54..HEAD` was 4 before this SUMMARY and matches `commits: 4`. `screenshot_consumers.rs` exists; the 25 deleted files are absent; `gui-tour-parity --check` and `readme-assets` pass.
