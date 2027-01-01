# Phase 754: External MCP tools work in chat - Research

**Researched:** 2027-01-01
**Read at:** `origin/main` `08d08321c`, plus the diff of open PR #1041. Static reading only: no build, no test run.
**Domain:** MCP client, tool dispatch gating, chat agent loop (Rust), CLI and GUI server management
**Confidence:** HIGH on current code paths; MEDIUM on the recommended design (not executed)

<user_constraints>
## User Constraints

There is no `754-CONTEXT.md`. These come from the approved milestone files and the task.

### Locked Decisions
- **Approved security change (2026-12-30, by the user):** "a Rule-of-Two conflict on an external MCP call asks the user, where it was refused. It applies only to external MCP calls, no agent can answer the prompt, and the refusal stays for everything else." (`ROADMAP.md`, Phase 754; MCP-03)
- `VOX_EXTERNAL_MCP_SERVERS` keeps working (MCP-04).
- Existing 20-40 tool cap stays (MCP-02).
- A requirement is done only when a named test drives the production entry point. `[new]` items: the PR includes the test and its recorded failure against the commit before the change. All seven are `[new]`.
- v12.6 code is not ported unless a requirement needs it.

### Claude's Discretion
Design, file and test names, plan split.

### Deferred (out of scope)
- Persistent connections, connect/call time-outs and output caps as a feature, crash recovery (MCP-07), HTTP auth headers (MCP-08), protocol versions (MCP-09): Phase 755.
- OAuth, MCP resources and prompts, live tool-list refresh: Later.
- MCP roots, sampling, logging: out of scope.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Short text | Today | Where the work is |
|----|------------|-------|-------------------|
| MCP-01 | Server receives exactly the call; model receives result or error, also after a file read | No `tools/call` is ever sent | Gaps 1, 2, 3 |
| MCP-02 | Enabled external tools offered in chat, named by server, within cap; rest reachable by search | Not offered, not searchable | Gap 4 |
| MCP-03 | Every external call asks unless that server and tool were allowed; unknown gated; read-only label ignored; Rule-of-Two conflict asks | Not gated, conflict refused | Gap 5, allowlist section |
| MCP-04 | User and project `.mcp.json` with env expansion; env var keeps working | Env var only | Gap 6 |
| MCP-05 | Two-step approval; Vox records host and hashes; nothing starts or expands before | Nothing | Gap 7 |
| MCP-06 | Add, list, approve, remove from CLI and GUI, same state | Nothing | Gap 8 |
| MCP-10 | Callers cannot inject definitions; server text marked untrusted | Injectable | Gap 9 |
</phase_requirements>

## Summary

The outbound client already connects over stdio and HTTP, lists tools, checks a BLAKE3 pin and an egress allowlist. It stops there: nothing sends `tools/call`, nothing offers external tools to the model, and dispatch has no branch for an `mcp__` name. The work is mostly in five places: `external_mcp.rs` (call), `dispatch.rs` (route and gate), `floor_gate.rs` (ask, humans only), `agent_loop.rs` (offer), and a new config-plus-approval module.

Four things found in the code change the plan and are not named in the milestone files:
1. **External results are quarantined by default.** `mcp__*` output is replaced by an opaque `$q:` handle, so forwarding alone would not let the model read the result (MCP-01 fails).
2. **Server-chosen tool names feed the Rule-of-Two classifier.** A tool called `read_file` would count as all three risk axes by itself, so it could never be allowed permanently.
3. **The model can answer an external-call prompt today.** `vox_resolve_approval` only refuses agents for floored approvals.
4. **After an approved conflicting call, the "untrusted input" axis must still be recorded**, or a later built-in egress call would pass with private data and server text in context.

**Primary recommendation:** offer tools from a stored, user-approved snapshot (no process starts at chat time for file-configured servers), rewrite every indirect call to the canonical `mcp__<server>_<tool>` name before any gate, and gate that name in the one existing dispatch gate. Land call forwarding and gating in the same PR. No new crates.

## Architectural Responsibility Map

