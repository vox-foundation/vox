---
title: "CLI ↔ GUI Two-Way Parity, Execution Profile & Drift-Prevention SSOT (2026)"
description: "Architecture SSOT capturing the 5-pass CLI↔GUI parity audit, retired/broken surface ledger, reverse CLI closure, systemic drift root causes, and five permanent CI/doctor/agent prevention gates."
category: "Architecture SSOTs"
status: "current"
topic: "cli-surface"
domain: "platform"
authorship: "llm-generated"
authorship_model: "Gemini"
training_eligible: false
training_rationale: "Verified 5-pass architectural audit and drift-prevention specification for Vox milestone v12.5."
---

# CLI ↔ GUI Two-Way Parity, Execution Profile & Drift-Prevention SSOT (2026)

<!-- kb:summary -->
This architecture specification defines the single source of truth for two-way parity between `vox-cli` / `vox-ml-cli`, Vox Axis (`vox-gui`), and MCP/Tauri operator capabilities under milestone v12.5. It documents the verified five-pass audit of surfaces that should be retired or folded, runtime-broken `execute_command` call sites, hallucinated CLI strings embedded in GUI chrome, missing GUI capability panels, and missing reverse CLI twins for GUI/MCP workflows. It then establishes five permanent enforcement gates—`ml-cli-surface.v1.json`, `vox ci gui-cli-claims`, `execution_profile` validation, `two-way-parity-ratchet.v1.json`, and multi-channel agent/human warnings—so drift fails closed before merge.
<!-- /kb:summary -->

## Closed-Loop Two-Way Verification Architecture

```vox-diagram
graph {
    node Cli: "vox-cli CommandFactory"
    node MlCli: "vox-ml-cli (ml-cli-surface.v1.json)"
    node Surface: "Unified CliSurface + execution_profile"
    node Gui: "vox-gui (.tsx / .vox / surface-registry / command-backends)"
    node Mcp: "vox-orchestrator-mcp (catalog.v1.yaml)"
    node Claims: "vox ci gui-cli-claims & docs-cli-claims"
    node CapIdx: "capability-index & two-way-parity-ratchet.v1.json"
    node Warn: "Surfacing: vox doctor / pre-push / vox explain / ExplorerView"
    Cli -> Surface
    MlCli -> Surface
    Surface -> Claims
    Gui -> Claims
    Surface -> CapIdx
    Gui -> CapIdx
    Mcp -> CapIdx
    Claims -> Warn
    CapIdx -> Warn
}
```

## 1. Axis 1 — Surfaces in GUI That Shouldn't Be, Broken Calls & Hallucinated Claims

### 1.1 Retired, Misrepresented & Dead Surfaces

| Surface / Artifact | Location | Verified Defect | Disposition (Phase 707 / 709) |
|---|---|---|---|
| `coderabbit` | `CodeRabbitView.tsx`, `crates/vox-gui/src/commands/coderabbit.rs`, `surface-registry.v1.yaml:170` | Contradicts `coverage-exemptions.v1.yaml:36–43` (external review retired); shells out to `vox review coderabbit` built without `--features coderabbit`, failing on default builds. | Retire from primary nav (`coderabbit -> policies` alias), delete view + command module, update registry & floor ratchet. |
| `mercatus` | `Mercatus.tsx` (deleted), retired `mercatus.rs`, `crates/vox-gui/README.md:107` | Advertised as token/cost market; actually reads external `<os_config_dir>/storage-tier/price-watch/price-watch.config.json` (empty on fresh installs). | Fold into `ModelsView` (`mercatus -> models` alias) backed by real `vox model costs` / `vox model pricing`; delete `Mercatus.tsx` & `mercatus.rs`. |
| `surface-0` ghost row | `contracts/gui/surface-registry.v1.yaml:4–10` | Literal `view_key: null, cli_group: null, representation_tier: none` emitted into `SURFACE_REGISTRY[0]`. | Remove null row from YAML and regenerate registry. |
| `flow` duplicate | `AgentFlow.tsx` | Documented as Durable Workflows (`vox workflow`) in README, actually renders `<ConciliumView initialFocus="swimlanes" />` duplicating `Sub-Agents`. | Repurpose into real `vox workflow {ls, preview, signal, drain}` inspector with cross-link to `Sub-Agents`. |
| Dead `Matrix.tsx` & `Activity/` | `surfaces/Matrix/Matrix.tsx`, `surfaces/Activity/` | Aliased away in `navigation.ts` (`matrix -> chat`, `activity -> DiscoverySurface`); `Matrix.tsx:152` emits nonexistent "vox config routing". | Retained where live relative imports exist (`ChatSurface.tsx`, `DiscoverySurface.tsx`). |

