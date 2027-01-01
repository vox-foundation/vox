# Roadmap: Milestone v13.2

**Milestone:** Skills and MCP that actually run
**Workstream:** `skills-mcp-reality-v132`
**Phase range:** 751-756 (6 phases, 34/34 requirements mapped)
**Base:** `origin/main` at `625690c0a`. Each phase branches from current `origin/main`, not from the branch these planning files sit on.
**Requirements:** [`REQUIREMENTS.md`](REQUIREMENTS.md) | **Evidence and review:** [`DOUBT-RECONCILIATION.md`](DOUBT-RECONCILIATION.md)

## Order

- 751 first.
- 752 and 754 both depend only on 751, but both edit `dispatch.rs`, the operations catalog and the input schemas. Sequence those edits with each other and with v13.1 Phases 746-748.
- 753 follows 752: trust must exist before skill scripts run.
- 755 follows 754.
- 756 follows 753 and 755.

## Phases

- [ ] **Phase 751: Proof harness, shipping and skill audit**
- [ ] **Phase 752: Skills reach the model**
- [ ] **Phase 753: Open ecosystem and scripts**
- [ ] **Phase 754: External MCP tools work in chat**
- [ ] **Phase 755: MCP reliability, auth and compatibility**
- [ ] **Phase 756: Measured quality and adversarial close-out**

## Phase Details

### Phase 751: Proof harness, shipping and skill audit
**Goal:** Every later phase can prove its work through the real entry points, and the commands users are told to run exist in releases.
**Depends on:** Nothing
**Requirements:** PROOF-01, PROOF-02, PROOF-03, PROOF-04, QUAL-01, QUAL-02
**Success Criteria** (what must be TRUE):
1. A test drives the real chat loop with a scripted model and a fixture MCP server over stdio and HTTP, and reports exactly which calls the server received.
2. On the release artifact, `vox skill list` and `vox skill add <fixture>` succeed and `vox mcp` completes a handshake and lists its tools.
3. A documented command that no longer parses fails CI.
4. A bundled skill naming a tool that does not exist fails CI; today's two cases (`vox_browser_research`, `vox_search_query`) are fixed.
5. One copy of each bundled skill remains, each with a keep, fix or drop decision, and every v12.6 requirement has a grade.
**Watch for:** `vox mcp` ships without the `mcp-server` mesh feature, so no new dependency enters the default build. Tool calls also need `vox-orchestrator-d`, which releases lack today.
**Plans:** 8 plans

Plans:
- [x] 751-01-PLAN.md — `vox skill` and `vox mcp` in every build, with one smoke for PR tests and the finished release archive (wave 1)
- [x] 751-02-PLAN.md — fixture MCP servers over stdio and HTTP, driven by a real chat turn (wave 1)
- [x] 751-03-PLAN.md — CI check on bundled skills, five fixes, one copy of each skill (wave 2)
- [x] 751-04-PLAN.md — every documented skill, MCP and serve command checked by the real parser, on all maintained pages (wave 2)
- [x] 751-05-PLAN.md — `vox-orchestrator-d` in the command-line archives and installers, so tool calls work (wave 3, D-03 decided by the user)
- [x] 751-06-PLAN.md — v12.6 grades and the keep, fix or drop table; removals after the user's decision D-09 (wave 4, nothing waits for it)
- [ ] 751-07-PLAN.md — `vox-orchestrator-d` in the desktop app, with a linked hosted build per system (wave 4, nothing waits for it)
- [ ] 751-08-PLAN.md — the one proof on release builds: command smoke and tool call for every target, from a tag or rehearsal run (wave 4, needs 751-01, 751-04 and 751-05)

### Phase 752: Skills reach the model
**Goal:** A skill the user has is offered to the model, arrives whole when used, and affects only the session that used it.
**Depends on:** Phase 751
**Requirements:** SKILL-01, SKILL-02, SKILL-03, SKILL-04, SKILL-05, SKILL-06, SKILL-07, SKILL-08
**Success Criteria** (what must be TRUE):
1. The request sent to the scripted model names a skill added seconds earlier. The same test fails on the base commit, where chat reads a registry nothing fills.
2. The model can use a skill from its declared schema alone, then read a file bundled with it.
3. Two sessions with different active skills never restrict each other, and clearing one works.
4. A background task given `code-review` receives `code-review`'s instructions.
5. A skill in an untrusted project is not offered; after the user trusts the project, it is.
6. An imported skill declaring `Read` and `Bash(git:*)` stays usable and limited, including through an agent it starts.
**Plan order:** SKILL-01 first; the other chat items have no effect without it.
**Plans:** 10 plans

