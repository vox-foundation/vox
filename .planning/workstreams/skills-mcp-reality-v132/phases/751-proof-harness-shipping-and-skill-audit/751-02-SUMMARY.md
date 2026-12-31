---
phase: 751-proof-harness-shipping-and-skill-audit
plan: "02"
subsystem: mcp
tags: [mcp, test-harness, rule-of-two, proof]
status: complete
requires: []
provides:
  - "stdio fixture binary vox-mcp-fixture-server and wiremock HTTP fixture, driven by a real chat turn"
  - "vox_list_mcp_servers is callable again (classed network, was writes_files)"
affects: [751 PROOF-01, 754, 755]
key-files:
  created:
    - crates/vox-orchestrator-mcp/tests/fixtures/mcp_fixture_replies.rs
    - crates/vox-orchestrator-mcp/tests/fixtures/mcp_fixture_server.rs
    - crates/vox-orchestrator-mcp/tests/it/mcp_fixture_chat.rs
  modified:
    - crates/vox-orchestrator-mcp/Cargo.toml
    - crates/vox-orchestrator-mcp/tests/it/main.rs
    - crates/vox-orchestrator-mcp/src/profiles.rs (tests only)
    - contracts/operations/catalog.v1.yaml
  generated:
    - contracts/mcp/tool-registry.canonical.yaml
    - contracts/capability/capability-registry.yaml
    - contracts/capability/model-manifest.generated.json
    - contracts/capabilities/capability-index.v1.json
    - crates/vox-gui/ui/src/generated/capabilityIndex.generated.ts
decisions:
  - "User chose option A (2026-12-30): class vox_list_mcp_servers as network; the Rule of Two gate is unchanged"
requirements-completed: [PROOF-01]
actuals:
  tokens: 5138     # chars/4 over added lines of origin base..HEAD
  tasks: 3
  commits: 3
commits: 3
plan_head_before: 40569de85c11008c57adf5aac5fd0997a54fd12c   # base after the rebase
plan_head_after: 7d33640ac477ec7145ff8ecfa5813c1d3a384ef6
duration: ~2 h, mostly builds and waiting on load and the build lock
completed: 2026-12-30
---

# Phase 751 Plan 02: fixture MCP servers driven by a real chat turn

One real chat turn now reaches a fixture MCP server over stdio and over HTTP, and the server's own
record shows exactly `initialize`, `notifications/initialized`, `tools/list`, with no `tools/call`.
It needed one fix first: `vox_list_mcp_servers` was classed so that dispatch refused every call, so
Vox never contacted any configured external MCP server.

## The blocker and the decision

Before the fix the model got:

```
{"success":false,"error":"Meta Rule of Two violation: invoking 'vox_list_mcp_servers' activates all 3 risk axes simultaneously (untrusted_external_input=true, private_workspace_or_clavis_access=true, external_egress_or_state_mutation=true)."}
```

`product_lane: interop` set "untrusted input"; `side_effect_class: writes_files` set both "private
access" and "egress or mutation".

The user's decision, in their words: **"Correct the label. Change it to network with a test, then
finish plan 02; the safety check stays."**

Only the line in `contracts/operations/catalog.v1.yaml` was edited by hand. The classifier and gate
are unchanged. `vox_list_mcp_tools`, `vox_call_mcp_lazy` and every other tool are untouched.

## Commits

| Commit | What |
|---|---|
| `90b0d2ae6` | Fixture binary, shared reply function, HTTP fixture, recorder test |
| `61ee1c24b` | The label fix, its test and the generated files |
| `7d33640ac` | The three chat-turn tests, assertions unchanged from when they were red |

## Test results

Label test, red before the fix (base 6843c7f3e plus the recorder commit, rebased while queued):

```
FAIL profiles::tests::listing_mcp_servers_is_two_axes_and_stays_apart_from_private_access
  left: SessionRiskAxes { untrusted_external_input: true, private_workspace_or_clavis_access: true, external_egress_or_state_mutation: true }
 right: SessionRiskAxes { untrusted_external_input: true, private_workspace_or_clavis_access: false, external_egress_or_state_mutation: true }
Summary [   0.097s] 1 test run: 0 passed, 1 failed, 1447 skipped
```

Green after it (`mcp_fixture`, `profiles::`, `rule_of_two`, `redteam` in the lib and `it` targets):

```
Summary [  13.326s] 26 tests run: 26 passed, 1544 skipped
```

Final rerun on the committed tree (`mcp_fixture` and `profiles::`):

```
Summary [   4.869s] 17 tests run: 17 passed, 1553 skipped
```

`cargo nextest run -p vox-mcp-registry`: `85 tests run: 85 passed, 0 skipped`.
`cargo clippy -p vox-orchestrator-mcp --tests -- -D warnings`: exit 0, `Finished ... in 7m 02s`.
`operations-verify OK (1521 catalog rows)`, `capability-sync OK`, `capability-index` OK,
`command-sync OK`.

### Deliberate breaks (each run once, then undone, none committed)

Break 1, `tools/list` removed from `DISCOVERY_ONLY` (base 7d33640ac):

