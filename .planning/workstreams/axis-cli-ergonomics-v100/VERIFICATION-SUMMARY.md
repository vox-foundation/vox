# Verification Summary: Milestone v10.0 (`axis-cli-ergonomics-v100`)

## Quantitative CLI vs GUI Findings
- **Workspace Commits:** `7,260` (`git rev-list --count HEAD`)
- **CLI Crates (`vox-cli*`, `vox-ml-cli`):** `1,330` commits, `152,581` Rust LoC (`vox-cli/src/commands` `25,936` + `lib.rs` `937` + `command_catalog.rs` `1,286` + subcrates `62,043` + `vox-ml-cli/src/commands` `64,602`), `1,058` operations across `83` top-level `cliGroup`s
- **GUI Crate (`crates/vox-gui`):** `939` commits, `157,846` LoC (`25,936` Rust IPC/TLS exposing `313` commands; `131,910` TS/TSX UI)
- **Coverage Split (`contracts/reports/gui-surface-coverage.v1.json`):** `1,285` indexed capabilities (`213` Dedicated, `359` Generic Form, `341` CLI-Only, `372` MCP-Only/Orphan; `61/83` `cliGroup`s had `viewKey: null`, plus `170+` 4x `ars`/`ext`/`gamify`/`ludus` alias duplicates)

## Automated Verification Runs (Final State)
- `vox-doc-pipeline --lint-only --paths architecture/axis-cli-ergonomics-and-surface-consolidation-research-2026.md`: **Exit 0** (no hard errors)
- **Vitest Phase 596 (`task-448`):** `13` test files passed, `120` tests passed, `0` failed
- **Vitest Phase 597 (`task-711`):** `15` test files passed, `134` tests passed, `0` failed (`themeContract`, `index.css`, `navigation`, `englishVocabulary`, `zeroEmojiAndDingbat`, `noRawNativeControlsGuard`, `surfaceRegistryEscape`, `surfaceHonesty.guard`, `BreadcrumbBar`, `Sidebar`, `Sidebar.landmarks`, `Catalog`, `ExplorerView`, `ExplorerTree`, `RepositoryView`, `HarnessHealthView`)
- **Playwright Critical CV Flywheel `CV_STAGE=after` Pass 2 (`task-716`, `v101-ui-review-materiality`):** `1` suite passed (`12/12` dual-theme captures, `2.0m`, `0` target defects)
- **Vitest Phase 598 (`task-1099` + `task-1111`):** `24` test files passed, `250` tests passed, `0` failed; **Post-Polish (`task-1212`):** `7` test files passed, `62` tests passed, `0` failed
- **Playwright All-Domain `v102` CV Flywheel `CV_STAGE=after` Pass 2 (`task-1277`, `v102-all-domain-ui-review`):** `1` suite passed (`16/16` captures across all `5` architectural domains, `47.9s`, `vlmOverallScore >= 0.9424`, `0` jargon leaks, `0` hard edges, `0` sky-blue clashes, `0` missing backdrops, `0` axe serious/critical)

## Phase 597 Critical Audit Telemetry (`v101` `before-report.json` -> Pass 2 `after-report.json`)