Plans:
- [ ] 752-01-PLAN.md — chat lists the loaded skills and reloads them every turn; workspace skills stay out until trust exists (wave 1, may start before vox#1041 merges)
- [ ] 752-02-PLAN.md — `allowed-tools` parsed, and safe access to a skill's bundled files (wave 1, may start before vox#1041 merges)
- [ ] 752-03-PLAN.md — `vox_skill_use` returns full text, folder and files; one registry; failed loads reported (wave 2, after vox#1041)
- [ ] 752-04-PLAN.md — project skills stay inactive until the user trusts the project (wave 3)
- [ ] 752-05-PLAN.md — skill tools stop counting as untrusted input (D-01); remote skill import needs a person (wave 4)
- [ ] 752-06-PLAN.md — active skill per project and session; pin, disable and unload from chat (wave 4)
- [ ] 752-07-PLAN.md — `allowed-tools` limits what is offered and what runs (wave 5)
- [ ] 752-08-PLAN.md — installed and pinned skills always offered, omissions shown (wave 5)
- [ ] 752-09-PLAN.md — background tasks get the skill's instructions (wave 6)
- [ ] 752-10-PLAN.md — tasks keep the caller's limit through delegation and restart (wave 7)

### Phase 753: Open ecosystem and scripts
**Goal:** Skills from any git repository, folder or marketplace file can be installed, tracked, updated and run safely.
**Depends on:** Phase 752
**Requirements:** ECO-01, ECO-02, ECO-03, ECO-04, ECO-05, ECO-06, ECO-07
**Success Criteria** (what must be TRUE):
1. A fixture repository with a `.claude-plugin/marketplace.json` installs, and its source, commit and hash can be listed.
2. Editing an installed file by hand stops that skill from activating, with a stated reason.
3. An update changes nothing until the user approves the shown diff.
4. A released binary run in an empty directory offers Vox's bundled skills.
5. A script that never exits is stopped at its limit; a command outside the skill's folder is refused.
6. brPrompts installs through `vox skill add`.
**Needs the user:** permission to change the brPrompts repository (ECO-06).

### Phase 754: External MCP tools work in chat
**Goal:** A user adds an MCP server, approves it, and the model uses its tools in an ordinary chat turn.
**Depends on:** Phase 751
**Requirements:** MCP-01, MCP-02, MCP-03, MCP-04, MCP-05, MCP-06, MCP-10
**Success Criteria** (what must be TRUE):
1. In one chat turn the model reads a workspace file, then calls an external tool; the user is asked, the fixture server records exactly that call, and the model receives the result.
2. Refusing the prompt means the server receives nothing. Allowing one tool does not allow another tool or server.
3. A project `.mcp.json` starts no process and receives no secret until approved; changing its command or a tool definition asks again.
4. A server can be added, listed, approved and removed from the CLI and the GUI, and both report the same true state.
5. A caller cannot add or replace tool definitions through tool arguments.
**Approved security change (2026-12-30, by the user):** a Rule-of-Two conflict on an external MCP call asks the user, where it was refused. It applies only to external MCP calls, no agent can answer the prompt, and the refusal stays for everything else.
**Watch for:** tool selection uses `&'static` compile-time entries, so runtime tools need new plumbing. The approval allowlist is keyed by tool name only, so one shared wrapper name must not cover every server.
**Plans:** 7 plans

Plans:
- [ ] 754-01-PLAN.md — external calls reach the server only after a yes; no injected tool definitions (wave 1, after vox#1041 and the 752 plans on the same files)
- [ ] 754-07-PLAN.md — only the app can approve an external call, and only where it shows all of it (wave 2, same pull request as 754-01)
- [ ] 754-02-PLAN.md — the wrapper tool is checked as the real server and tool; "allow" covers one server, tool and definition (wave 3)
- [ ] 754-03-PLAN.md — `.mcp.json` at user and project level, two-step approval (wave 4)
- [ ] 754-04-PLAN.md — external tools offered in chat within the cap, the rest by search (wave 5)
- [ ] 754-05-PLAN.md — `vox mcp add/list/approve/remove`, with the four approved baseline lines (wave 5)
- [ ] 754-06-PLAN.md — the same in the desktop app, off the daemon socket (wave 6)

### Phase 755: MCP reliability, auth and compatibility
**Goal:** External servers keep working through hangs, crashes, authentication and protocol differences.
**Depends on:** Phase 754
**Requirements:** MCP-07, MCP-08, MCP-09
**Success Criteria** (what must be TRUE):
1. With one hung and one crashed server, a third still answers in the same turn, and the crashed one works again after restart.
2. An authenticated HTTP fixture accepts the call, and its secret appears in no log, error or screen.
3. The same test passes against a 2026-07-28 fixture and an older initialise-style fixture.

### Phase 756: Measured quality and adversarial close-out
**Goal:** Kept skills are shown to help, use is visible, and a fresh reviewer has failed to break the claims.
**Depends on:** Phase 753, Phase 755
**Requirements:** QUAL-03, QUAL-04, PROOF-05
**Success Criteria** (what must be TRUE):
1. Each kept skill has trigger and with/without results against pass marks set beforehand; failures are fixed or dropped.
2. The user can see which skills, scripts and external tools were used, and which never were.
3. A reviewer given only the requirements and the release artifact has tried to break each requirement, and no failure is left open.
**Needs the user:** a model and spending limit before any paid run (QUAL-03).

## Progress

| Phase | Plans Complete | Status | Completed |
|---|---|---|---|
| 751 | 0/8 | Planned | - |
| 752 | 0/10 | Planned | - |
| 753 | 0/TBD | Not started | - |
| 754 | 0/7 | Planned | - |
| 755 | 0/TBD | Not started | - |
| 756 | 0/TBD | Not started | - |