```
FAIL mcp_fixture_chat_turn_reaches_http_server
FAIL mcp_fixture_chat_turn_reaches_stdio_server
FAIL mcp_fixture_one_dead_server_does_not_hide_the_other
  left: ["initialize", "notifications/initialized", "tools/list"]
 right: ["initialize", "notifications/initialized"]
Summary [   1.408s] 4 tests run: 1 passed, 3 failed, 118 skipped
```

Break 2, the stdio turn run with no server configured (base 7d33640ac):

```
FAIL mcp_fixture_chat_turn_reaches_stdio_server
  tool result given to the model: {"success":true,"data":{"mcps":[]}, ...
  left: []
 right: ["initialize", "notifications/initialized", "tools/list"]
Summary [   0.777s] 1 test run: 0 passed, 1 failed, 121 skipped
```

Break 3, the fixture binary skips its log write (base 6843c7f3e, against the recorder test):

```
FAIL mcp_fixture_recorder_sees_tools_call
  left: []
 right: ["initialize", "notifications/initialized", "tools/call"]
Summary [   0.376s] 1 test run: 0 passed, 1 failed, 122 skipped
```

## What else reads the changed class

| Reader | Effect for this tool |
|---|---|
| Rule of Two (`profiles.rs`) | Private-access axis removed. Intended |
| **Turn checkpoint (`batch_and_eval_gate.rs` `begin_turn_checkpoint`)** | **Changed: no file snapshot around this call any more. If a configured stdio server writes files while being listed, chat rewind will not restore them** |
| Quarantine sink check (`quarantine.rs`) | Still a sink, through the egress axis |
| Read memo, HTTP read role | Use `http_read_role_eligible` (false): no change |
| Tool selection | Looks only for `read_only`: no change |
| Permission modes, safety floor | Tool not listed in either: no change |
| Registry build rules | `public` with `network` is allowed |
| `tools/list` metadata | `vox_side_effect_class` now says `network` |
| GUI action manifest and catalog parity | `writes_files` and `network` both map to "mutating" |
| `vox-cli` argv_normalize | CLI rows only; this tool has `cli: null` |

No approval or denial is removed anywhere except the Rule of Two check.

## Known limits

- A chat can start configured servers without a prompt until Phase 754. The same is now true of any
  MCP client of Vox, since the tool is `public` and no longer refused.
- The tool and private-access tools exclude each other within one session: after a private-access
  tool (for example `vox_git_status`) the listing is refused, and after the listing private-access
  tools are refused.
- Chat does not offer this tool to the model: it offers only the `ai` and `app` lanes
  (`agent_loop.rs`, `lanes: vec!["ai", "app"]`) and this tool is `interop`. Read from the code, not
  tested. The test model names it anyway and the loop dispatches it.

## Threat Flags

| Flag | File | Description |
|---|---|---|
| threat_flag: newly-reachable-input | `src/t3_wave3_tools.rs` `handle_list_mcp_servers` | The tool advertises `prefixed_tools` and `refresh`. While it was always refused, neither could be used. Now a model or client can replace the lazy registry with tool entries it supplies (later shown by `vox_list_mcp_tools`), or force the configured servers to be started again on each call. `vox_call_mcp_lazy` only resolves and sends nothing today. Settle before Phase 754 wires real calls. Read from the code, not tested |

## Assumptions

- **A2 holds.** The `rmcp` client accepts plain JSON replies and a 405 on GET. No fallback, no
  feature or lockfile change.
- **A3 holds.** The loop dispatches a tool the model names even though chat does not offer it. No
  approval was requested or answered.
- **A4 holds.** No contract lists workspace binaries. The packaging grep exits 0.

## Deviations from plan

1. **[Blocking issue, user decision]** The label fix above extends the plan, including a test in
   `src/profiles.rs`.
2. The recorder test (Task 3) was committed first, because it did not depend on the gate.
3. The scripted model answers with server-sent events, not JSON bodies: chat streams, and a
   once-only JSON tool call would be consumed by the streaming attempt before the retry.
4. A temporary probe test showed what sat behind the gate. Removed, never committed.
5. Plan 01's `vox` binary refused to run here as stale (one commit behind). Its override variable
   was not used; `vox-cli` was built in this worktree behind the lock.
6. A shell guard refused an inline Python heredoc, and another refused a program name held in a
   shell variable. The edit was made with the write tool and the path was written out.
7. Rebased once onto `40569de85` without `git stash`, whose list is shared between worktrees.

## Not verified

- Hosted CI was not run; nothing was pushed.
- `origin/main` moved again to `524c18d32` (3 commits, including `Cargo.lock` and
  `tests/it/main.rs`). `git merge-tree` merges cleanly; not rebased or retested on it.
- Linking the test binaries prints `ld: __eh_frame section too large`; not checked whether this
  predates the change.
- The GUI UI tests and typecheck were not run for the one-line generated TypeScript change.

## Self-Check: PASSED

- FOUND: the created files; commits `90b0d2ae6`, `61ee1c24b`, `7d33640ac`; worktree clean; no
  `Cargo.lock` change; under `src/` only test code in `profiles.rs`.
