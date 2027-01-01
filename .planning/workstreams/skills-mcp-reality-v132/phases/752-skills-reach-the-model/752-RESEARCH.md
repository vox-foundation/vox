# Phase 752: Skills reach the model - Research

**Researched:** 2027-01-01, code at `08d08321c` (origin/main plus the 751 planning records)
**Domain:** Vox skill registry, chat agent loop, tool gates (Rust)
**Confidence:** HIGH for current code (read this session). Nothing was built or run. MEDIUM for 754 overlap (754 has no plans yet).

Short paths: `mcp/` = `crates/vox-orchestrator-mcp/src/`, `host/` = `crates/vox-plugin-host/src/`, `orch/` = `crates/vox-orchestrator/src/`.

## Summary

Chat builds its skill list from a registry nothing fills, so today no skill is listed and no pinned skill is injected. Fixing that is small. Three things found beyond the milestone's findings would still stop the phase's goal:

1. **Using a skill locks the session out of editing.** The Rule-of-Two check (a session may not combine untrusted input, private access and state change) counts `vox_skill_use`, `vox_skill_search` and `vox_skill_list` as untrusted input. After any of them, `vox_apply_structured_edit` and `vox_run_tests` are refused, for the rest of that session. This needs a user decision (a security change).
2. **Skill text is cut.** Every tool result over 6,000 characters is cut in the middle, and old results are masked after two iterations. Four bundled skills are over the limit.
3. **PR vox-foundation/vox#1041 already implements parts of SKILL-03/04/05**, differently from what the requirements ask, and it turns the skill limit off for background tasks.

**Primary recommendation:** get the user's answer on item 1 before planning the SKILL-03 tests; plan SKILL-01 plus the `vox-plugin-host` changes first (no overlap with #1041); plan everything in the chat loop on top of #1041.

## Constraints already decided

There is no `752-CONTEXT.md`. From the approved milestone files:

- A requirement is done only when a named test drives a production entry point. `[new]` items (all of SKILL-01..08) include the test and its recorded failure on the commit before. [VERIFIED: REQUIREMENTS.md]
- SKILL-04: "This milestone owns the backend; v13.1 Phase 748 owns the interface." [VERIFIED: REQUIREMENTS.md]
- `dispatch.rs`, the operations catalog and input schemas are sequenced with 754 and v13.1 746-748, never edited in parallel. [VERIFIED: ROADMAP.md]
- Execution of 752 waits for #1041. [VERIFIED: STATE.md]
- Out of scope here: installing provenance, marketplace, bundling for released binaries, script execution (753); usage records (756).

## Project Constraints (from CLAUDE.md / AGENTS.md)

- Every new `pub fn` in `crates/*/src` needs an adjacent test.
- Check only touched crates (`cargo check/nextest/clippy -p`); never `--workspace`. Background builds through `~/dev/bin/run-watched`, one at a time (machine panicked 2026-12-30, 751-CONTEXT).
- No new crate edge without user approval; `exceptions` and baselines are user-only.
- Hashing only through `vox-crypto` (`bundle.rs` already uses `sha3` directly; do not add more).
- New concepts: update `docs/src/architecture/where-things-live.md` in the same PR.
- Never hand-edit `*.generated.md`. Never edit another agent's worktree.

## Current code paths

