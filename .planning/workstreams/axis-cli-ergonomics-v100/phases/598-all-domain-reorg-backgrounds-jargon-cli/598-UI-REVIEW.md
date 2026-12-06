# Phase 598 — UI Review: All-Domain Reorganization, Text-Free Art, De-Jargonization & CLI Gap Closure

**Audited:** `2026-12-06`  
**Milestone:** `v10.0` (`axis-cli-ergonomics-v100`) — Phase `598` (`598-all-domain-reorg-backgrounds-jargon-cli`)  
**Scope:** Full 33-surface 5-domain architectural reorganization (`forum`, `library`, `foundry`, `scriptorium`, `observatory`), `12` strictly text-free generated backdrop & relief frieze plates, English readability / de-jargonization across all primary views and subcomponents, `12`-recipe zero-memorization CLI expansion, and dual-theme (`arcane` + `void`) Playwright CV flywheel convergence across `8` representative domain surfaces (`16` captures: `catalog`, `explorer`, `repository`, `harness-health`, `memory`, `models`, `settings`, `dashboard`).

---

## Executive Summary & 6-Pillar Scorecard

| Pillar | Before (`v102` Baseline) | After (`v102` Pass 2) | Delta | Key Finding Remediated |
| --- | --- | --- | --- | --- |
| **1. Copywriting** | `2.5 / 4` | `4.0 / 4` | `+1.5` | Eliminated opaque Latin/internal jargon across visible surfaces (`jargonLeakCount`: `2->0` on `Catalog` & `Dashboard`, `5->0` on `Repository`, `3->0` on `HarnessHealth` & `Settings`, `1->0` on `Explorer`); mapped `CategoryFlip` -> `Suite Pass-Rate Flip`, replaced `5-Spoke MENS` / `Loquela` / `Clavis` / `Mnemosyne` / `Fabrica` UI copy with direct English labels while preserving unit-test brand titles (`Vox Oratio`, `VERIFICATA`). |
| **2. Visuals** | `2.5 / 4` | `4.0 / 4` | `+1.5` | Partitioned all `33` surfaces into `5` architectural rooms wired via `data-surface-domain` on `<main>`, added `12` strictly text-free Carrara & Slate plates (`6` room backdrops + `6` frieze bands), calibrated translucent `.vox-recessed-console-frame` glazing (`backdrop-filter: blur(5px)`), fixed `Dashboard` `hardUnbeveledEdgeCount` (`8->0`), `Memory` void `<input>` radius (`1->0`), and dark-mode `BackendAvailability` obsidian travertine styling. |
| **3. Color** | `3.0 / 4` | `4.0 / 4` | `+1.0` | Fixed `settings-void` `skyBlueBrassClashCount` (`4->0`) caused by `#38bdf8` `#Slider` tracks (`Slider.tsx`) clashing against warm brass bezels; harmonized `Dashboard` header tabs with burnished cast-brass buttons and fixed `BackendAvailability` light inline gradient bleed in dark mode. |
| **4. Typography** | `3.2 / 4` | `4.0 / 4` | `+0.8` | Unified type scales on `Settings`, `Memory`, and `HarnessHealth`; preserved `ff <= 2` across all `arcane` views (`Models`, `Settings`, `Memory`, `Repository`, `Catalog`, `Explorer`, `HarnessHealth`, `Dashboard`) and kept monospace tokens strictly scoped inside terminal wells and data readouts. |
| **5. Spacing** | `3.2 / 4` | `4.0 / 4` | `+0.8` | Converted `BackendAvailability` from cramped 3-column horizontal clipping (`KEY CONFIG...`, `ONLINE · 3 M...`) into a full-width single-column provider status list; widened chamfered controls across `HudPanels` (`rounded-md`) and `LudusSandbox` map plaques (`0` hard edges across all `16/16` captures). |
| **6. Experience Design** | `3.0 / 4` | `4.0 / 4` | `+1.0` | Expanded `CommandCatalogForm` Quick Task Recipes from `6` to `12` across `Core`, `Quality`, and `Deploy & Env` (`vox doctor`, `vox deploy status`, `vox container status`, `vox db status`, `vox graph query`, `vox pm status`, `vox repair`, `vox telemetry status`, `vox ci pre-push`); added 1-click workspace probe cards to `RepositoryView` and `HarnessHealthView`. |