| Surface & Theme | VLM Score (`Before -> After`) | `ff` (`<=2`) | `fs` (`<=5`) | Hard `<5px` | Sky-Blue Clash | Missing BG | Clipped | Terminal Well |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `catalog-arcane` | `0.9348 -> 0.9733` | `2 -> 2` | `6 -> 5` | `3 -> 0` | `0 -> 0` | `0 -> 0` | `0 -> 0` | `false -> true` |
| `catalog-void` | `0.8552 -> 0.9677` | `3 -> 2` | `6 -> 5` | `3 -> 0` | `1 -> 0` | `1 -> 0` | `0 -> 0` | `false -> true` |
| `explorer-arcane` | `0.9490 -> 0.9757` | `2 -> 2` | `4 -> 4` | `18 -> 0` | `0 -> 0` | `0 -> 0` | `0 -> 0` | `false -> false` |
| `explorer-void` | `0.8996 -> 0.9685` | `2 -> 2` | `4 -> 4` | `18 -> 0` | `0 -> 0` | `1 -> 0` | `0 -> 0` | `false -> false` |
| `harness-health-arcane` | `0.9299 -> 0.9779` | `2 -> 2` | `4 -> 4` | `6 -> 0` | `0 -> 0` | `0 -> 0` | `0 -> 0` | `false -> true` |
| `harness-health-void` | `0.8420 -> 0.9600` | `3 -> 2` | `4 -> 4` | `6 -> 0` | `1 -> 0` | `1 -> 0` | `0 -> 0` | `false -> true` |
| `repository-arcane` | `0.9301 -> 0.9768` | `2 -> 2` | `5 -> 5` | `7 -> 0` | `0 -> 0` | `0 -> 0` | `0 -> 0` | `false -> true` |
| `repository-void` | `0.8439 -> 0.9640` | `3 -> 2` | `5 -> 5` | `9 -> 0` | `1 -> 0` | `1 -> 0` | `0 -> 0` | `false -> true` |
| `skills-arcane` | `0.9689 -> 0.9729` | `2 -> 2` | `4 -> 4` | `1 -> 0` | `0 -> 0` | `0 -> 0` | `0 -> 0` | `false -> false` |
| `skills-void` | `0.8825 -> 0.9648` | `2 -> 2` | `4 -> 4` | `1 -> 0` | `2 -> 0` | `1 -> 0` | `0 -> 0` | `false -> false` |
| `dashboard-arcane` *(control)* | `0.9181 -> 0.9209` | `2 -> 2` | `6 -> 6` | `9 -> 8` | `0 -> 0` | `0 -> 0` | `3 -> 3` | `false -> false` |
| `dashboard-void` *(control)* | `0.8398 -> 0.9149` | `1 -> 1` | `6 -> 6` | `9 -> 8` | `2 -> 0` | `1 -> 0` | `3 -> 3` | `false -> false` |

## Before vs After Telemetry (`before-report.json` -> `after-report.json`)

| Surface & Theme | VLM Score (Before -> After) | `visualAfterScore` | Clipped Interactive | Small Font (`<10.5px`) | Digital Color Leaks | Axe Serious/Critical |
| --- | --- | --- | --- | --- | --- | --- |
| `catalog-arcane` | `0.9710 -> 0.9717` | `0.9137` | `0 -> 0` | `0 -> 0` | `0 -> 0` | `0` |
| `catalog-void` | `0.9238 -> 0.9622` | `0.9161` | `0 -> 0` | `0 -> 0` | `3 -> 0` | `0` |
| `explorer-arcane` | `0.9740 -> 0.9741` | `0.9152` | `0 -> 0` | `54 -> 0` | `0 -> 0` | `0` |
| `explorer-void` | `0.9650 -> 0.9648` | `0.9212` | `0 -> 0` | `54 -> 0` | `0 -> 0` | `0` |
| `harness-health-arcane` | `0.9729 -> 0.9749` | `0.9139` | `0 -> 0` | `15 -> 0` | `0 -> 0` | `0` |
| `harness-health-void` | `0.8894 -> 0.9571` | `0.9169` | `0 -> 0` | `7 -> 0` | `13 -> 0` | `0` |
| `repository-arcane` | `0.9751 -> 0.9751` | `0.9154` | `0 -> 0` | `8 -> 0` | `0 -> 0` | `0` |
| `repository-void` | `0.9625 -> 0.9590` | `0.9166` | `0 -> 0` | `6 -> 0` | `0 -> 0` | `0` |
| `skills-arcane` | `0.9716 -> 0.9714` | `0.9132` | `0 -> 0` | `1 -> 0` | `0 -> 0` | `0` |
| `skills-void` | `0.9605 -> 0.9597` | `0.9143` | `0 -> 0` | `1 -> 0` | `0 -> 0` | `0` |
| `dashboard-arcane` *(control)* | `0.9494 -> 0.9492` | `0.9120` | `3 -> 3` | `24 -> 24` | `0 -> 0` | `0` |
| `dashboard-void` *(control)* | `0.9449 -> 0.9449` | `0.9210` | `3 -> 3` | `24 -> 24` | `1 -> 1` | `0` |

## Phase 598 All-Domain Audit Telemetry (`v102-all-domain-ui-review`, Pass 2)

| Capture Key | Domain | VLM Score (`Before -> Pass 2`) | `visualAfterScore` | Jargon Leaks | Hard `<5px` | Sky-Blue Clash | Backdrop | Frieze |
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