### 1.2 Seven Runtime-Broken `execute_command` Call Sites

| Call Site | Invoked Path / Args | Why It Fails at Runtime | Remediation |
|---|---|---|---|
| `App.tsx:1722` (`/audit`) | `['check'], { __argv: [] }` | `vox check` requires `<FILE>`. | Call `['audit', 'core']` (or `['audit', 'code']`). |
| `RepositoryProbeGrid.tsx:65,76,100` | `['status']`, `['check', 'workspace']`, `['diff']` | Top-level status/diff were absent; `check workspace` treated `workspace` as a filename. | Call `['repo', 'status', '--json']`, `['audit', 'core']`, and `['vcs', 'status']` (plus add top-level `status`). |
| `ImperiumInspector.tsx:208,467` | `[subcmd, '-p', crateName]`, `['test', ...targets]` | `vox check` / `vox test` take a `.vox` `<FILE>`, not `-p <crate>`. | Route to brokered crate audit/test IPC or valid `vox` verbs. |
| `LudusSandbox.tsx:2317,2328` | `['check'], { crate }`, `['test'], { crate }` | Serializes `--crate <name>`, rejected by clap; swallowed by `.catch(() => {})`. | Replace with valid command or brokered crate IPC with honest error toast. |
| `MensTrainingView.tsx:1240` | `['mens', 'serve'], ['--port', '8089', '--model', ...]` | `execute_command` awaits `.output().await`, hanging forever on long-lived servers. | Invoke supervised `mens_serve_start` Tauri command. |
| `MensTrainingView.tsx:1704` | `['mens', 'corpus', 'generate'], ['--spoke', id]` | `CorpusAction::Generate` has no `--spoke` flag; swallowed silently while toasting success. | Call valid `mens corpus generate` flags (`--output`, `--dry-run`, `--force-regen`). |
| `CommandCatalogForm.tsx:79–80` + `Catalog` | `WORKFLOW_RECIPES` (`['test']`, `['build']`, `['fmt']`, `fallbackPath: ['check']`) & interactive/daemon verbs | Missing required `<FILE>` positionals; `interactive_tty` (`repl`, `term`) and `long_lived_daemon` (`serve`, `lsp`, `dev`, `share`) hang/fail under `execute_command`. | Enforce `execution_profile` gating and require positionals before enabling Run. |

### 1.3 Ten Hallucinated CLI Strings in GUI Chrome

| File & Line | Displayed / Hallucinated Command | Real Canonical Command |
|---|---|---|
| `ApprovalsView.tsx:349` | `$ vox approvals list --mode ...` | Added `approvals list` (Phase 708). |
| `ModelsView.tsx:159` | `$ vox models set <id>` | Added `model set <id>` / `model active` (Phase 708). |
| `PoliciesView.tsx:176` | `$ vox audit code --rule <id>` | `vox policy show <id>` / `vox policy status`. |
| `GsdStudioView.tsx:352` | `$ vox gsd status --milestone <id>` | `vox plan status [SESSION_ID] --json`. |
| `HarnessHealthView.tsx:627` | `$ vox harness eval --spoke <cat>` | `vox harness eval --live` / `--task <name>` (no `--spoke`). |
| `DocReaderPanels.tsx:253` | "vox kb verify" | `vox audit docs --check-drift` or `vox db verify`. |
| `Console/TerminalTab.tsx:379` | "vox status --json" | `vox repo status --json` (and add top-level status). |
| `ExplorerView.tsx:142,194,220,246,272` | "vox check run", "vox orchestrator route", "vox db query", "vox secrets resolve", "vox mesh dispatch" | Real canonical verbs (`vox check`, `vox db status`, secrets doctor, populi dispatch, etc.). |
| `SettingsView.tsx:267` | "vox populi join" | `vox mesh join <ticket>` (iroh peer pairing). |
| `PopuliPeerMasterPanel.tsx:73` | "vox populi join" | `vox mesh join <ticket>` (iroh peer pairing). |

## 2. Axis 2 — Two-Way Missing Capabilities

### 2.1 CLI → GUI Missing or Unlinked Surfaces (Phase 709)

- **Durable Workflows (`vox workflow {ls, preview, signal, drain}`):** Restored in `flow` view with cross-link to `Sub-Agents`.
- **Iroh QUIC Mesh Pairing (mesh `{id, join, list, untrust, rotate}`; `verify-live` is not merged yet):** Forward top-level mesh in `vox-cli` and expose ticket pairing + hardware residency probe in `Populi` / `Settings -> Mesh`.
- **Model Costs & Pricing (`vox model costs`, `vox model pricing`):** Integrated into `ModelsView` replacing `Mercatus`.
- **Localization (`vox l10n {status, sync --dry-run}`):** Register `l10n` in `domains.v1.yaml` / `command-registry.yaml` and add read-only coverage + delta preview in `Settings -> Appearance & Locale`.
- **VoxDiagram (`vox diagram {check, render, export, import}`):** Add live validator & SVG preview drawer in `Doc Dock`.
- **`surface-registry.v1.yaml` Linkage Repairs (18 rows):** Link `chat -> chat`, `console -> term`, `harness -> harness`, `policies -> policy`, `flow -> workflow`, `mesh -> mesh`, `vox-search -> graph` (was `db`), `approvals -> approvals` (was `secrets`), `tasks -> tasks`, etc.

