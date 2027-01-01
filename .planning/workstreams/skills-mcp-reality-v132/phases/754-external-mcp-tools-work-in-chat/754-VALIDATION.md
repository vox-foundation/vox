---
phase: "754"
slug: "external-mcp-tools-work-in-chat"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2027-01-01"
---

# Phase 754 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo nextest; vitest and Playwright for the GUI |
| **Config file** | `.config/nextest.toml` |
| **Quick run command** | `~/dev/bin/run-watched -- cargo nextest run -p <touched crate> --test <target> --no-tests=fail <filter>` |
| **Full suite command** | Hosted pull request CI only |
| **Estimated runtime** | Test time is seconds to about a minute; compile time was not measured |

Every filter runs with `--no-tests=fail`, so a filter that matches nothing is a failure and not a pass.

---

## Sampling Rate

- **After every task commit:** the task's own `<automated>` command, one build at a time, in the background
- **After every plan:** pull request CI for that plan's branch (needs the user's permission to push)
- **Before `/gsd-verify-work`:** all seven plans green in hosted CI, including the UI job that runs `mcp-servers.spec.ts`
- **Max feedback latency:** not set as a number; compile time was not measured

---

## Per-Task Verification Map

`N` stands for `cargo nextest run --no-tests=fail`. "File exists" says whether the test file is on `origin/main` today.

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 754-01-01 | 01 | 1 | MCP-01, MCP-03 | T-754-01, 03, 04 | Asked, then exactly one call; result marked untrusted | integration | `N -p vox-orchestrator-mcp --test it mcp_chat_call_after_file_read` | no, W0 | pending |
| 754-01-02 | 01 | 1 | MCP-01, MCP-03 | T-754-01, 02, 03, 36 | No yes, no call; the whole call is shown or it is refused | integration, unit | `N -p vox-orchestrator-mcp --test it mcp_` ; `--lib floor_gate` | no | pending |
| 754-01-03 | 01 | 1 | MCP-10 | T-754-05, 21 | Arguments cannot define tools; hidden or oversized server text is not offered | integration | `N -p vox-orchestrator-mcp --test it mcp_caller_cannot_inject mcp_hidden_or_oversized` | no | pending |
| 754-07-01 | 07 | 2 | MCP-03 (D-01) | T-754-32 | Only the app's route approves | integration, unit | `N -p vox-orchestrator-mcp --test it mcp_prompt`; `N -p vox-gui external_resolve` | no | pending |
| 754-07-02 | 07 | 2 | MCP-03 | T-754-34 | No approve button beside cut text | component | vitest on NeedsYou, approvals hook, Imperium, Approvals | partly | pending |
| 754-07-03 | 07 | 2 | MCP-03 | T-754-35 | `vox db` cannot write approvals | unit | `N -p vox-cli-research --lib approval_keys` | no | pending |
| 754-02-01 | 02 | 3 | MCP-03 | T-754-10 | Wrapper gated as the real tool | integration | `N -p vox-orchestrator-mcp --test it mcp_wrapper_call` | no | pending |
| 754-02-02 | 02 | 3 | MCP-03 | T-754-11, 12, 13 | Allow covers one server, tool, definition; written only from the app | integration, component | `N -p vox-orchestrator-mcp --test it mcp_allow`; vitest on Approvals | no | pending |
| 754-03-01 | 03 | 4 | MCP-05 | T-754-14, 15, 18, 37 | Nothing starts before a yes that says it will; accepting the tools starts nothing | integration | `N -p vox-orchestrator-mcp --test it mcp_unapproved mcp_approve_starts` | no, W0 | pending |
| 754-03-02 | 03 | 4 | MCP-04 | T-754-15, 38 | No secret value in any status row; `HOME` only when named; cancel at step two stores nothing | integration | `N -p vox-orchestrator-mcp --test it mcp_config_files mcp_stdio_child mcp_cancel_at_second` | no | pending |
| 754-03-03 | 03 | 4 | MCP-05 | T-754-16, 17, 19 | A change asks again; no tool writes approvals; no literal env value into a project file | integration, unit | `N -p vox-orchestrator-mcp --test it mcp_changed_server mcp_approval_record mcp_add_refuses` | no | pending |
| 754-04-01 | 04 | 5 | MCP-02 | T-754-21, 23 | Offered text is approved text; file servers not started | integration | `N -p vox-orchestrator-mcp --test it mcp_` | no, W0 | pending |
| 754-04-02 | 04 | 5 | MCP-02 | T-754-21 | Cap holds; the rest reachable | integration, unit | `N -p vox-orchestrator-mcp --test it mcp_chat_offers` | no | pending |
| 754-05-01 | 05 | 5 | MCP-06 (D-04) | T-754-24, 26 | No terminal, no approval | binary, unit | `N -p vox-cli --test it mcp_servers_cli`; `N -p vox-cli --lib mcp_approve` | no, W0 | pending |
| 754-05-02 | 05 | 5 | MCP-06 | T-754-27 | Adding starts nothing; a literal is refused in a project file | binary, contract | `N -p vox-cli --test it mcp_servers_cli`; `vox ci command-compliance` | no | pending |
| 754-06-01 | 06 | 6 | MCP-06 | T-754-29 | Same state as the CLI | unit, component | `N -p vox-gui mcp_servers_command`; vitest on SkillsPlugins | panel test no | pending |
| 754-06-02 | 06 | 6 | MCP-06 | T-754-28, 30 | Management off the socket; cancel stores nothing | unit, component | as above | no | pending |
| 754-06-03 | 06 | 6 | MCP-06 | T-754-29 | — | browser (hosted) | `playwright test --list e2e/mcp-servers.spec.ts` locally; run in CI | no | pending |

