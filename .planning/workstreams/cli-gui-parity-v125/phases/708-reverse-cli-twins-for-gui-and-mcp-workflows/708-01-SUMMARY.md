# Phase 708 Summary: Reverse Parity Closure: GUI/MCP-Only Operator Workflows Exposed in `vox-cli`

**Plan:** `708-01-PLAN.md`  
**Status:** Complete (2026-12-25)  
**Requirements Verified:** `REV-01`, `REV-02`, `REV-03`, `REV-04`, `REV-05`

## Artifacts Created / Modified

- `crates/vox-cli/src/commands/approvals.rs` — Added `vox approvals {list, show, approve, reject, allowlist}` backed by `vox_pending_approvals`, `vox_resolve_approval`, `vox_list_approval_allowlist`, and `vox_add_approval_allowlist_entry` via `daemon_tool::tool_call`, with adjacent unit test.
- `crates/vox-cli/src/commands/tasks.rs` — Added `vox tasks {list, submit, reprioritize, rename, cancel, done}` (alias `hopper`) backed by `orch.hopper.list` / `vox_hopper_*`, with adjacent unit test.
- `crates/vox-cli/src/commands/status.rs` — Added `vox status [--json]` delegating to `repo::RepoCmd::Status`, with unit test covering `vox status --json` and `vox mesh list` parsing.
- `crates/vox-cli/src/commands/mod.rs`, `crates/vox-cli/src/lib.rs`, `crates/vox-cli/src/cli_dispatch/mod.rs` — Registered `approvals`, `tasks`, `status`, and top-level `Cli::Mesh` forwarding (`argv_normalize.rs:804` already delegated `"mesh"` to `vox-ml-cli`; exposing `Cli::Mesh` makes it visible to clap, `CommandCatalog`, `docs_cli_claims`, and `gui_cli_claims`).
- `crates/vox-cli-research/src/model/mod.rs` — Added `ModelCmd::{Active, Set { model_id }}` backed by `VoxCapabilityCodeGenModel` / `preferences.rs`, with unit test assertions.
- `crates/vox-cli-research/src/chat.rs` — Added `#[command(args_conflicts_with_subcommands = true, arg_required_else_help = true)]`, `ChatSubcmd::{Sessions, History, Fork, Rewind, Posture}`, and `run_subcmd` while preserving bare `vox chat "<message>"` backwards compatibility.
- `crates/vox-gui/ui/src/components/surfaces/Approvals/ApprovalsView.tsx` & `Models/ModelsView.tsx` — Updated displayed CLI commands to real `$ vox approvals list --mode ${permissionMode}` and `$ vox model set ${activeModel ?? 'auto-route'}`.

## Verification Outputs

- `cargo test --broker-run-timeout 900 -p vox-cli-research --lib -- chat_args_require_message` (`task-800`): **`1 passed; 0 failed`** (completing **`203/203`** `vox-cli-research` chat + model tests from `task-716`).
- `cargo test --broker-run-timeout 900 -p vox-cli --lib -- approvals tasks status ...` (`task-810` + `task-820`): **`186/186` passed**.
- `cargo run --broker-run-timeout 900 -p vox-cli -- ci gui-cli-claims`: **`gui-cli-claims: OK (0 findings)`**.
