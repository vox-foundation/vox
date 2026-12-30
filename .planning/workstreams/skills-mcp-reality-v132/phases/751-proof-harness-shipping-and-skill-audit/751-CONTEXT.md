# Phase 751: Context and decisions

Written by Claude from the approved milestone files and `751-RESEARCH.md`. There was no discuss-phase
session. Each decision says whether the user made it or Claude chose it as a default.

<decisions>

## Implementation Decisions

- **D-01:** Every plan branches from current `origin/main`; nothing is built on the branch holding these planning files. *(User, with the milestone)*
- **D-02:** `vox skill` and `vox mcp` compile unconditionally. The `ars` feature keeps gating only the hidden `vox openclaw`, so releases gain no extra command. The `mcp-server` feature remains only as the optional mesh add-on. No new crates enter the default build. *(Claude default)*
- **D-03:** Releases include `vox-orchestrator-d` next to `vox`, in the command-line archives and the desktop installer. The release smoke runs a real read-only `tools/call`, not only a handshake. Plans 751-05 (archives and installers) and 751-07 (desktop app) do this; the release proof in 751-08 requires the tool call. *(User, 2026-12-30: ship it, plans 751-05 and 751-07)*
- **D-04:** One Rust smoke function is used by `vox ci release-build` on the binaries it archives and by a PR test on debug binaries. *(Claude default)*
- **D-05:** The HTTP fixture is written with `wiremock`, the stdio fixture as a small test-only binary in `vox-orchestrator-mcp`. No new dependency or crate edge. *(Claude default)*
- **D-06:** The documentation check extends the existing `docs_cli_claims` stage and parses with the real command parser. *(Claude default)*
- **D-07:** The skill check covers `assets/skills` and the plugin skills under `crates/vox-plugin-*`. *(Claude default)*
- **D-08:** `crates/vox-skills/skills/gsd/` is deleted, because all 30 files are byte-identical to `assets/skills`. The adapted `brainstorming` under `skills/superpowers` stays: it is not bundled and differs on purpose. *(Claude default; "one copy" is the user's approved QUAL-02)*
- **D-09:** No bundled skill is dropped until the user has answered the keep, fix or drop table. The removals are one task behind a blocking user checkpoint, in a plan nothing else waits for. *(PENDING USER)*
- **D-10:** v12.6 is graded in `751-V126-CLOSEOUT.md`; the v12.6 workstream files are not edited. *(Claude default)*

### Claude's Discretion

- File and test names, and how the work is split into plans.

</decisions>

<constraints>

- The computer kernel-panicked on 2026-12-30 under build load. Local work is limited to `cargo check -p` and the new tests of touched crates, one build at a time, in the background, wrapped in `~/dev/bin/run-watched`. Hosted CI runs everything else.
- Pushing, opening pull requests and rehearsing the release workflow each need the user's permission at that time.
- `contracts/operations/catalog.v1.yaml` is shared with v13.1 Phase 747: rebase and regenerate, never hand-merge generated output.
- `crates/vox-orchestrator-mcp/src/chat_tools/**` belongs to v13.1 Phase 746 and is not edited here.

</constraints>

<deferred>

## Deferred Ideas

- Removing the dead tool name `vox_search_query` from `chat_tools/**` and `tool_selection.rs`: Phase 752.
- Making bundled skills available outside the Vox source tree: ECO-05, Phase 753.
- Asserting that an external `tools/call` arrives from chat: MCP-01, Phase 754.

</deferred>