*Status: pending, green, red, flaky*

---

## Recorded failure required before the fix

Each is run once on the test commit before its fix, and its shortest output goes into the plan's SUMMARY with the commit id. No failing test is merged. Refusal tests pass trivially today (nothing is ever sent), so each first waits for the prompt, and the gate is also broken once on purpose.

| Requirement | Expected failure |
|---|---|
| MCP-01 | No approval appears; the tool result says the tool is unknown |
| MCP-02 | The first model request names no `mcp__` tool |
| MCP-03 | No prompt exists to refuse; a terminal-style call approves an external prompt (754-07); an allow entry has no effect |
| MCP-04 | `.mcp.json` is not read |
| MCP-05 | No approval step exists; the approved call never reaches the server |
| MCP-06 | `vox mcp list` is an unrecognised subcommand; the app has no `mcp_servers` command |
| MCP-10 | A caller-supplied `evil` tool group appears in the registry |

---

## Wave 0 Requirements

The framework and the 751 fixtures exist. These are created by the first task that needs them, in the test commit before the fix:

- [ ] `crates/vox-orchestrator-mcp/tests/it/mcp_external_chat.rs` and fixture `--tools` support — MCP-01, 03, 10 (754-01)
- [ ] `crates/vox-orchestrator-mcp/tests/it/mcp_config_approval.rs` — MCP-04, 05 (754-03)
- [ ] `crates/vox-orchestrator-mcp/tests/it/mcp_external_offer.rs` — MCP-02 (754-04)
- [ ] `crates/vox-cli/tests/it/mcp_servers_cli.rs` — MCP-06 (754-05)
- [ ] `McpServersPanel.test.tsx` and `e2e/mcp-servers.spec.ts` — MCP-06 (754-06)

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| A real third-party server, added and approved in a real terminal and in the app, answers in chat | MCP-01..06 | Tests use fixtures; the terminal check is bypassed by the test route | After 754-06: `vox mcp add`, `vox mcp approve`, ask the model to use it, approve the prompt in the app |
| The prompt reads clearly, and nothing is cut, in the Approvals and Needs You views | MCP-03 | DOM tests cannot see what CSS hides | Same session, with long arguments |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Every filter run used `--no-tests=fail`
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