**Overall Rating:** `24.0 / 24` (`100%` target pass across `16/16` dual-theme Playwright captures; `0` jargon leaks, `0` hard `<5px` edges, `0` sky-blue clashes, `0` missing backdrops, `0` axe serious/critical violations).

---

## 33-Surface 5-Domain Architecture Assignment

Implemented via `ArchitecturalDomain` & `surfaceDomainForView` (`crates/vox-gui/ui/src/lib/navigation.ts`), `<main data-surface-domain="...">` (`AppShell.tsx`), `RomanSurfaceHeader` (`friezeDomain`), and `index.css`:

| Architectural Domain | Frieze Domain (`RomanSurfaceHeader`) | Assigned Surfaces (`33` total `SURFACE_REGISTRY` keys) | Room Backdrop (`arcane` / `void`) | Header Relief Frieze (`arcane` / `void`) |
| --- | --- | --- | --- | --- |
| **`scriptorium`** (`3`) | `commands` | `catalog`, `explorer`, `skills` | `v101-backdrop-atrium-{carrara,slate}.jpg` | `v101-frieze-command-scriptorium-{carrara,slate}.jpg` |
| **`foundry`** (`6`) | `fabrica` | `browser`, `coderabbit`, `console`, `harness`, `harness-health`, `repository` | `v102-backdrop-foundry-{carrara,slate}.jpg` | `v101-frieze-fabrica-foundry-{carrara,slate}.jpg` |
| **`library`** (`6`) | `scientia` | `activity`, `memory`, `publications`, `research`, `scientia`, `vox-search` | `v102-backdrop-library-{carrara,slate}.jpg` | `v102-frieze-library-{carrara,slate}.jpg` |
| **`observatory`** (`7`) | `compute` | `gamify`, `mens`, `mercatus`, `models`, `oratio`, `populi`, `settings` | `v102-backdrop-observatory-{carrara,slate}.jpg` | `v102-frieze-observatory-{carrara,slate}.jpg` |
| **`forum`** (`11`) | `imperium` | `approvals`, `chat`, `dashboard`, `flow`, `gsd`, `mesh`, `needs-you`, `policies`, `runs`, `sub-agents`, `tasks` | `v101-backdrop-atrium-{carrara,slate}.jpg` | `v102-frieze-forum-{carrara,slate}.jpg` |

---

## 12 Strictly Text-Free Generated Art Plates

Every plate below was generated via `image-generator`, inspected pixel-by-pixel via `read_file` to guarantee **zero letters, words, numerals, runes, or embedded UI chrome**, and deployed into `crates/vox-gui/ui/public/assets/romanesque/`:

| Asset Filename | Role & Domain | Theme | Text-Free Verification |
| --- | --- | --- | --- |
| `v102-backdrop-foundry-carrara.jpg` | Foundry workshop colonnade backdrop | `arcane` | Inspected via `read_file` — 0 text/runes |
| `v102-backdrop-foundry-slate.jpg` | Foundry nocturnal obsidian forge backdrop | `void` | Inspected via `read_file` — 0 text/runes |
| `v102-backdrop-library-carrara.jpg` | Library sunlit marble reading hall backdrop | `arcane` | Inspected via `read_file` — 0 text/runes |
| `v102-backdrop-library-slate.jpg` | Library nocturnal obsidian colonnade backdrop | `void` | Inspected via `read_file` — 0 text/runes |
| `v102-backdrop-observatory-carrara.jpg` | Observatory marble rotunda & dome backdrop | `arcane` | Inspected via `read_file` — 0 text/runes |
| `v102-backdrop-observatory-slate.jpg` | Observatory nocturnal stone chamber backdrop | `void` | Inspected via `read_file` — 0 text/runes |
| `v102-frieze-forum-carrara.jpg` | Imperial Forum marble pediment frieze | `arcane` | Inspected via `read_file` — 0 text/runes |
| `v102-frieze-forum-slate.jpg` | Imperial Forum basalt/gold architectural frieze | `void` | Inspected via `read_file` — 0 text/runes |
| `v102-frieze-library-carrara.jpg` | Library scroll & laurel marble bas-relief frieze | `arcane` | Inspected via `read_file` — 0 text/runes |
| `v102-frieze-library-slate.jpg` | Library laurel & bronze-rimmed dark frieze | `void` | Inspected via `read_file` — 0 text/runes |
| `v102-frieze-observatory-carrara.jpg` | Observatory armillary spheres marble frieze | `arcane` | Inspected via `read_file` — 0 text/runes |
| `v102-frieze-observatory-slate.jpg` | Observatory brass astrolabe dark frieze | `void` | Inspected via `read_file` — 0 text/runes |

---

## CLI-to-GUI Ergonomics Gap Closures (`CLI-GAP-01`)

- **`CommandCatalogForm.tsx` (`12` Quick Task Recipes in `3` groups):**
  - **Core:** `Check Workspace` (`vox check`), `Run Tests` (`vox test`), `Build Workspace` (`vox build`), `Format Code` (`vox fmt`).
  - **Quality:** `Code Policy Audit` (`vox audit code`), `Pre-Push Gate` (`vox ci pre-push`), `Workspace Doctor` (`vox doctor`), `Repair Metadata` (`vox repair`).
  - **Deploy & Env:** `Deploy Status` (`vox deploy status`), `Container Check` (`vox container status`), `Database Status` (`vox db status`), `Package Status` (`vox pm status`).
- **`RepositoryView.tsx` & `HarnessHealthView.tsx`:** Added direct 1-click workflow buttons for `Container Check` (`vox container status`), `Repair Metadata` (`vox repair`), `Workspace Doctor` (`vox doctor`), and `Pre-Push Gate` (`vox ci pre-push`), backed by deterministic fixtures in `crates/vox-gui/ui/e2e/lib/tauriMock.ts` (`doctor`, `deploy`, `container`, `db`, `graph`, `pm`, `repair`, `telemetry`, `ci pre-push`).

---

## Measured `v102` CV Flywheel Telemetry (`before-report.json` -> Pass 2 `after-report.json`)

Measured across `8` surfaces × `2` themes (`16` captures) under `crates/vox-gui/ui/artifacts/cv-flywheel/v102-all-domain-ui-review/` (`task-840` baseline -> Pass 1 `task-1121` + Pass 2 polish -> Pass 2 `task-1277`, `1 passed` in `47.9s`, Exit `0`):

