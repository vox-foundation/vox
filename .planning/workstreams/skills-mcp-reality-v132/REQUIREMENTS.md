# Requirements: Milestone v13.2

**Name:** Skills and MCP that actually run
**Workstream:** `skills-mcp-reality-v132` | **Phases:** 751-756 | **Base:** `origin/main` at `625690c0a`

**Goal:** A user can add a skill or an MCP server from anywhere, the model is offered it, uses it
under the user's permissions, and Vox can show that it happened.

## Rule for every requirement

A requirement is done only when a named test drives the **production entry point** (released binary,
MCP dispatch, or the chat loop with a scripted model). A unit test of a helper with no production
caller does not count.

- **[new]** items: the PR includes the test and its recorded failure against the commit before the change.
- **[exists]** items: already on `main`, unproven. Prove the test by deliberately breaking the code and watching it fail.

No failing test is merged; `main` stays green.

## Proof and shipping

- [ ] **PROOF-01** [new]: A fixture MCP server (stdio and HTTP) that records every call, joined to the scripted-model harness the chat-loop tests already have. Lands green.
- [ ] **PROOF-02** [new]: On the released `vox` with no extra build flags, `vox skill list` and `vox skill add <fixture>` succeed, and `vox mcp` completes a handshake and lists tools. Checked on the release artifact.
- [ ] **PROOF-03** [new]: Every command in the skills and MCP docs and `AGENTS.md` parses on that binary, and the read-only ones run.
- [ ] **PROOF-04** [new]: v12.6 (commit `5947d422b`, never on `main`) is closed out: each requirement is graded with a file reference, and its code is not ported unless a requirement here needs it.
- [ ] **PROOF-05** [new]: At the end, a fresh reviewer who sees only these requirements and the release artifact tries to break each one. Open failures block completion.

## Skills reach the model

- [ ] **SKILL-01** [new]: Vox has one skill registry. A skill added a moment ago appears in the next chat prompt; re-adding an edited skill shows the new text; a failed load is reported as a failure.
- [ ] **SKILL-02** [new]: A skill the user installed or pinned is always offered. Beyond the budget, skills are chosen by relevance to the turn, and the user can see which were left out.
- [ ] **SKILL-03** [new]: Using a skill takes a declared, documented parameter and returns the full instructions, its folder and its file list. Those files are readable. Any shortening is marked.
- [ ] **SKILL-04** [new]: The active skill is held per project and session, and can be cleared. This milestone owns the backend; v13.1 Phase 748 owns the interface.
- [ ] **SKILL-05** [new]: A background task started with a skill receives that skill's instructions, not just its name.
- [ ] **SKILL-06** [new]: `allowed-tools` only narrows access. Known tool names from other harnesses map to Vox tools; unmapped names are reported and do not disable the skill. Agents and tasks the skill starts inherit the limit.
- [ ] **SKILL-07** [new]: Skills supplied by a project stay inactive until the user trusts that project.
- [ ] **SKILL-08** [new]: From chat, the user can pin, disable and unload a skill, and the next request to the model reflects it.

## Open ecosystem

