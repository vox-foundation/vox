---
phase: 751-proof-harness-shipping-and-skill-audit
plan: "07"
status: in-progress
---

# 751-07: `vox-orchestrator-d` in the desktop app

Task 1 is merged as vox-foundation/vox#1033 (`6a94a2c14`, 2026-12-31). Task 2 is open.

## Done

- The daemon is a third sidecar (`tauri.conf.json`, `build_sidecar.rs`, `scripts/gui-build.vox`).
- `gui-macos.yml` and `nightly-artifacts.yml` extract it from the `vox` archive.
- `release-gui.yml` builds the sidecars with thin LTO and 16 codegen units.

## Checked

- Local: `ci_workflow_contract` 80/80; both unpack steps on fake archives.
- Hosted CI on the PR: 14 checks passed, including the `vox-gui` sidecar tests.

## Open

- Task 2: no hosted desktop build of a commit with this change is linked yet, for any of the four targets.
- The `release-gui.yml` settings and `scripts/gui-build.vox` have not been run.

## Follow-up fix

The first Windows nightly after 751-05 reached the 180 minute cap. vox-foundation/vox#1038 raises that
job to 4 compile jobs. The next scheduled nightly is its proof.