| What | Where | What it does |
|---|---|---|
| Two registries | `orch/orchestrator/core/mod.rs:38` creates one; `mcp/server_state.rs:470` creates another | Loaders fill the MCP one. `orch/monitor.rs:99-101` (continuation prompts) and the chat prompt read the orchestrator one |
| Chat catalog and pin | `mcp/chat_tools/mod.rs:348` `let reg = &state.orchestrator.skill_registry;`, used to `:402`; called from `mcp/chat_tools/chat/message.rs:350-356` | Renders `## Skills` (cap 24) and the pinned body, from the empty registry |
| Catalog render | `mcp/chat_tools/skill_catalog.rs:475-513`, pinned `:517-531` | Sorts by reliability then name; dropped names only logged. Pinned body silently cut at `PINNED_BODY_CAP = 32 * 1024` |
| Boot loading | `server_state.rs:471-509` (builtins no-op, plugin skills, external roots, all spawned); daemon: `crates/vox-orchestrator-d/src/daemon_steps/run.rs:166-178`, then `server_state.rs:740-744` | Loaded once at boot. No rescan |
| Roots | `crates/vox-config/src/paths.rs:296-312` | `<ws>/{.vox,.cursor,.agents,.claude}/skills`, same four under home, then `<ws>/assets/skills` |
| Discovery | `host/external_skills.rs` `discover_external_skills` | First root wins; bad files only warned |
| Install | `host/skill_registry.rs:201`; `:266-276` | `existing.manifest.version == version` returns `already_installed` and keeps the old body |
| `vox_skill_add` | `mcp/skills_tools.rs:335-374`; `:356-362` | `if let Ok(..)` and `let _ = install_bundle` swallow read, parse and install errors |
| `vox_skill_use` | `skills_tools.rs:219-224`, `:247-276`; schema `mcp/input_schemas/mens_and_ops.rs:81-88` | Schema is `{"type":"object","additionalProperties":true}`; returns `name`, `description`, `body` |
| Active skill | `server_state.rs:133`; set at `skills_tools.rs:236` | One `Option<String>` per server, never cleared |
| Enforcement | `mcp/dispatch.rs:290-296`; `mcp/skill_permissions.rs:33-55` | Exact name match against `manifest.tools`; also filters offered tools (`mcp/llm_bridge/tool_selection.rs:216-230`) |
| Per-turn pin and exclude | `mcp/chat_tools/params.rs:96-97` (`skill`, alias `active_skill`), `:115-117` (`skill_exclusions`); `message.rs:559,663` pass `params.skill` as the active skill | The GUI already sends both |
| Tool offer | `mcp/chat_tools/chat/agent_loop.rs:276-381`; frozen core `agent_loop/ast_slice_and_preflight.rs:26-39` | Lanes `["ai","app"]`; skill tools are lane `interop`. `vox_skill_search` is always offered; `vox_skill_use` only if ranked in; neither in plan mode |
| Parser | `host/skill_parser.rs:53`, tools at `:102`, list split `:175` | `allowed-tools` is never read; lists split on commas only |
| Background task | `orch/runtime.rs:394-400` | Sends `ACTIVE_SKILL: <name>` plus the fixed `GSD_FRAMEWORK_PROMPT`, no body |
| Trust | none | No project trust store anywhere (searched `trusted_*`, `trust_project`, `workspace_trust`). `mcp/approval_allowlist.rs` is the pattern for a per-repo yes/no |

## Is the model told a skill's folder?

**No.** `SkillUseResponse` is `{name, description, body}` (`skills_tools.rs:219-224`); the catalog line is `- {name} — {description}`; the pinned block is name plus body. `skills_hydrate.rs` drops `ext.path` after logging it, and `RegisteredSkill` holds only `manifest`, `body`, `source`. So relative references (`references/x.md`) cannot be resolved. The only general file reader offered is `vox_repo_query_file`, described as "Read a path across cataloged local repositories with per-repository path sandboxing", so a skill under `~/.claude/skills` is very likely unreadable with it [ASSUMED: sandbox refusal not run].

## Does the Rule-of-Two check block edits after a skill is used?

**Yes.** Read from code; not run by me.

- `mcp/profiles.rs:210-212`: `untrusted_external_input` is true when `e.product_lane == "interop"`.
- `contracts/mcp/tool-registry.canonical.yaml`: `vox_skill_use`, `_search`, `_list`, `_info` are `product_lane: interop`, `side_effect_class: read_only`.
- `vox_apply_structured_edit` and `vox_run_tests` are `side_effect_class: spawns_process`, which sets both other axes (`profiles.rs:236-240`, `:264-272`).
- `profiles.rs:348` refuses when the union reaches 3. The union is kept per session id (`dispatch.rs:156-160`), so it works in both orders: after an edit, `vox_skill_use` is refused.
- `vox_repo_query_file` adds only "private access", so reading still works.
- Corroboration: `751-V126-CLOSEOUT.md` PREC-02 says the same, and #1041's own live run records `vox_apply_structured_edit` "blocked by **Meta Rule of Two**" after `vox_skill_use`.
- Calls with no chat session (background tasks, external MCP clients) all share the session `"server"`, so one skill use plus one edit anywhere among them locks the rest.
- A pinned skill injected into the system prompt goes through no dispatch and adds no axis.

#1041 makes this more frequent: it pins `vox_skill_use` and appends "call vox_skill_use ... before executing" to matching turns. It does not change `profiles.rs`.

**Decision needed from the user** (same kind as the approved MCP-03 change):