- [ ] **ECO-01** [exists; reasons are new]: Skills are found in `.vox`, `.agents`, `.claude` and `.cursor` folders, at user and project level. A skipped skill is listed with the reason.
- [ ] **ECO-02** [exists; marketplace is new]: `vox skill add` installs from a git URL or local path, including `skills/*/SKILL.md` and `.claude-plugin/marketplace.json`. Installing never runs code.
- [ ] **ECO-03** [new]: Each install records source, exact commit and content hash. Files that no longer match are reported and not activated.
- [ ] **ECO-04** [new]: Updating shows a diff and waits for approval. Nothing updates silently.
- [ ] **ECO-05** [new]: Vox's bundled skills are available from an installed binary run outside the Vox source tree.
- [ ] **ECO-06** [new]: brPrompts publishes `skills/<name>/SKILL.md`, and `vox skill add` installs it like any other source. No special bridge. (Changes the brPrompts repo; needs the owner's OK then.)
- [ ] **ECO-07** [new]: Running a skill's script runs a file from that skill's folder, asks unless the user allowed that exact skill and file, stops at its time limit, and keeps the container's default system call filter. The sandbox image is built when missing.

## External MCP servers

- [ ] **MCP-01** [new]: When the model calls an external tool, the server receives exactly that call and the model receives the result or the error. This also holds after the session has read a workspace file.
- [ ] **MCP-02** [new]: Enabled external tools are offered in an ordinary chat turn, named by server, within the existing 20-40 tool cap. Tools that do not fit stay reachable by search.
- [ ] **MCP-03** [new]: Every external call asks the user unless they allowed that exact server and tool. Unknown tools are gated by default, and a server's own "read-only" label changes nothing. **Security change:** a Rule-of-Two conflict on an external call asks the user, where today it is refused.
- [ ] **MCP-04** [new]: Servers are configured in a file at user and project level, in the standard `.mcp.json` shape with environment expansion. `VOX_EXTERNAL_MCP_SERVERS` keeps working.
- [ ] **MCP-05** [new]: Approval has two steps: start this command or URL, then accept the tools it lists. Vox records the host and hashes itself. Until then a project's server does not start and no user secret is expanded into it. A changed command, URL or tool asks again.
- [ ] **MCP-06** [new]: The user can add, list, approve and remove a server from the CLI and the GUI, and both show its true state.
- [ ] **MCP-07** [new]: Connections persist across calls. Connect and call time out, output is capped, and a hung or crashed server does not block others and can recover.
- [ ] **MCP-08** [new]: HTTP servers accept static auth headers resolved through `vox_secrets`. Secrets never appear in logs, errors or the interface.
- [ ] **MCP-09** [new]: The client works with 2026-07-28 servers and with older initialise-style servers.
- [ ] **MCP-10** [new]: Callers cannot inject tool definitions into the shared registry, and text from servers is marked untrusted for the model.

## Skill quality and use

- [ ] **QUAL-01** [new]: CI rejects a bundled skill that names a tool that does not exist, has an invalid manifest, or refers to a missing file.
- [ ] **QUAL-02** [new]: One copy of each bundled skill exists. Each is reviewed and kept, fixed or dropped before later phases build on it.
- [ ] **QUAL-03** [new]: Each kept skill is measured on one named model: about 20 should/should-not trigger prompts, three runs each, and tasks with and without it. Pass marks are set before the run. It runs outside PR CI, under a budget the user approves first.
- [ ] **QUAL-04** [new]: Every skill use, script run and external call is recorded with session, source and outcome, and the user can see which skills are never used.

## Later

OAuth sign-in for MCP servers; MCP resources and prompts; live tool-list refresh.

## Out of scope

- A Vox-run marketplace, or a client for the preview MCP registry or skills.sh. Git and marketplace files cover the need.
- MCP roots, sampling and logging.
- v12.6's MENS spoke swapping, distillation and token-lease code.

## Phases

| Phase | Requirements | Count | Depends on |
|---|---|---|---|
| 751 Proof harness, shipping, skill audit | PROOF-01..04, QUAL-01, QUAL-02 | 6 | none |
| 752 Skills reach the model | SKILL-01..08 | 8 | 751 |
| 753 Open ecosystem and scripts | ECO-01..07 | 7 | 752 |
| 754 External MCP tools work in chat | MCP-01..06, MCP-10 | 7 | 751 |
| 755 MCP reliability, auth, compatibility | MCP-07..09 | 3 | 754 |
| 756 Measured quality and adversarial close-out | QUAL-03, QUAL-04, PROOF-05 | 3 | 753, 755 |
| **Total** | | **34** | |

**Shared files:** `dispatch.rs`, the operations catalog and the input schemas are also edited by v13.1
Phases 746-748. Changes to them are sequenced with that milestone, never made in parallel.