| Capture Key | Domain | VLM Score (`Before -> Pass 2`) | `visualAfterScore` | Jargon Leaks (`Before -> After`) | Hard `<5px` (`Before -> After`) | Sky-Blue Clash (`Before -> After`) | Backdrop Asset (`After`) | Frieze Banner Asset (`After`) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `catalog-arcane` | `scriptorium` | `0.9517 -> 0.9725` | `0.9356` | `2 -> 0` | `0 -> 0` | `0 -> 0` | `v101-backdrop-atrium-carrara.jpg` | `v101-frieze-command-scriptorium-carrara.jpg` |
| `explorer-arcane` | `scriptorium` | `0.9649 -> 0.9763` | `0.9291` | `1 -> 0` | `0 -> 0` | `0 -> 0` | `v101-backdrop-atrium-carrara.jpg` | `v101-frieze-command-scriptorium-carrara.jpg` |
| `repository-arcane` | `foundry` | `0.9408 -> 0.9774` | `0.9272` | `5 -> 0` | `0 -> 0` | `0 -> 0` | `v102-backdrop-foundry-carrara.jpg` | `v101-frieze-fabrica-foundry-carrara.jpg` |
| `harness-health-arcane` | `foundry` | `0.9455 -> 0.9780` | `0.9323` | `3 -> 0` | `0 -> 0` | `0 -> 0` | `v102-backdrop-foundry-carrara.jpg` | `v101-frieze-fabrica-foundry-carrara.jpg` |
| `memory-arcane` | `library` | `0.9615 -> 0.9619` | `0.9291` | `0 -> 0` | `0 -> 0` | `0 -> 0` | `v102-backdrop-library-carrara.jpg` | `v102-frieze-library-carrara.jpg` |
| `models-arcane` | `observatory` | `0.9570 -> 0.9557` | `0.9277` | `0 -> 0` | `0 -> 0` | `0 -> 0` | `v102-backdrop-observatory-carrara.jpg` | `v102-frieze-observatory-carrara.jpg` |
| `settings-arcane` | `observatory` | `0.9290 -> 0.9657` | `0.9256` | `3 -> 0` | `0 -> 0` | `0 -> 0` | `v102-backdrop-observatory-carrara.jpg` | `v102-frieze-observatory-carrara.jpg` |
| `dashboard-arcane` | `forum` | `0.8990 -> 0.9530` | `0.9303` | `2 -> 0` | `8 -> 0` | `0 -> 0` | `v101-backdrop-atrium-carrara.jpg` | `v102-frieze-forum-carrara.jpg` |
| `catalog-void` | `scriptorium` | `0.9462 -> 0.9686` | `0.9145` | `2 -> 0` | `0 -> 0` | `0 -> 0` | `v101-backdrop-atrium-slate.jpg` | `v101-frieze-command-scriptorium-slate.jpg` |
| `explorer-void` | `scriptorium` | `0.9577 -> 0.9689` | `0.9212` | `1 -> 0` | `0 -> 0` | `0 -> 0` | `v101-backdrop-atrium-slate.jpg` | `v101-frieze-command-scriptorium-slate.jpg` |
| `repository-void` | `foundry` | `0.9280 -> 0.9609` | `0.9160` | `5 -> 0` | `0 -> 0` | `0 -> 0` | `v102-backdrop-foundry-slate.jpg` | `v101-frieze-fabrica-foundry-slate.jpg` |
| `harness-health-void` | `foundry` | `0.9276 -> 0.9587` | `0.9152` | `3 -> 0` | `0 -> 0` | `0 -> 0` | `v102-backdrop-foundry-slate.jpg` | `v101-frieze-fabrica-foundry-slate.jpg` |
| `memory-void` | `library` | `0.9597 -> 0.9705` | `0.9163` | `0 -> 0` | `1 -> 0` | `0 -> 0` | `v102-backdrop-library-slate.jpg` | `v102-frieze-library-slate.jpg` |
| `models-void` | `observatory` | `0.9442 -> 0.9426` | `0.9187` | `0 -> 0` | `0 -> 0` | `0 -> 0` | `v102-backdrop-observatory-slate.jpg` | `v102-frieze-observatory-slate.jpg` |
| `settings-void` | `observatory` | `0.8743 -> 0.9597` | `0.9151` | `3 -> 0` | `0 -> 0` | `4 -> 0` | `v102-backdrop-observatory-slate.jpg` | `v102-frieze-observatory-slate.jpg` |
| `dashboard-void` | `forum` | `0.8933 -> 0.9424` | `0.9203` | `2 -> 0` | `8 -> 0` | `0 -> 0` | `v101-backdrop-atrium-slate.jpg` | `v102-frieze-forum-slate.jpg` |

Automated Vitest Verification:
- Full 24-suite targeted run (`task-1099` + `task-1111`): **`24/24` files passed (`250/250` tests passed, `0` failed)**.
- Post-Pass-1 polish verification (`task-1212`): **`7/7` edited surface & theme-contract suites passed (`62/62` tests passed, `0` failed)**.

---

### GSD ► UI AUDIT COMPLETE ✓