| Option | Effect | Cost |
|---|---|---|
| A (recommended) | `classify_tool_risk_axes` stops counting `vox_skill_use/_search/_list/_info` as untrusted | Safe only with SKILL-07 in place, since skill text then comes from the user's own installs or a trusted project. Descriptions from `vox_skill_discover` stay untrusted |
| B | Ask the user on conflict | Prompt on ordinary skill use; new approval path shared with 754 |
| C | Leave it | Skills work only in read-only sessions; the phase goal is not met |

Do not "fix" it by changing `product_lane`: lanes drive tool offering and the GUI.

## Phase requirements: what is missing

| ID | Missing | Smallest change | Test that must fail today |
|---|---|---|---|
| SKILL-01 | One registry; rescan; edited re-add; reported failure | Read `state.skill_registry` in `chat_tools/mod.rs:348`, and build states with `orchestrator.skill_registry.clone()` (`server_state.rs:470`, `run.rs:169`) so monitor and chat share it. Compare content hash, not version, at `skill_registry.rs:268`. Rescan roots at the start of each chat turn (#1041 adds `hydrate_workspace_skills_now`; call it) so a CLI `vox skill add` shows up. Drop removed skills. Return errors in `skill_add` and `skill_use` | Add a skill after state creation, run a scripted turn, assert the request body names it; re-add edited text; add a broken skill and assert `success:false` |
| SKILL-02 | "Installed or pinned always offered", relevance beyond budget, visible omissions | `RegisteredSkill` needs the skill directory, from which user-installed vs bundled/plugin follows. Keep installed and pinned in the system prompt; fill the rest stably; put relevance picks beyond budget into the user-turn rider (system prompt must stay day-stable, `message.rs:358`), scored by the existing `state.skill_search_index`. Name the omitted ones in one catalog line and in turn telemetry | 30 bundled-style skills plus one installed late in the alphabet; assert it is in the request and omissions are named |
| SKILL-03 | Declared parameter, folder, file list, readable files, marked cuts | Own schema arm for `vox_skill_use`: required `id` with a description, optional `file`. Return `dir` and `files`; `file` reads one file, canonicalised and confined to `dir` (refuse `..`, absolute paths, symlinks out). Pin `vox_skill_use` in the chat turn (#1041 does). Exempt it from the 6,000-character cap and from masking (below). Mark the 32 KB pinned cut | Scripted model calls `vox_skill_use` with an 11 KB skill, then reads `references/x.md`; assert full body and file content in the next request |
| SKILL-04 | Per project and session, clearable | `ServerState` map keyed `(repository_id, session_id)` replacing the single `Option`. Dispatch already knows the session (`CURRENT_TOOL_TRACE`), so read the map there. Supersedes #1041's per-turn task-local, which forgets the skill at the end of the turn | Two sessions, different restrictive skills; each refused only its own; clear one |
| SKILL-05 | Body reaches the task | #1041 adds `load_skill_body` for its tool loop. Remaining: the no-`LlmConfig` fallback still sends the name plus GSD prompt; unknown skill should fail or say so; include the folder | Submit a task with a fixture skill named `code-review`; assert its marker in the model request. (The bundled `gsd-code-review` was dropped by the user, so the test supplies the skill) |
| SKILL-06 | Read `allowed-tools`, map names, narrow only, inherit | New `allowed_tools` field in `vox-plugin-types` `SkillManifest` (keep `tools`: it also drives the macro fallback at `dispatch.rs:870`). Parse space/comma string or YAML list, not splitting inside `()`. One mapping table; report unmapped names, never restrict to nothing. Server injects the caller's limit into `vox_submit_task`/`vox_spawn_agent`, next to the existing `chat_session_id` injection (`agent_loop/batch_and_eval_gate.rs`, search `bg_work_id`) | Skill with `Read Bash(git:*)`: `git status` runs, `git status; rm x` and an edit are refused, also from a submitted task |
| SKILL-07 | No trust at all | Skip roots under the workspace (all four, and `assets/skills`) in `skills_hydrate.rs` unless the project is trusted. Store like `approval_allowlist` (`repository_id` hashes the canonical path and origin, `crates/vox-repository/src/id.rs:6-19`); lookup error means untrusted. Only a human may grant it (CLI `vox skill trust`, or a floored tool) | Skill in `<tmp>/.agents/skills`: absent from the request and from `vox_skill_use`; trust; present |
| SKILL-08 | Disable persists only client-side; no unload | Per-session state from SKILL-04 gains `pinned` and `disabled`. Reuse the existing `skill` and `skill_exclusions` chat params for the GUI. "Unload" clears the session entry. Only the user may unpin or unload, never the model | Pin, then disable, then unload, across three turns of one session; assert each next request |

### SKILL-03: why full text does not arrive today

- `agent_loop/context_and_memo.rs:31`: `MAX_SINGLE_TOOL_OUTPUT_CHARS: usize = 6_000`, applied to every result at `agent_loop.rs:1082-1083` (head about 3.2 KB, tail about 2.2 KB). [VERIFIED]
- `orch/compaction.rs:690` `mask_stale_intraturn_turns` replaces tool results from 2 or more iterations ago, over 360 characters, with a short preview. [VERIFIED]
- Over the cap: `brainstorming` 10,619 bytes, `mcp-builder` 9,092, `frontend-design` 8,260, `skill-creator` 8,023. [VERIFIED: wc]

### SKILL-06: holes a plan must close

- `skill_permissions.rs` lets `vox_skill_run`, `_add`, `_install`, `_uninstall`, `_remove` through any limit. `vox_skill_run` runs a caller-supplied command. Remove these from the exempt list.
- The model can call `vox_skill_use` on an unrestricted skill and replace the limit. A later skill must only add limits until the user clears.
- `registry.get(skill_id)?` means an uninstalled or misnamed active skill imposes no limit. A pin by name whose `id` differs (plugin skills) is silently unrestricted. Resolve to id and fail closed.
- `Bash(git:*)` needs the arguments, but the check takes only a tool name. Pass `args`; for shell tools require the prefix and refuse `; & | < > $ ( )`, backticks and newlines.
- #1041's `McpToolDispatcher::dispatch` wraps calls in `with_turn_active_skill(None, ..)`, so a background task is limited only in which tools are offered, not in which run. `ToolDispatcher::dispatch` needs to carry the task's limit.
- `allowed-tools` means "pre-approved" in the spec ("A space-separated string of tools that are pre-approved to run" [CITED: agentskills.io/specification]) and in Claude Code, which does not restrict with it [CITED: code.claude.com/docs/en/skills]. SKILL-06 chooses the opposite: narrow only. Follow the requirement; say so in the docs.

Proposed name map (planner to confirm): `Read` to `vox_repo_query_file`; `Grep`, `Glob` to `vox_repo_query_text`; `Write`, `Edit` to `vox_apply_structured_edit`; `Bash` to `vox_terminal_exec` (+ `_read`, `_send_input` only for unrestricted `Bash`, since sent input bypasses a prefix); `Task` to `vox_submit_task`/`vox_spawn_agent`; `WebFetch`, `WebSearch` to the browser/research tools. `vox_*` names pass through. [ASSUMED]

## Architecture

```
skill roots (disk) --rescan per turn--> trust filter --> ONE SkillRegistry (with dir)
                                                            |
session state (pinned, disabled, active) --------------+    |
                                                       v    v
chat_message --> system prompt (installed + pinned + fill)  + user rider (relevant overflow)
            --> agent loop --> model --> vox_skill_use {id, file?} --> dispatch
                                              |                          |-- Rule of Two
                                              +-- sets active (session) -+-- allowed-tools(args)
                                                       |
                                   submit_task / spawn_agent (limit + body inherited)
```

Put session skill state and the allowed-tools matcher in the existing `skill_permissions.rs`; no new module or crate is needed. Do not build a new ranker (`skill_search_index.rs` is BM25), a new trust database (`vox_db::preferences`), or a new path sandbox (copy the canonicalise-and-prefix check in `workspace_path.rs:66-84`).

## Common pitfalls

- **Green test, broken product.** `ServerState::hermetic_stub` takes any registry; a test passing one registry to both sides can hide a split. Assert on the model's request body.
- **Home leakage.** Discovery reads `~/.claude/skills` etc. Tests must set `HOME` to a temp dir under `#[serial]`, and isolate the preferences database for trust.
- **Load order.** Plugin, external and builtin loading are three unordered spawned tasks. With "newest hash wins", precedence becomes random; make one ordered reload.
- **Trust versus `vox skill add`.** A non-global add writes to `<ws>/.vox/skills`, a project root, so an untrusted project would hide a skill the user just added (against success criterion 1). Recommended: a user-approved add records that directory as trusted.
- **Workspace is the home directory.** The project and user roots are then the same paths; classify as user.
- **Prefix cache.** Per-turn ranking inside the system prompt breaks it.
- **DB-backed registry.** With a state backend, external identities (`io.github.*`) need a reliability score to install (`skill_registry.rs` `install_bundle`). No caller attaching a backend to the MCP registry was found.

## Files the phase would change, and overlap

1041 column is [VERIFIED: `gh pr diff 1041 --name-only`]. 754 column is [ASSUMED] from its goal and requirements; it has no plans.

| File | Reqs | #1041 | 754 |
|---|---|---|---|
| `mcp/chat_tools/chat/agent_loop.rs` | 02,03,04 | **yes** | **yes** (offer external tools) |
| `mcp/chat_tools/chat/agent_loop/batch_and_eval_gate.rs` | 06 | **yes** | likely |
| `mcp/chat_tools/chat/agent_loop/context_and_memo.rs` | 03 | no (sibling files yes) | likely (untrusted marking, caps) |
| `mcp/chat_tools/chat/agent_loop/ast_slice_and_preflight.rs` | 03 | no | **yes** (tool selection) |
| `mcp/chat_tools/chat/message.rs` | 01,02,08 | **yes** | possible |
| `mcp/chat_tools/chat/message/try_agent_turn.rs` | 04 | **yes** | possible |
| `mcp/chat_tools/mod.rs`, `skill_catalog.rs` | 01,02 | no | no |
| `mcp/dispatch.rs` | 04,06 | **yes** | **yes** (MCP-01,03,10) |
| `mcp/profiles.rs` | Rule of Two | no | **yes** (MCP-03: ask on conflict) |
| `mcp/server_state.rs` | 01,04 | **yes** | **yes** (server lifecycle) |
| `mcp/skills_tools.rs`, `skill_permissions.rs` | 01,03,04,06 | **yes** | possible (`skill_permissions` for external names) |
| `mcp/skills_hydrate.rs` | 01,07 | no | no |
| `mcp/llm_bridge/tool_selection.rs` | 06 (args, mapping) | no | **yes** (`&'static` entries) |
| `mcp/input_schemas/mens_and_ops.rs` | 03 | no | no (input_schemas directory shared) |
| `mcp/autonomous_tool_dispatch.rs` | 05,06 | **yes** | likely |
| `orch/runtime.rs` | 05,06 | **yes** | no |
| `orch/monitor.rs`, `orch/orchestrator/core/mod.rs` | 01 (only if needed) | no | no |
| `mcp/permission_modes.rs` / `floor_gate.rs` / `orch/oversight/floor.rs` | 07 (human-only trust) | no | **yes** (MCP-03,05) |
| `crates/vox-orchestrator-d/src/daemon_steps/run.rs` | 01 | no | possible |
| `host/skill_registry.rs`, `skill_parser.rs`, `external_skills.rs` | 01,02,03,06 | no | no |
| `crates/vox-plugin-types/src/skill_manifest.rs` (struct literals in about 8 test files) | 06 | no | no |
| `crates/vox-cli-research/src/extras/ars/*`, `contracts/cli/command-registry.yaml` | 07 CLI | no (`chat.rs` only); the v136 worktree has **uncommitted** edits to `command-registry.yaml` | **yes** (MCP-06 CLI) |
| `contracts/operations/catalog.v1.yaml`, `contracts/mcp/tool-registry.canonical.yaml` | only if a new tool is added | no | **yes** |
| `crates/vox-orchestrator-mcp/tests/it/main.rs`, shared scripted-model helper | tests | no | **yes** |

**Sequencing.**
1. Before #1041 merges: `vox-plugin-host`, `vox-plugin-types`, `skills_hydrate.rs`, `chat_tools/mod.rs`.
2. After #1041: everything marked "yes" in that column.
3. With 754: one owner at a time for `dispatch.rs`, `profiles.rs`, `agent_loop.rs`, `server_state.rs`, catalog files. Decide both security changes together. Extract the scripted-model helpers from `tests/it/mcp_fixture_chat.rs` once, by whichever phase starts first.

**Other work that collides.**
- #1041 is open and red (fmt/clippy job and test shards 2 and 5 failed), and `vox-v136-live-harness` has uncommitted changes, so its contents may still move.
- The v13.1 branch `origin/feat/v13.1-axis-chat-ddd-isolation` is **not on main** and has no open PR. It adds a third active-skill design (task-local plus an `active_skill_id` argument) in `dispatch.rs`, `skills_tools.rs` and `agent_loop.rs`, and a `capability_lifecycle.rs`. SKILL-04 names Phase 748 as the interface owner, but that work has not landed.

## State of the art, dependencies, security

No new packages, so no package audit. External dependencies: none beyond the Rust toolchain; `cargo`, `cargo-nextest` and `~/dev/bin/run-watched` are present. Runtime state: not a rename phase.

| Threat | STRIDE | Control |
|---|---|---|
| Cloned repo injects instructions or `allowed-tools` | Tampering / Elevation | SKILL-07 trust gate, fail closed, human-only grant |
| `file` parameter escapes the skill folder | Information disclosure | Canonicalise, prefix check, reject absolute and `..` |
| Shell metacharacters slip past `Bash(git:*)` | Elevation | Deny metacharacters, check args at dispatch |
| Model widens its own limit (other skill, unload, subtask) | Elevation | Limits only accumulate; unload is user-only; server-side inheritance |
| Relaxing Rule of Two for skill tools | Elevation | User decision; only after SKILL-07 |

ASVS: V4 access control and V5 input validation apply; V2, V3, V6 do not.

## Validation Architecture

| Property | Value |
|---|---|
| Framework | `cargo nextest`; `wiremock` scripted model; integration binary `tests/it` |
| Harness to reuse | `crates/vox-orchestrator-mcp/tests/it/mcp_fixture_chat.rs` (`run_scripted_turn`, `completion`, `EnvGuard`, `test_state`) |
| Quick run | `~/dev/bin/run-watched -- cargo nextest run -p vox-orchestrator-mcp --test it skills_` |
| Per plan | `cargo check -p <touched crate>` plus that crate's new tests |
| Full suite | hosted CI only |

| Req | Behaviour | Type | Test (new, in `tests/it/skills_chat.rs` unless noted) |
|---|---|---|---|
| SKILL-01 | late add named; edit shown; bad load fails | chat turn | `skills_added_now_is_in_next_request`, `skills_edit_and_failure_are_visible` |
| SKILL-02 | installed survives the budget | chat turn | `skills_installed_always_offered_and_omissions_named` |
| SKILL-03 | use from schema, read a bundled file | chat turn, two tool calls | `skills_use_returns_full_text_and_file`; escape cases as unit tests |
| SKILL-04 | sessions independent, clear | two chat sessions | `skills_active_is_per_session` |
| SKILL-05 | task gets the body | task with `McpToolDispatcher` | `skills_background_task_receives_body` (same file or `autonomous_tool_dispatch_tests.rs`) |
| SKILL-06 | narrow, mapped, inherited | dispatch and task | `skills_allowed_tools_limit_holds`; parser cases in `host/skill_parser.rs` |
| SKILL-07 | untrusted hidden, then offered | chat turn | `skills_project_skill_needs_trust` |
| SKILL-08 | pin, disable, unload | three turns | `skills_pin_disable_unload` |
| Rule of Two | edit works after skill use | dispatch | `skills_use_then_edit_is_allowed` (only with option A or B) |

Record each test's failure on the base commit in the PR (rule for `[new]` items). Wave 0: create `skills_chat.rs`, add it to `tests/it/main.rs`, extract the scripted-model helpers.

## Assumptions log

| # | Claim | Risk if wrong |
|---|---|---|
| A1 | 754's file list | Unplanned conflicts |
| A2 | `vox_repo_query_file` cannot read a skill outside the cataloged repositories | The `file` parameter might be unnecessary |
| A3 | The Claude Code to Vox tool name map | Imported skills limited too much or too little |
| A4 | Test isolation for the preferences database works through environment variables | Trust tests touch real user data |

## Open questions (for the user or planner)

1. **Rule of Two for skill tools** (user): option A, B or C above. A recommended. Blocks SKILL-03 being useful and, on #1041, chat editing after a skill.
2. **Who owns active-skill scoping** (coordinator): #1041's per-turn scope, the unmerged v13.1 design, or this phase's session map. Recommended: 752 replaces both; tell the #1041 session now so it does not claim SKILL-01..03 or widen the design. Also tell it its background dispatch drops the skill limit.
3. **SKILL-08 "from chat"** (planner): existing chat params plus a session-clear field (recommended, no catalog edit) versus a typed `/skill` command or a new tool.
4. **Budget** (planner): keep 24 entries; installed and pinned are not counted against it.

## Sources

- Code and planning files in `~/dev/_wt/vox-v132-docs` (HIGH)
- `gh pr view/diff 1041`, vox-foundation/vox, read 2027-01-01 (HIGH, moving)
- https://agentskills.io/specification, https://code.claude.com/docs/en/skills (MEDIUM)

**Valid until:** #1041 or the v13.1 branch merges, or changes materially.
