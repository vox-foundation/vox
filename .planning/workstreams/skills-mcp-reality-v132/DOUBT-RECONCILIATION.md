# Evidence and doubt reconciliation: Milestone v13.2

**Date:** 2026-12-30 | **Code read at:** `origin/main` `625690c0a` | **Method:** static reading plus
three local binaries. The chat and external-server paths were **not** run live, and a local test run
was lost to a machine crash with no result. Phase 751 supplies the live proof.

Reviews: one blind review of the MCP code, one of the skills code, one of the requirements draft.
Revised after the third; the revision was not reviewed again. The user declined a cross-model
review.

## Findings

Short paths: `mcp/` = `crates/vox-orchestrator-mcp/src/`, `orch/` = `crates/vox-orchestrator/src/`,
`host/` = `crates/vox-plugin-host/src/`.

| Finding | Evidence | Checked on `main` |
|---|---|---|
| Chat reads a skill registry nothing fills | Read at `mcp/chat_tools/mod.rs:348`; created empty at `orch/orchestrator/core/mod.rs:38`; skills load into another at `mcp/server_state.rs:458`; no other access in `crates` or `apps` | Yes |
| `vox_skill_use` does not declare its `id` parameter | `mcp/input_schemas/mens_and_ops.rs:82-88` | Yes |
| Re-adding an edited skill keeps the old text | Default version `host/skill_parser.rs`; same-version skip `host/skill_registry.rs` | Yes |
| `vox_skill_add` hides load failures | `mcp/skills_tools.rs:359` | Yes |
| `vox_skill_run` runs the caller's command, not the skill's script | `mcp/skills_tools.rs:409-425` | Yes |
| Script time limit is checked only after exit; `seccomp=unconfined` | `crates/vox-skills/src/sandbox/runner.rs` | Yes |
| Sandbox image build has no caller; Dockerfile has a `//` line | `sandbox/runner.rs:88`, `sandbox/image.rs` | Yes |
| One active skill for the whole server, never cleared | `mcp/skills_tools.rs`, `mcp/dispatch.rs` | Yes |
| Background tasks get the skill's name, not its body | `orch/runtime.rs` | Yes |
| `allowed-tools` is never read; exact-name matching only | `host/skill_parser.rs`, `mcp/skill_permissions.rs` | Yes |
| Project skills load at start-up with no trust check | `mcp/skills_hydrate.rs:11`, `mcp/server_state.rs:406` | Yes |
| Skill output lacks the folder and file list | `mcp/skills_tools.rs` | Yes |
| Installs record no source, commit or hash | `host/user_install.rs` | Yes |
| External MCP calls are resolved, never sent | `mcp/t3_wave3_tools.rs:1866-1893`; no consumer of `client_tool_name` | Yes |
| External tools are not offered in chat | Lane `interop` in `contracts/mcp/tool-registry.canonical.yaml:564`; chat lanes at `mcp/chat_tools/chat/agent_loop.rs:220`; no priority list names them | Yes |
| Callers can replace the external tool registry | `mcp/t3_wave3_tools.rs:1780-1803` | Yes |
| A session safety rule would refuse most external calls after a file read | `mcp/profiles.rs`, `mcp/dispatch.rs:155` | Yes (effect inferred) |
| Tools missing from the risk table are not gated; allowlist is keyed by tool name only | `mcp/permission_modes.rs:145`, `mcp/approval_allowlist.rs:18` | Yes |
| Releases lack `vox skill`; `vox mcp` refuses | `crates/vox-cli/src/lib.rs:395`, `commands/mcp.rs:15-19`, `commands/ci/release_build.rs:167` | Yes; refusal also seen on three binaries |
| Two bundled skills name missing tools; 30 GSD skills are stored twice | `vox_browser_research`, `vox_search_query`; `assets/skills` and `crates/vox-skills/skills/gsd` | Yes |
| v12.6 is marked complete but is not on `main` | Commit `5947d422b` is not an ancestor of `origin/main` | Yes |

**Correction:** an 80-character cut on skill descriptions was first reported as a `main` defect. It
exists only on the development branch; `main` allows 1,024 characters.

## How the review of draft 1 was settled

| # | Finding | Result |
|---|---|---|
| 1 | Existing safety rule would refuse most external calls | Confirmed (`profiles.rs:342`, `dispatch.rs:155`). MCP-01, MCP-03 |
| 2 | "Same approval as built-in tools" means none for most tools | Confirmed (`permission_modes.rs:145`). MCP-03, ECO-07 |
| 3 | brPrompts has no `SKILL.md`, so it cannot be installed | Confirmed (0 files). ECO-06 |
| 4 | v12.6 code is not on `main` | Confirmed. PROOF-04, SKILL-08 |
| 5 | A failing suite cannot be merged | Confirmed. Rule rewritten |
| 6 | Strict `allowed-tools` would break imported skills | Confirmed (exact name match). SKILL-06 |
| 7 | Scripts became runnable before trust existed | Confirmed. Trust is in 752, scripts in 753 |
| 8 | Nothing guaranteed a skill is offered | Accepted. SKILL-02 |
| 9 | 80-character cut not found | Correct for `main` (1,024). Requirement removed |
| 10 | `vox mcp` has no gate; checks too weak | Gate part wrong: `commands/mcp.rs:15-19` refuses without the feature. Rest accepted. PROOF-02, PROOF-03, MCP-06 |
| 11 | Skill measurement had no budget or pass mark | Accepted. QUAL-02, QUAL-03 |
| 12 | Some items already exist | Accepted. Items labelled |
| 13 | Standard `.mcp.json` conflicts with pin rules | Accepted. MCP-05 |
| 14 | Unclear ownership with v13.1 | Accepted. SKILL-04, shared files |
| 15 | Calling and offering tools were split | Accepted. Both in 754 |