| Capability | Primary tier | Secondary | Rationale |
|---|---|---|---|
| Config loading, approval store | `vox-orchestrator-mcp` (daemon library) | `vox-db` preferences | CLI, daemon and chat must read one truth |
| Calling a server | `vox-orchestrator-mcp` (`external_mcp.rs`) | - | Client already lives here |
| Ask / refuse decision | `dispatch.rs` + `floor_gate.rs` | `profiles.rs` | Every caller goes through dispatch |
| Offering tools to the model | `agent_loop.rs` | `external_mcp.rs` registry | Static registry is `&'static`; runtime tools are appended as `LlmToolDef` |
| CLI management | `vox-cli` (`vox mcp ...`) | library call | `vox mcp` is already in every build |
| GUI management | `vox-gui` UI + daemon `orch.*` methods | - | Not reachable as an MCP tool, so the model cannot approve |

## Current code paths

Paths are under `crates/vox-orchestrator-mcp/src/` unless shown otherwise.

| What | Where |
|---|---|
| Server config struct (`name`, `command`, `args`, `url`, `tools_blake3`, `allow_unpinned`, `egress_allowlist`, `env`) | `external_mcp.rs:10-36`; validate `:41` |
| Egress gate and privacy ledger | `external_mcp.rs:86-128` |
| Connect (stdio: `env_clear` + `PATH` + config env) | `external_mcp.rs:131-175` |
| Connect, list, close, verify pin (unpinned fails closed unless `allow_unpinned`) | `external_mcp.rs:178-188`, `:237`, `:537-562` |
| Env parsing, per-server listing, `mcp__<seg>_<tool>` naming | `external_mcp.rs:193-234` |
| Lazy registry: group, list, resolve a call | `external_mcp.rs:311-465` |
| `@latest` refusal | `external_mcp.rs:565` |
| `vox_list_mcp_servers` (discovery, `prefixed_tools`, `refresh`) | `t3_wave3_tools.rs:1775-1849` |
| `vox_list_mcp_tools` | `t3_wave3_tools.rs:1852-1863` |
| `vox_call_mcp_lazy` (resolves only, returns the name) | `t3_wave3_tools.rs:1866-1893` |
| Rule-of-Two classifier and session store | `profiles.rs:142-280`, `:305-330` |
| Rule-of-Two refusal in dispatch | `dispatch.rs:147-160` |
| Approval gate, 300 s wait | `dispatch.rs:315-435` |
| Gate plan | `floor_gate.rs:132-186` |
| Who may resolve an approval | `floor_gate.rs:25-65` |
| Risk table; unknown = not gated | `permission_modes.rs:137-147` |
| Allowlist keyed `{repo_id}.{tool}` | `approval_allowlist.rs:16-56` |
| Default quarantine of `mcp__*` output | `quarantine.rs:458-468`, `:485-511`, `:536-557` |
| Unknown tool name passes the profile guard only under `dev` | `profiles.rs:33` (`guard_tool`) |
| Dispatch table end: unknown name is an error | `dispatch.rs`, end of `handle_tool_call_inner` |
| Chat tool selection (lanes `ai`, `app`; cap 20) | `chat_tools/chat/agent_loop.rs:276-393`; `llm_bridge/tool_selection.rs:39`, `:233-235` |
| Tool search covers `TOOL_REGISTRY` only | `tool_search.rs:28-45`, `:147-165` |
| GUI resolves approvals through `orch.tool_call` without `agent_origin`; daemon spawned with `VOX_MCP_CALLER_ROLE=human` | `daemon_extra.rs:215-255`; `crates/vox-gui/src/commands/daemon.rs:355` |
| Harness: fixture servers + scripted chat turn; asserts discovery only | `crates/vox-orchestrator-mcp/tests/it/mcp_fixture_chat.rs:35` (`DISCOVERY_ONLY`) |

Verbatim definitions the plans depend on [VERIFIED: in-repo, read this session]:

- `external_mcp.rs:193`: `pub const EXTERNAL_MCP_SERVERS_ENV: &str = "VOX_EXTERNAL_MCP_SERVERS";`
- `external_mcp.rs:219-220`: `name: format!("mcp__{seg}_{}", t.name),` where `seg` maps every non-alphanumeric, non-`-` character to `-`.
- `profiles.rs:149`: `let is_external_mcp = lower.starts_with("mcp__");` and `is_external_mcp` sets both `untrusted_external_input` (`:198`) and `external_egress_or_state_mutation` (`:243`). `private_workspace_or_clavis_access` (`:214-228`) is true if the name contains `"secret"`, `"clavis"`, `"repo_"`, `"file"`, `"read_"`, `"memory"`, `"db_"`, `"codex"`, `"git_"`, `"terminal"`, `"workspace"`, `"config"` or `"cookies"`.
- `quarantine.rs:460`: `t.starts_with("mcp__")` inside `is_untrusted_source_tool`; `:476`: `_ => Some(false),` (quarantine on by default).
- `floor_gate.rs:48-51`: `let floored = info.summary.starts_with("[floor:") || info.floor_category.is_some() || info.credential_prompt == Some(true) || vox_orchestrator::oversight::floor::name_is_floored(&info.tool);`
- `approval_allowlist.rs:19`: `format!("{repo_id}.{tool}")`
- `dispatch.rs:420-424`: `ApprovalOutcome::Approved | vox_orchestrator::ApprovalOutcome::Modified` both execute.