### 2.2 GUI / MCP → CLI Reverse Parity Twins (Phase 708)

`397/433` MCP tools (`91.7%`) are currently MCP-only (`36/1,481` catalog rows paired). Phase 708 closes the five operator-critical gaps:
1. `vox approvals {list, show, approve, reject, allowlist}`
2. `vox tasks {list, submit, reprioritize, rename, cancel, done}` (alias `hopper`)
3. `vox model {active, set <model_id>}`
4. `vox chat {send, sessions, history, fork, rewind, posture}` (preserving bare `vox chat "<msg>"`)
5. Top-level mesh forwarding + ergonomic status summary command.

## 3. Axis 3 — Six Systemic Root Causes & Five Permanent Gates

### 3.1 Why Existing Systems Failed

1. **Blind `effective_tier` auto-pass (`gui_coverage_gate.rs:48–52`):** Any CLI group with `compiled > 0` verbs formerly promoted `None -> GenericForm` blindly, passing CI without verifying if `is_generic_form_safe` permits oneshot `execute_command` for that group.
2. **`docs_cli_claims` ignored GUI code (`docs_cli_claims.rs:341–426`):** Validated `.md`/`.mdc` docs only; `.ts`/`.tsx`/`.vox` GUI files were never scanned.
3. **Unvalidated `executeCommand` call sites:** Zero static checks verified leaf subcommands, flags, required positionals, or sidecar Cargo feature flags.
4. **Decoupled `cli_group: null` and mislinked rows in `surface-registry.v1.yaml`:** Hid dedicated surfaces from `capability-index` and `vox explain`.
5. **One-way governance (`capability_index/coverage.rs:21`):** Tauri `#[tauri::command]` endpoints cannot join `capability-index`; `397` MCP-only tools emit only a stdout warning on `--write`; `graph-coverage.v1.json` went stale (`2026-10-16`) without SHA freshness checks.
6. **Delegated `vox-ml-cli` split-brain (`docs_cli_claims.rs:225` `is_delegated`):** `mens`, `populi`, `oratio`, and `speech` skipped all subcommand/flag checks; `mesh` was not forwarded at all.

### 3.2 Five Permanent Prevention Gates & Multi-Channel Warnings

| Gate | Scope | Execution Profile / Enforcement |
|---|---|---|
| `contracts/cli/ml-cli-surface.v1.json` | Exported from `vox-ml-cli` clap `CommandFactory` | Closes `is_delegated` blind spot across `mens`, `populi`, `oratio`, `mesh`. A missing file fails the claims gates. The test `committed_ml_surface_is_current` fails when the file differs from clap: PRs check the default-feature `mens` commands, nightly checks every group. |
| gui-cli-claims CI check | Scans `crates/vox-gui/ui/src/**/*.{ts,tsx}` (non-test) & `vox_src/**/*.vox` | Validates displayed `$ vox ...` strings, `executeCommand` / `execute_command` calls, `run*(label, [path], [argv])` wrappers, and `path` / `fallbackPath` rows: subcommands, flags, missing positionals, and execution profile. Calls whose path or arguments are variables cannot be checked; they are listed in `contracts/gui/unchecked-command-calls-ratchet.v1.json`, which may only shrink. |
| `execution_profile` | `oneshot \| interactive_tty \| long_lived_daemon \| stdin_secret` | Blocks raw `execute_command` in `Catalog` and routes TTY/daemon verbs to `Scriptorium Console` or supervised panels. |
| `two-way-parity-ratchet.v1.json` | MCP tools without a CLI twin | Lists every unpaired tool by name; `vox ci capability-index` fails when a new one appears. Shrink it with `--tighten`; adding a name is a reviewed hand edit. Tauri commands are not covered: `command-backends.v1.yaml` records their backend class, not CLI parity. |
| Multi-channel surfacing | `vox doctor`, `vox ci pre-push`, `vox explain`, `vox features --json`, MCP, `ExplorerView`, `HarnessHealthView` | Reports exact drift, stale `graph-coverage.v1.json` SHAs, `execution_profile`, and canonical CLI/GUI twins to humans and agents. |
