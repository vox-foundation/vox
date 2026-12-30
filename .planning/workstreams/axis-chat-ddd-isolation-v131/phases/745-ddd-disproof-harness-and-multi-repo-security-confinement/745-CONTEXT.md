# Phase 745: DDD Disproof Harness & Multi-Repo Security Confinement - Context

**Gathered:** 2026-12-29
**Status:** Ready for planning
**Mode:** Auto-generated (infrastructure phase — autonomous mode)

<domain>
## Phase Boundary

Deliver user-scoped `ProjectCapsuleStore` storage (`VOX_HOME` passthrough), `archived: bool` + immutable `project_id`/`slug` decoupling, live canonical `.git`/`.jj` repo-binding validation with sensitive-path denylisting, authenticated `CallerOrigin` gating (`CDX-01`) with `PolicyGrant` protection for `vox_project_capsule_upsert` (bypassed only for authenticated human GUI CRUD), TOCTOU-safe confinement (`CDX-03`) across `workspace_path.rs`, `vox_apply_structured_edit`, `vox_plan`, and `git_diff`/`git_blame` (`--`), and sync-turn `dry_run: true` / `mode == "plan"` write blocking.
</domain>

<decisions>
## Implementation Decisions

### Capsule Store & Validation
- Add `ProjectCapsuleStore::for_user_projects_dir(projects_dir)` storing manifests directly at `<dot_vox_user_dir>/projects/<slug>.json` (no double `.vox/.vox`).
- Add `#[serde(default)] pub archived: bool` on `ProjectCapsuleV1` and `CapsuleManifestRecord` so legacy JSON manifests remain readable.
- Add `validate_capsule_repo_root` checking canonical directory existence, `.git` (file or dir) or `.jj` dir, denylisting filesystem root, system dirs, `$HOME` root, `~/.ssh`, `~/.gnupg`, `~/.aws`, `~/.kube`, and `<VOX_HOME or ~/.vox>/secrets`.
- Add `"VOX_HOME"` to `daemon.rs` `FORWARDED_DAEMON_ENV_KEYS` and resolve `token_file_path()` via `vox_config::paths::dot_vox_user_dir()`.

### Security & Caller Origin
- Classify `vox_project_capsule_upsert` in `POLICY_GRANT_TOOLS`, `RISK_CLASSES`, and `permission-modes.v2.yaml` with `always_requires_approval: true` and `floor: policy_grant`.
- Introduce `CallerOrigin` (`HumanLocalTauri | HumanRemoteOperator | AgentToolLoop | ExternalMcp`) in `caller_role.rs` with task-local transport scopes so unauthenticated external MCP and agent tool-loop callers fail closed against self-granting capsules or resolving floored approvals.
- Allow authenticated human GUI callers to bypass the capsule upsert self-park under `PermissionMode::Ask`.

### Confinement & Plan/Dry-Run Enforcement
- Add `resolve_confined_path_in_root`, `read_to_string_confined_in_root`, and atomic sibling temp-rename `write_bytes_confined_in_root` rejecting absolute escapes, `..` traversal, parent symlink escapes, and symlink write targets.
- Use confined read/write in `compiler_tools::apply_structured_edit` and `chat_tools::plan` (`PLAN.md`).
- Guard `git_diff` and `git_blame` with `validate_git_path_arg` + `--` separator.
- Enforce `dry_run: true` and `mode == "plan"` downward via `permission_mode = Some("plan")` in `evaluate_pre_tool_use_hook_for_mode`.
</decisions>

<code_context>
## Existing Code Insights

- `crates/vox-repository/src/project_capsule_store.rs` already uses atomic temp-file + rename in `save()`.
- `crates/vox-orchestrator-mcp/src/floor_gate.rs` tests `every_gated_tool_is_registered_or_reserved`, so only registered tools may enter `POLICY_GRANT_TOOLS` / `RISK_CLASSES`.
- `crates/vox-orchestrator-mcp/tests/it/pending_approvals_tests.rs` asserts exact lockstep between `RISK_CLASSES` and `contracts/orchestration/permission-modes.v2.yaml`.
</code_context>

<specifics>
## Specific Ideas

Preserve zero new crate edges (`vox-gui`, `vox-db`, `vox-repository`). Keep `VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=axis-chat-ddd-isolation-v131` for all cargo invocations.
</specifics>

<deferred>
## Deferred Ideas

None — scoped strictly to `SEC-DDD-01..05`.
</deferred>