## How configured servers start today

- Nothing starts at boot. `lazy_mcp_registry` begins empty (`server_state.rs:586`, `:723`, `:1096`). [VERIFIED: rg]
- The only production start is `vox_list_mcp_servers` -> `refresh_lazy_registry_from_config` -> `list_configured_tools` -> `connect`. It runs when the registry is empty, or always with `refresh: true`.
- Each listing spawns the stdio process, lists, and closes. No connection is kept.
- No prompt: `vox_list_mcp_servers` has `side_effect_class: network` (`contracts/mcp/tool-registry.canonical.yaml:1707-1713`) and is not in the risk table. Any caller (model, stdio client, HTTP gateway) can start every configured server.
- Source is the env var only. No `.mcp.json` is read anywhere in `crates/`.
- Its own Rule-of-Two effect: {untrusted, egress}, so it is refused after a workspace read (`profiles.rs:520-545`).

## What is missing

1. **Send the call (MCP-01).** Add `call_tool(config, tool, args)` next to `connect_and_list_tools`: connect, `list_all_tools`, `verify_server_pin`, `peer().call_tool(...)`, close. The fixture test already uses the rmcp call API (`mcp_fixture_chat.rs:92-105`). In `handle_tool_call_inner`, add an `if name.starts_with("mcp__")` branch (not a second `match name {`: a CI guard searches for the first one, see the comment in that function). A result with `isError` must reach the model as an error.
2. **Indirect calls.** At the top of `dispatch_tool_call`, before `guard_tool`, rewrite `vox_call_mcp_lazy{mcp_name, tool_name, arguments}` into name `mcp__x_y` + arguments. Then profile guard, Rule of Two, gate, allowlist and capture all see the real server and tool. Without the rewrite one wrapper name covers every server (the trap named in the ROADMAP).
3. **Let the model read the result (MCP-01 + MCP-10).** See Pitfall 1 and Open Question 1. Recommended: for an approved external call, skip the default quarantine and return the text inside an envelope that says it is untrusted output of server X. Keep quarantine when the caller passes `__quarantine_schema`, or `VOX_CAMEL_QUARANTINE=1`.
4. **Offer the tools (MCP-02).** In `agent_loop.rs` after `tool_defs` is built (`:387-393`), append `LlmToolDef`s from the external registry: sort by name or by turn relevance, fill only up to 40 total (static selection is about 20, so nothing built-in is evicted). Filter with `guard_tool` and `check_skill_tool_permission`; offer none in `plan` mode. When some do not fit: make `vox_tool_search` also return external matches and pin `vox_tool_search` + `vox_call_mcp_lazy`. Skip names that are not `[A-Za-z0-9_-]` or are longer than 64, and report why.
5. **Ask (MCP-03).** In the one gate:
   - `floor_gate::plan_gate_for_dispatch`: `mcp__*` => `gated = true`, `mode_auto_approved = false` (also under `accept_all`), `allowlist_eligible = true`. A server's `readOnlyHint` is never read.
   - `dispatch.rs:152`: for `mcp__*`, do not call `enforce_session_rule_of_two`. Use a non-mutating check: `conflict = (session axes + {untrusted, egress}).count >= 3`. Conflict => `allowlist_eligible = false` (always ask). After approval (or allowlist), before executing, record **only** `untrusted_external_input` in the session.
   - External axes must not depend on the server-chosen name: {untrusted, egress}, private = false.
   - Only `Approved` executes an external call; `Modified` is a refusal.
   - `refuse_agent_floor_resolution`: add `|| info.tool.starts_with("mcp__")`.
   - Summary shown to the user: server, tool, arguments, and "also: private data is in this session" on a conflict.
