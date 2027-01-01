# Phase 754: External MCP tools work in chat — Context

## Decisions

- **D-01 (user, 2026-12-30):** A Rule-of-Two conflict on an external MCP call only asks the user instead of
  refusing (MCP-03). No agent may answer that prompt. Everything else stays refused.
- **D-02 (user, 2027-01-01):** For an approved call, the model reads the external result, marked as untrusted,
  instead of the quarantine handle.
- **D-03 (user, 2027-01-01):** Every external call counts as untrusted input plus external send, whatever the
  server names its tool. "Untrusted input" stays recorded for the session afterwards.
- **D-04 (user, 2027-01-01):** `vox mcp approve` needs an interactive terminal. There is no flag that approves
  without one. Tests use a test-only route that release builds do not contain.
- **D-05:** Call forwarding and the approval gate land in the same PR.
- **D-06:** Execution waits for vox-foundation/vox#1041 to merge or be dropped. Where 752 and 754 share a file,
  752 lands first.
- **D-07 (user, 2027-01-01):** Approval protection stops at what the plans hold: shipped commands and tools. A process running as the user can still get around it (token file, pseudo-terminal, preferences file, screen control, running the server itself). The complete fix, sandboxing agent shells, is a possible later phase.
- **D-08 (user, 2027-01-01):** Server-written tool descriptions stay marked and capped; they are not treated as untrusted input.
- **D-09 (user, 2027-01-01):** The four command-path baseline lines (mcp/add, mcp/approve, mcp/list, mcp/remove) may be added.
