---
title: Vox Axis UI overhaul — Antigravity neon parallel DAG
description: Collision-free wave schedule with owned_files partitions and task packets for neon workers, ending in the before/after CV flywheel.
category: plan
topic: gui
domain: vox-axis
authorship: llm
authorship_model: claude-opus-5-5
---

# Antigravity `neon` parallel DAG

<!-- kb:summary -->
This is the schedule Antigravity `neon` runs for the Vox Axis UI overhaul. Wave −1 freezes a before-baseline
of every surface with the merged CV flywheel. Wave 0 lands the shared tokens, primitives and lints in sequence.
Wave 0.5 produces the critiqued artwork. Waves 1 to 3 refactor the screens in parallel by domain, and no two
workers in a wave own the same file. Shared barrel or registry changes go through `wave-sync-requests.json`.
The final wave reruns the flywheel in `after` mode against the frozen baseline and publishes before/after
contact sheets for every surface.
<!-- /kb:summary -->

All paths below are relative to `crates/vox-gui/ui/` unless absolute. The spec is in `01-` and `02-`.

## Shared rules for every worker
- Every worker reads `.agents/rules/00-core.md` and `.agents/rules/vox-axis-roman-antislop.md`.
- **Write only inside `owned_files`.** Need a change outside it? Append
  `{worker, file, change, reason}` to `artifacts/axis-overhaul/wave-sync-requests.json` and keep going.
  The wave integrator applies the queue between waves.
- **Verify, scoped:** `pnpm --dir crates/vox-gui/ui typecheck`, then
  `pnpm --dir crates/vox-gui/ui exec vitest related <owned files> --run`, then `pnpm lint`.
  Never a full suite.
- End the task with an after-capture of the screens you own (workflow 03). Paste the report-row JSON.

## Wave −1 — baseline freeze (1 worker, sequential, no source edits)
- **Workflow:** `03-vox-harsh-combined-critic.md` in `--mode before`.
- **owned_files:** `artifacts/axis-overhaul/before-<date>/**`, `e2e/review/axis-overhaul-flywheel.spec.ts` (new).
- **Done when:** the report JSON has one row per surface (38) × states × widths × themes, a fixture sha256 is recorded, and the PNGs are not committed.

## Wave 0 — foundation (1 worker, sequential; workflow 00)
| Step | owned_files |
|---|---|
| 0.1 tokens | `tokens/*.json`, `src/styles/tokens.ts` |
| 0.2 primitives | `src/components/ui/{RomanSurfaceFrame,MarbleColumnPilaster,NodeArchHeader,CapabilityCluster,RoleGuardedControl,VisualWorkflowStepper,InlineConceptCoach}.tsx`, `ui/RomanTooltip.tsx`, `ui/EmptyState.tsx`, `ui/DataTable.tsx`, `ui/index.ts` barrel |
| 0.3 lints | `scripts/lint/*.ts`, `package.json` scripts, `contracts/gui/antislop-baseline.v1.json` (repo root) |
| 0.4 critic port | `.claude/agents/axis-critic-*.md` (7 lenses ported from vox.education), `e2e/review/critic-plants/**` (~40 planted defects), `scripts/critic/{findings,score,sheet}.ts` |
| 0.5 shell fixes | `src/components/layout/{Sidebar,BreadcrumbBar,BottomStatusBarRoutingPopover}.tsx`, `src/hooks/useBackendStatus.tsx`, `src/components/surfaces/CommandCardsView.tsx` |
| 0.6 dead-surface check | `surfaces/{Concilium,Matrix,DocReader}/**`: delete if they are not mounted |

**Gate:** the critic reaches ≥ 90% recall on 2 runs, all lints are green against the baseline, and the emoji count is 0.

## Wave 0.5 — art flywheel (3 asset-disjoint workers, parallel; workflow 01)
| Worker | owned_files (`public/assets/romanesque/`) |
|---|---|
| art-1 columns | `v105-column-*`, `v105-pilaster-*` |
| art-2 arches/keystone | `v105-arch-*`, `v105-keystone-*` |
| art-3 icons + schematics | `v105-icon-*`, `v105-schematic-*` |

The integrator then regenerates the `RomanArtKey` union in `src/components/ui/romanArt.ts`.

## Waves 1–3 — screens (parallel by domain; workflow 02)
Each domain worker owns `src/components/surfaces/<Folder>/**` for its screens, plus the listed extras.
Folders are disjoint, so there are no collisions.

| Wave | Worker | Screens (folders) | Extra owned |
|---|---|---|---|
| 1 | w1-portal | Dashboard, Onboarding | `components/dashboard/**` |
| 1 | w1-chat | Chat, Loquela | — |
| 1 | w1-ops-a | Tasks, Runs, NeedsYou, Approvals | — |
| 1 | w1-precision | Console, Browser, Repository | — |
| 2 | w2-ops-b | Flow, Mesh, SubAgents, Gsd, Policies | — |
| 2 | w2-knowledge | Research, Scientia, Publications | — |
| 2 | w2-knowledge-b | Discovery, Memory, VoxGraph, CodeRabbit | — |
| 2 | w2-models | Models (incl. MensTrainingView), Populi, Oratio, Mercatus | — |
| 3 | w3-gamify | Gamify | `components/gamify/**` (LudusSandbox, urbs/*) |
| 3 | w3-tooling | Catalog, SkillsPlugins, HarnessHealth, Explorer | — |
| 3 | w3-settings | Settings | modals listed under D6 that have no owning screen: `components/layout/{ConfirmRunDialog,RunOutputDialog,ExplainDrawer,ShortcutSheet,Omnibar,OmnibarRunbookSheet,DocViewerDrawer}.tsx` |

Wave 1 runs first because it proves the primitives on the highest-traffic screens. Any primitive defect found
there is fixed by the integrator before Wave 2 starts.

## Wave Final — global flywheel (1 worker; workflow 03 `--mode after`)
- Cross-screen navigation pass covering sidebar labels, breadcrumb and Omnibar consistency.
- `after` capture against `before-<date>`, then contact sheets, then the summary table in `artifacts/axis-overhaul/REPORT.md`.
- Refresh `docs/src/assets/axis/hd/*` via `VOX_TOUR_DSF=2`. Then refresh `~/dev/voxlang.org/docs-astro/public/assets/axis/*`, which is a separate repo and gets a separate PR.
- **Gate:** every surface has composite ≥ 85 and above its baseline, 0 open majors, 0 DOM defects, and 0 lint baseline entries.

## Task packet template (paste one per worker into neon)
```
ROLE: neon worker <id>, wave <n>
READ: .agents/rules/00-core.md, .agents/rules/vox-axis-roman-antislop.md,
      docs/plans/vox-axis-ui-overhaul/01-*.md §3 rows for: <screens>
WORKFLOW: .agents/workflows/02-vox-screen-overhaul.md
OWNED_FILES: <globs from table>
OUT-OF-SCOPE CHANGES: append to artifacts/axis-overhaul/wave-sync-requests.json, never edit
DONE = per screen: §4 checklist ticked + after-capture row JSON pasted + scoped typecheck/vitest/lint output pasted
STOP: any path in 01 §3 not found -> "DRIVE: STOPPED <reason>"
```