6. **Config files (MCP-04).** `dot_vox_user_dir()/mcp.json` (`~/.vox/mcp.json`, honours `VOX_HOME`) and `<workspace root>/.mcp.json`, shape `{"mcpServers": {name: {type?, command, args, env, url, headers}}}` with `${VAR}` and `${VAR:-default}` in `command`, `args`, `env`, `url`, `headers` [CITED: code.claude.com/docs/en/mcp]. Precedence env var > project > user. Reject two names that sanitise to the same segment. An unset variable with no default fails that server with a reason. `headers` and `sse` are reported as not yet supported (755), never silently dropped. Map into `ExternalMcpServer`; do not add a second config type.
7. **Approval (MCP-05).** Store in `vox_db::preferences` (registry such as `mcp_server_approval`, same mechanism as the allowlist), keyed by repo, scope, name.
   - Step 1 shows the **unexpanded** command/args/env names or URL and which variables will be expanded. On yes: expand, record the URL host into `egress_allowlist`, start, list.
   - Step 2 shows tool names and descriptions. On yes: store the config fingerprint, the tool definitions and their `compute_mcp_tools_list_blake3` (this fills `tools_blake3`, so the existing pin check does the "changed tool" half).
   - Fingerprint = `vox_crypto::secure_hash` of the unexpanded entry. Mismatch => not approved, ask again.
   - Chat offers tools from the stored snapshot, so a file server starts only when one of its calls is approved. Step 2 must pass the hash the user saw, so the list cannot change between show and accept.
   - DB unavailable => not approved.
8. **CLI and GUI (MCP-06).** `Mcp` in `crates/vox-cli/src/lib.rs:508` is a leaf command; add optional subcommands `add | list | approve | remove` so bare `vox mcp` still serves (release smoke runs `vox mcp` handshakes, `commands/ci/release_smoke.rs:84-85`). Register them in `contracts/cli/command-registry.yaml` (entry at `:9566-9576`). GUI: daemon methods in `daemon_extra.rs` (names in `vox-foundation/src/protocol.rs`), a panel in `SkillsPlugins`, Playwright spec. Both call one library function `server_status()` returning: source file, approved / pending / changed / invalid (with reason), tool count.
9. **No injection, untrusted text (MCP-10).** Delete `prefixed_tools` and `refresh` from `handle_list_mcp_servers`, its schema (`input_schemas/browser_and_gui.rs:166-167`), the registry description (`tool-registry.canonical.yaml:1708`) and regenerate the operations catalog (`contracts/operations/catalog.v1.yaml` near `:25645`). No other production or test caller passes `prefixed_tools`. [VERIFIED: rg] Also make this tool read approved snapshots and env servers only, never start an unapproved file server. Prefix every external description with an "untrusted, from server X" marker and cap its length.

## The per-server approval allowlist problem

- The key is `{repo_id}.{tool}`. A shared wrapper name (`vox_call_mcp_lazy`) would allow every tool on every server.
- Even with `mcp__server_tool` names the entry survives a redefinition: change the command behind `github`, and "always allow" still applies.
- `allowlist_eligible` is false for any tool outside the risk table (`permission_modes.rs:226-231`), so external tools cannot be allowlisted at all today.
- Fix: for `mcp__*` the key's tool part is `mcp__server_tool@<hash of (config fingerprint, that tool's definition)>`, computed by one helper used by both the dispatch check and the `vox_add_approval_allowlist_entry` handler (`dispatch_domains/tasks_core.rs:238`). Callers and the GUI keep passing the plain name.
- `vox_add_approval_allowlist_entry` is floored (`POLICY_GRANT_TOOLS`, `vox-orchestrator/src/oversight/floor.rs:73-77`), so an agent cannot grant itself an entry. Keep it so. The GUI "Always allow" therefore raises a second, human prompt, as today.
- `list_for_repo` returns the stored keys; strip the `@hash` for display.
- Two server names that sanitise alike (`a_b`, `a.b`, `a-b`) would share entries: reject at load.

## Architecture Patterns

```
~/.vox/mcp.json, .mcp.json, VOX_EXTERNAL_MCP_SERVERS
        |
        v
  config loader ---> approval store (vox-db preferences) <--- CLI `vox mcp approve` / GUI (orch.*)
        |                   |  approved: fingerprint, host, tool snapshot
        |  env servers:     |
        |  list once        v
        +----------> external tool registry ----> agent_loop: append LlmToolDefs (<= 40) / tool search
                                                        |
                                                   model calls mcp__s_t  (or wrapper -> rewritten)
                                                        v
        dispatch: profile guard -> Rule-of-Two check (ask, not refuse) -> gate -> human prompt
                                                        | approved            \-> refused: nothing sent
                                                        v
                         record "untrusted" axis -> connect + verify pin + tools/call -> mark untrusted -> model
