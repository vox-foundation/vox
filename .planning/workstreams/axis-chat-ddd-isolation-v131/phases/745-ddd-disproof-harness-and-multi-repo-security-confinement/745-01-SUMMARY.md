---
phase: "745"
plan: "01"
status: complete
requirements: [SEC-DDD-01, SEC-DDD-02, SEC-DDD-04, SEC-DDD-05]
deferred_to_phase_750: [SEC-DDD-03 (Playwright VOX_E2E_PORT & stateful tauriMock)]
---

# Phase 745 Plan 01 — Summary

**Milestone:** `v13.1` (`axis-chat-ddd-isolation-v131`)  
**Pipeline:** 4-stage `/workflows` (`v131_phase745.py`) + Stage 3 fresh-context Adversarial DDD Reviewer (`30b776c3-059c-46a9-98ab-8793c5531c79`) + Stage 4 targeted fixes & post-Stage-4 verification on warm `target/debug`.

## Changes Shipped (22 files)

- **Capsule Store & `VOX_HOME` Isolation (`SEC-DDD-01`):**
  - `crates/vox-orchestrator-types/src/project_capsule.rs`: Added `#[serde(default)] pub archived: bool` on `ProjectCapsuleV1` + unit tests.
  - `crates/vox-repository/src/project_capsule_store.rs` & `lib.rs`: Added `CapsuleManifestRecord.archived`, `ProjectCapsuleStore::for_user_projects_dir`, `set_archived`, and `validate_capsule_repo_root` (canonicalizes dir, requires `.git`/`.jj`, denylists system roots, `$HOME`, `~/.ssh`, `~/.gnupg`, `~/.aws`, `~/.kube`, `.vox/{secrets,run,projects}`, absolute `<VOX_HOME>/{secrets,run,projects}`, ignores relative `VOX_HOME`).
  - `crates/vox-orchestrator/src/project_coordinator.rs`: Propagated `archived` and added `validate_live_capsule_bindings` (`len >= 1` + canonical root validation).
  - `crates/vox-gui/src/commands/daemon.rs` & `crates/vox-orchestrator-d/src/bin/vox_orchestrator_d.rs`: Added `"VOX_HOME"` to `FORWARDED_DAEMON_ENV_KEYS` and aligned `token_file_path()` in both binaries to `vox_config::paths::dot_vox_user_dir().join("run").join("orchestrator-daemon.token")`.
- **Authenticated `CallerOrigin` & `PolicyGrant` (`SEC-DDD-01`, `CDX-01`):**
  - `crates/vox-orchestrator/src/oversight/floor.rs`, `crates/vox-orchestrator-mcp/src/permission_modes.rs`, `contracts/orchestration/permission-modes.v2.yaml`: Added `vox_project_capsule_upsert` to `POLICY_GRANT_TOOLS` with `always_requires_approval: true`, `floor: policy_grant` lockstep.
  - `crates/vox-orchestrator-mcp/src/caller_role.rs`, `floor_gate.rs`, `dispatch.rs`, `http_gateway/rpc_tools.rs`: Added `CallerOrigin` (`HumanLocalTauri | HumanRemoteOperator | AgentToolLoop | ExternalMcp`), wrapped HTTP/WS gateway calls in `with_untrusted_external_mcp`, enforced `refuse_agent_floor_resolution` against both agent and untrusted external origins, and added `human_gui_bypasses_capsule_park`.
  - `crates/vox-orchestrator-mcp/src/project_jj_scheduler_tools.rs` & `input_schemas/vcs_and_workspace.rs`: User-scoped capsule store, canonicalized persisted `root_path`s, legacy manifest validation (skipping invalid with `tracing::warn!`), zero `unsafe` in tests, `archived` + `minItems: 1` + `additionalProperties: false` schema tightening.
- **Confinement, Git `--` & Sync Plan Mode (`SEC-DDD-02`, `CDX-03`):**
  - `crates/vox-orchestrator-mcp/src/workspace_path.rs`, `compiler_tools.rs`, `git_tools.rs`, `chat_tools/plan.rs`: Added `resolve_confined_path_in_root`, `read_to_string_confined_in_root`, and permission-preserving atomic `write_bytes_confined_in_root`; confined `apply_structured_edit` and `PLAN.md` writes; added `validate_git_path_arg` (rejects leading `-` and `:`, uses `--`, checks `o.status.success()`).
  - `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/lifecycle_hooks.rs`, `message.rs`, `message/try_agent_turn.rs`: Canonicalized tool aliases in `plan` mode, blocked mutating/write/shell/policy/history/external tool classes, and threaded `dry_run: true` / `mode == "plan"` as `Some("plan")`.

## Post-Stage-4 Verification (Raw Counts)

- `cargo test -p vox-repository --lib project_capsule_store`: `test result: ok. 5 passed; 0 failed` (`17.19s`)
- `cargo test -p vox-orchestrator --lib project_coordinator`: `test result: ok. 3 passed; 0 failed` (`1m 53s`)
- `cargo test -p vox-orchestrator-mcp --lib -- caller_role workspace_path compiler_tools git_tools floor_gate lifecycle_hooks project_jj_scheduler_tools`: `test result: ok. 46 passed; 0 failed` (`3m 06s`)
- `cargo test -p vox-orchestrator-mcp --test it pending_approvals`: `test result: ok. 22 passed; 0 failed` (`2m 33s`)
- `cargo check --broker-run-timeout 1800 -p vox-orchestrator-d`: `Finished dev profile` (`1m 58s`, `0` errors)
- `VOX_GUI_SKIP_SIDECAR_AUTOBUILD=1 cargo test --broker-run-timeout 1800 -p vox-gui --bin vox-gui commands::daemon`: `test result: ok. 19 passed; 0 failed` (`9m 36s`)
- `vox ci crate-edges`: `crate-edges: OK (677 live in-tree edges within baseline)`
- `vox ci secret-env-guard`: `secret-env-guard OK`

## Pre-Stage-4 Unchanged-File Baselines (Recorded Prior to Stage 4)

- `vox-orchestrator-types`: `74/74` passed (`cargo nextest`)
- `vox-orchestrator --lib oversight::floor`: `14/14` passed
- `vox-orchestrator --test project_tabs_jj_pity_chaos`: `3/3` passed

## Review Reconciliation

See [745-REVIEW.md](745-REVIEW.md). Two deferred items tracked explicitly:
- `CDX-01` full remote operator scope: `with_human_remote_operator` wired in Phase `750` (`OBS-05`).
- `CDX-03` OS `openat`/`O_NOFOLLOW` dirfd: deferred to keep zero new crate edges; cross-platform canonicalize + symlink-leaf refusal + permission-preserving atomic rename verified.
