---
phase: 750
status: passed
verified: 2026-12-30
requirements: [OBS-01, OBS-02, OBS-03, OBS-04, OBS-05, SEC-DDD-03]
---

# Phase 750 Verification (`OBS-01..05` + `SEC-DDD-03`)

**Overall Status:** `passed` (pre-existing unowned sibling drift items documented honestly below)

## Raw Post-Stage-4 Verification Evidence

| Gate | Command / Check | Raw Result |
|---|---|---|
| `vox-orchestrator` `orch_daemon` | `cargo test --broker-run-timeout 1800 -p vox-orchestrator --lib orch_daemon` | `43 passed; 0 failed; 0 ignored; 1585 filtered out` (`0.63s`) |
| `vox-orchestrator-mcp` lib | `cargo test --broker-run-timeout 1800 -p vox-orchestrator-mcp --lib -- gui_ops::dto::chat http_gateway project_jj_scheduler_tools batch_and_eval_gate` | `115 passed; 0 failed; 0 ignored; 1341 filtered out` (`1.73s`) |
| `vox-orchestrator-mcp` auth | `cargo test --broker-run-timeout 1800 -p vox-orchestrator-mcp --lib -- http_gateway::floor_origin_tests` | `2 passed; 0 failed; 0 ignored; 1455 filtered out` (`0.64s`) |
| 2-repo chaos integration | `cargo test --broker-run-timeout 1800 -p vox-orchestrator-mcp --test multi_repo_chaos` | `1 passed; 0 failed; 0 ignored; 0 measured` (`0.15s`) |
| `vox-gui` orchestrator/manifest | `VOX_GUI_SKIP_SIDECAR_AUTOBUILD=1 cargo test --broker-run-timeout 1800 -p vox-gui --bin vox-gui -- commands::orchestrator remote::manifest` | `27 passed; 1 failed` (`0.60s`); sole failure is pre-existing unowned `remote-gate-mesh-console.json` containing retired `"coderabbit"` & `"mercatus"` (`chat`, `console`, `mesh` match verbatim) |
| TypeScript | `pnpm --dir crates/vox-gui/ui typecheck` | `EXIT 0` |
| Vitest (replay & rail) | `mapAgentEvent`, `sessionChatStore`, `ChatExecutionRail` | `3 passed (3), 77 passed (77)` |
| Vitest (shell & chat) | `ChatSurface` (78), `Loquela` (53), full `App.test.tsx` (35) | `3 passed (3), 166 passed (166)` (`45.00s`) |
| Stateful Playwright E2E | `VOX_E2E_PORT=1499 pnpm --dir crates/vox-gui/ui exec playwright test e2e/axis-chat-ddd-isolation.spec.ts --project=chromium` | `1/1 passed` (`11.2s`) |
| Parity & security gates | `gui-catalog-parity`, `gui-vuv-sync --check`, `crate-edges`, `secret-env-guard` | `passed (modules=71)`, `OK (7 surfaces)`, `OK (677 edges)`, `secret-env-guard OK` |
| `vox ci pre-push` | `vox ci pre-push` (fast mode) | `rustfmt --check (481 .rs)` `OK`, `line-endings` `OK`, `sync-ignore-files` `OK`, `operations-verify` `OK (1498 rows)`, `gui-catalog-parity` `OK`, `gui-surface-registry` `OK`, `capability-sync` `OK`; 6 pre-existing unowned `ssot-drift` failures (detailed below) |

## Pre-Existing Unowned Failures (Not Introduced by `v13.1`)
- `remote-gate-mesh-console.json`: stale `"coderabbit"` and `"mercatus"` rows vs live `surface-registry.v1.yaml`.
- `vox ci gui-tour-parity --write-fingerprint`: `docs-astro/src/data/tour-manifest.v1.json` missing required `shots` array.
- `vox ci pre-push` (`ssot-drift`): `command_compliance` (unrebuilt sibling `vox-cli` registry), `gui_cli_claims` (`RepositoryProbeGrid.tsx:100` `vox vcs status`), `capability_index`, `reader_map` (`libnull.rlib`/`nohup.out`/`vox-cli-research`/`vox-config`/`vox-doc-pipeline`), `workflow_policy_guard` (`cr-l8-corpus-feedback.yml`), `docs_system_parity` (`docs-self-heal`/`sync-ignore-files`/`docs-drift-refresh`).