```

No new crate, no new struct for configs, no connection pool (755), no startup discovery for file servers.

### Suggested plan split
1. Call forwarding + gating + result delivery + removal of injection (MCP-01, MCP-03, MCP-10), env-var servers only. Must be one PR: forwarding without the gate would send unapproved calls.
2. Offering and search (MCP-02).
3. Config files and approval store (MCP-04, MCP-05).
4. CLI, then GUI (MCP-06).

## Don't Hand-Roll

| Problem | Use instead |
|---|---|
| MCP client, transports | `rmcp` (already used in `connect`) |
| Change detection on tool lists | `compute_mcp_tools_list_blake3` / `verify_server_pin` |
| Host restriction | `check_egress` + `egress_allowlist` |
| Prompt, wait, audit | `state.pending_approvals` + the existing gate (writes `hitl_approvals` and the op log) |
| Persistence | `vox_db::preferences` |
| Hashing | `vox-crypto` (direct `blake3`/`sha2` imports are banned by AGENTS.md) |
| Secrets in config | No new secret env reads beyond `${VAR}` expansion; secrets through `vox_secrets` is Phase 755 |

## Common Pitfalls

1. **Quarantine hides the result.** `mcp__*` output becomes `{"quarantined": true, ..., "value": {"result": "$q:..."}}` (`quarantine.rs:356-377`, `:546-556`). A test that only checks "the server received the call" passes while the model sees a handle. Assert the fixture's echoed text is in the second model request.
2. **Names decide risk.** `mcp__fs_read_file` counts as three axes alone. Classify external tools independently of the name.
3. **Lost taint after an approved conflict.** Recording nothing (the floored-tool precedent) lets a later `vox_a2a_send` through. Recording all axes locks the whole session (any next tool has count >= 3). Record untrusted only.
4. **Expected behaviour to document:** read file -> external call asks -> approve -> any later built-in egress or write in that session is refused. This is "everything else stays refused". A session with no `session_id` shares one bucket named `"server"` (`dispatch.rs:146`).
5. **180 s chat ceiling includes the prompt wait.** `vox_chat_message` times out at 180 s (`dispatch_timeout.rs:93`), the approval wait is 300 s. A slow answer aborts the turn and may leave a stale pending entry. Same for built-in gated tools today; note it, and drop the pending entry when the future is dropped if cheap.
6. **Hung server at turn start.** Env-var servers are discovered on first use and `connect` has no time limit (755). Wrap discovery in a short `tokio::time::timeout` or a hung server blocks every chat turn.
7. **`env_clear` removes `HOME`.** Many `npx`/`uvx` servers need it. Add `HOME` (and the Windows equivalents) next to `PATH`. [ASSUMED]
8. **`@latest` is refused** (`reject_unpinned_latest_args`). Many published `.mcp.json` examples use it; show the reason in `list`.
9. **Provider name limit.** `is_wire_safe_name` allows 128 characters; some providers allow 64. [ASSUMED]
10. **Approval from a shell.** On main, `vox approvals approve` run by an agent's shell tool resolves a prompt. PR #1041 changes resolution to "authenticated human" but marks non-`agent_origin` daemon calls as human. Same residual as floored approvals; record it in the threat model.
11. **`DISCOVERY_ONLY`** in the fixture test must be replaced, and the three existing chat tests will see discovery from the new turn-start path.
12. **Kernel lead hub** strips only built-in edit tools (`subagent_dispatch.rs:224`), so an external write tool stays offered there. The prompt still applies.

## Code Examples

The gate change, sketched (not compiled):

```rust
// dispatch.rs, replacing the refusal for external names only
let external = name_canonical.starts_with("mcp__");
let conflict = external && crate::profiles::external_call_conflicts(state, &r2_session);
if !external && !crate::profiles::rule_of_two_human_confirmed(name_canonical) {
    // existing refusal, unchanged
}
// after plan_gate_for_dispatch:
//   if external  { gated = true; mode_auto_approved = false; allowlist_eligible = true }
//   if conflict  { allowlist_eligible = false }
// after approval or allowlist hit:
//   if external  { record_untrusted_input(state, &r2_session) }
```

`external_call_conflicts` and `record_untrusted_input` are new names, not existing functions.

## Files the phase would change, and overlaps

PR #1041 column: `gh pr diff 1041 --name-only` (open, mergeable, CI failing on 2027-01-01). Phase 752 column: `../752-skills-reach-the-model/752-RESEARCH.md` (written in parallel on 2027-01-01, not yet planned, may change). Paths are under `crates/vox-orchestrator-mcp/src/` unless shown.

| File | 754 change | #1041 | 752 |
|---|---|---|---|
| `dispatch.rs` | wrapper rewrite, RoT, `mcp__` branch | **YES** (active-skill lookup ~`:290`) | **YES** (per-session active skill, allowed-tools args) |
| `chat_tools/chat/agent_loop.rs` | append external tools | **YES** (pins, skill hint, flight recorder) | **YES** |
| `profiles.rs` | external conflict check, record untrusted | no | **YES** (stop counting skill tools as untrusted) |
| `floor_gate.rs` | external gate, human-only | **YES** (rewrites the condition in `refuse_agent_floor_resolution` ~`:30`) | possible (human-only trust grant) |
| `daemon_extra.rs` | `orch.mcp_*` methods | **YES** (`with_human_remote_operator`) | no |
| `server_state.rs` | only if the external cache needs a field; avoid | **YES** | **YES** (one skill registry) |
| `docs/src/api/vox-orchestrator-mcp.generated.md` | generated | **YES** | **YES** |
| `crates/vox-gui/ui/src/transport.ts` | GUI calls | **YES** | possible (SKILL-08) |
| `crates/vox-gui/ui/src/components/surfaces/Approvals/*` | only if server/tool gets special display | **YES** | no |
| `crates/vox-gui/ui/e2e/lib/tauriMockRich.ts` | mock for the new panel | no (open PR **#1042** edits it) | no |
| `crates/vox-gui/ui/src/components/surfaces/SkillsPlugins/*` | MCP server panel | no | possible (SKILL-02, SKILL-08) |
| `contracts/cli/command-registry.yaml` | `vox mcp` subcommands | no, but the v136 worktree has uncommitted edits [per 752 research] | **YES** (`vox skill trust`) |
| `crates/vox-cli-research/*` | none | `chat.rs` only | **YES** (skill CLI) |
| `contracts/mcp/tool-registry.canonical.yaml`, `contracts/operations/catalog.v1.yaml` | drop `prefixed_tools` text, regenerate | no | only if a new tool |
| `input_schemas/browser_and_gui.rs` | drop two params | no | no (752 edits `mens_and_ops.rs`) |
| `tests/it/mcp_fixture_chat.rs`, `tests/it/main.rs`, `tests/fixtures/` | new tests, shared scripted-model helper | no | **YES** (extract the helpers once, by whichever starts first) |
| `skill_permissions.rs` | none planned; an active skill narrows `mcp__` names | **YES** | **YES** (SKILL-06 name map; Claude uses `mcp__server__tool`, Vox `mcp__server_tool`) |
| `external_mcp.rs`, new `mcp_config.rs`, `lib.rs` | call, config, approval | no | no |
| `quarantine.rs`, `approval_allowlist.rs` call sites, `t3_wave3_tools.rs`, `tool_search.rs`, `dispatch_domains/tasks_core.rs`, `permission_modes.rs` | gating, result, search | no | no |
| `crates/vox-cli/src/lib.rs`, `commands/mcp.rs`, `crates/vox-foundation/src/protocol.rs` | CLI, method names | no | no |

Sequencing:
- `STATE.md` already says 752 and 754 execution waits for #1041.
- Between 752 and 754: one owner at a time for `dispatch.rs`, `profiles.rs`, `agent_loop.rs`, `server_state.rs`, the contracts and the fixture harness. The new modules, CLI and GUI can run in parallel.
- Take both Rule-of-Two decisions (752 skill tools; 754 Open Questions 1 and 2) to the user together.
- The unmerged branch `feat/v13.1-axis-chat-ddd-isolation` also edits `dispatch.rs` and `agent_loop.rs` [per 752 research].
- The 751 context said `chat_tools/**` belonged to v13.1 Phase 746 and was not to be edited; MCP-02 cannot be done without `agent_loop.rs`, so confirm that hold has lapsed.

## Project Constraints (from AGENTS.md / CLAUDE.md)

- Test-first: every new `pub fn` in `crates/*/src/**` needs an adjacent test.
- Local checks only for touched crates; no `--workspace`, no full UI Vitest. Wrap long commands in `~/dev/bin/run-watched`. The 751 context adds: one build at a time (the machine panicked under build load).
- Hashing via `vox-crypto`; secrets via `vox_secrets`; LLM calls via `vox_actor_runtime::llm`.
- New crate edges or baseline edits need user authorisation. None are needed here: CLI and GUI already depend on `vox-orchestrator-mcp` (`crates/vox-gui/Cargo.toml:24`, `crates/vox-cli/Cargo.toml:195`).
- Never hand-edit generated files. Update `where-things-live.md` for the new config module.
- Substantial GUI change needs a Playwright spec and `typecheck`.
- `docs/src` pages need frontmatter. Documented commands must parse (the 751-04 check).

## Environment Availability

| Dependency | Available | Version |
|---|---|---|
| cargo-nextest | yes | 0.9.143 |
| Node | yes | 26.15.1 |
| pnpm | yes | 12.31.0 |

No external service or new package. Fixture servers are in the repo (stdio binary, `wiremock` HTTP). Package legitimacy audit: not applicable.

## Validation Architecture

### Test framework
| Property | Value |
|---|---|
| Framework | cargo nextest (Rust); Vitest and Playwright (GUI) |
| Harness | `crates/vox-orchestrator-mcp/tests/it/mcp_fixture_chat.rs`: `run_scripted_turn` drives `chat_message` with a scripted model |
| Quick run | `cargo nextest run -p vox-orchestrator-mcp -E 'test(/mcp_/)'` |
| Per wave | `cargo nextest run -p vox-orchestrator-mcp` and `-p vox-cli`; `pnpm --dir crates/vox-gui/ui typecheck` |
| Phase gate | Hosted CI green |

### Harness changes needed first
- `run_scripted_turn` takes a list of scripted tool calls with arguments (today one call, `"{}"`).
- A helper that polls `state.pending_approvals.list()` and resolves, running beside the turn (pattern: `floor_gate.rs` `tracer_config_set_parks_under_accept_all`). The prompt must be answered well inside 180 s.
- Isolate the approval DB per test (`VOX_DATA_DIR` temp dir in `EnvGuard`); `tests/common` isolates `VOX_HOME` only.
- Fixture: a second tool, an option to return `isError`, a variant whose tool list changes, a tool annotated `readOnlyHint`, and one named `read_file`.
- A spawn marker (the stdio log file existing) to prove "no process started".

### Requirement to test map (names proposed; none exist yet)
| Req | Behaviour | Test |
|---|---|---|
| MCP-01 | Workspace read, then `echo`; server records exactly that `tools/call`; echoed text is in the next model request; stdio and HTTP | `mcp_chat_call_after_file_read_reaches_server_and_model` |
| MCP-01 | Server error reaches the model as error | `mcp_chat_call_error_reaches_model` |
| MCP-02 | First model request lists `mcp__fixture_echo`; total <= 40; with 60 fixture tools the overflow is found by `vox_tool_search` and callable through the wrapper | `mcp_chat_offers_external_tools_within_cap` |
| MCP-03 | Reject -> no `tools/call` | `mcp_rejected_prompt_sends_nothing` |
| MCP-03 | `accept_all` still asks; `readOnlyHint` still asks | `mcp_call_asks_under_accept_all` |
| MCP-03 | Allow `s.a`: `s.b` and `t.a` still ask; redefined server asks again; wrapper name cannot be allowlisted for all | `mcp_allowlist_is_per_server_tool_and_definition` |
| MCP-03 | Conflict asks even when allowlisted; then `vox_a2a_send` is refused; a built-in conflict is still refused | `mcp_rule_of_two_conflict_asks_and_taints_session` |
| MCP-03 | Agent-origin, untrusted stdio client and `agent_origin` daemon resolve are all refused; `Modified` does not execute | `mcp_prompt_cannot_be_answered_by_agent` |
| MCP-04 | User + project files, both expansion forms, precedence, name collision, env var still works | `mcp_config_files_expand_and_merge` |
| MCP-05 | Unapproved project file: no spawn, no request, no expansion; changed command and changed tool ask again | `mcp_unapproved_project_server_never_starts` |
| MCP-06 | `vox mcp add/list/approve/remove` on the built binary; daemon method returns the same state | `crates/vox-cli` integration test + `daemon_extra` test |
| MCP-06 | GUI panel shows and changes that state | Playwright `crates/vox-gui/ui/e2e/mcp-servers.spec.ts` |
| MCP-10 | `prefixed_tools` is rejected or ignored and the registry is unchanged; description and result carry the untrusted marker | `mcp_caller_cannot_inject_tools` |

Record each test failing on the base commit (milestone rule). For refusal tests, which pass trivially today because nothing is ever sent, pair each with the approve path, or break the gate and watch it fail.

### Sampling
Per task: `cargo check -p <crate>` and the new test only. Per wave: the touched crates' tests. Phase: hosted CI.

## Security Domain

| ASVS | Applies | Control |
|---|---|---|
| V2/V3 Authentication, session | Server auth is 755 | - |
| V4 Access control | yes | Dispatch gate, human-only resolution, per-definition allowlist |
| V5 Input validation | yes | Config parse, wire-safe names, capped descriptions and results, JSON-object args |
| V6 Cryptography | yes | `vox-crypto` |
| V12/V14 Config, files | yes | Project file inert until approved; expansion only after approval |

| Threat | STRIDE | Mitigation |
|---|---|---|
| Cloned repo runs a command via `.mcp.json` | Elevation | Two-step approval, fingerprint |
| Project file steals `${API_KEY}` | Disclosure | No expansion before approval; prompt lists variable names |
| Tool poisoning / definition rug pull | Tampering | Pin snapshot, re-ask on change [CITED: OWASP MCP Security Cheat Sheet, via search summary] |
| Injected instructions in results | Tampering | Untrusted marker, Rule-of-Two taint, prompt per call |
| Model approves its own call | Elevation | `mcp__` added to agent refusal |
| Caller replaces tool definitions | Spoofing | Remove `prefixed_tools` |
| HTTP redirect off the allowlisted host | Disclosure | Check whether the rmcp HTTP client follows redirects [ASSUMED risk] |

## Assumptions Log

| # | Claim | Risk if wrong |
|---|---|---|
| A1 | CLI and daemon can both open the preferences DB while the daemon runs | Approve fails while the GUI is open; route CLI through the daemon |
| A2 | `HOME` is safe and needed in the stdio child env | Servers fail to start, or a narrower env was intended |
| A3 | Some providers limit tool names to 64 characters | Harmless over-filtering |
| A4 | Approved tool descriptions do not set the untrusted axis; only call results do | Setting it at offer time would refuse normal egress whenever any server is configured |
| A5 | `VOX_EXTERNAL_MCP_SERVERS` counts as already approved by the operator (pin rules unchanged, calls still ask) | If not, env users must approve too |
| A6 | User-level file servers need the same two-step approval (`vox mcp add` can run it immediately) | Extra step for the user's own entries |
| A7 | Phase 752 file overlaps (from its research, not from plans) | Re-check when 752 plans exist |

## Open Questions

1. **May the model read external results?** Default quarantine hands it an opaque handle; MCP-01 says it receives the result and MCP-10 says the text is marked untrusted. Recommendation: deliver marked text for approved external calls, keep quarantine as an opt-in. This loosens an existing default that the user's approved change does not name, so **ask the user before planning locks it**.
2. **Which risk axes does an external call carry?** Recommendation: {untrusted, egress}, ignoring the tool name; record only untrusted afterwards. Confirm with the user together with question 1.
3. **Non-interactive `vox mcp approve`?** Recommendation: interactive confirmation, plus `--hash <shown digest>` for scripts and the release-binary test. An agent with an auto-approved shell could use it; without it MCP-06 is hard to test on the binary.
4. **Non-`dev` profiles** refuse non-registry names (`guard_tool`). Recommendation: leave it; external tools are offered only where dispatch would allow them.

## Sources

- Repository files at `08d08321c`, cited above (HIGH).
- `gh pr diff 1041` and `gh pr diff 1042 --name-only` (HIGH, at 2027-01-01; both may move).
- [Claude Code MCP docs](https://code.claude.com/docs/en/mcp): `.mcp.json` shape, expansion, project approval (MEDIUM; first 100,000 characters read).
- [OWASP MCP Security Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/MCP_Security_Cheat_Sheet): pin and re-approve (LOW; search summary only).

**Valid until:** PR #1041 merges (re-check line numbers), or 2027-01-31.
