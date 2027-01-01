# Phase 751: Doubt log

Reviews of the plans on 2026-12-30: three by a Claude plan checker, then two by Codex (`codex-cli` 0.175.0, `gpt-6-luna`, read-only), which saw only the plans and the contract. Each finding was checked against `origin/main` `6843c7f3e` before it was accepted.

| Codex finding | Class | Result |
|---|---|---|
| Nightly builds are not the release artifact | actionable | Proof only from `release-binaries.yml` jobs (751-08) |
| Smoke ran before packaging, so packaging itself was untested | actionable | Smoke runs on files unpacked from the finished archive; the archive is deleted on failure (751-01, 751-05) |
| Documentation check missed pages and skipped descriptive lines | actionable | Scan of all active pages, no such filter for `skill`, `mcp`, `serve` (751-04) |
| Unparseable JSON block was skipped | actionable | Reported as a finding (751-04) |
| `vox_x::y` passed the tool-name check | actionable | Only real crate names pass (751-03) |
| `vox ci toestub-scoped` scans one crate by default | actionable | Explicit path; final wording goes to the user (751-04) |
| One-copy check looked in one directory; leftover sweep was narrow | actionable | Whole tracked tree (751-03, 751-06) |
| Replacing a running program on Windows is untested | trade-off | No Windows lane runs these tests; the plan says so (751-05) |
| Quoted arguments and JSONC comments fail the check | trade-off | Fails loudly, no parser added (751-04) |
| Bare file names in skills are not checked | trade-off | 13 real references against 60 false alarms (751-03) |
| GitHub job data may lack `workflow_name` | noise | Present on run 51980571871 |

Codex reported nothing on 751-02 in either round. Plan review stops here; each finished plan gets a review of its code before a push.

## Code review, plan 02 (Codex, 2026-12-30)

Artifact: `40569de85..7d33640ac` on `v132/751-02-mcp-fixture-harness`. Codex got the code and the
contract only. Four findings, each checked against the code; no code change.

| # | Finding | Class | Reason |
|---|---|---|---|
| 1 | The label change lets a chat start configured servers with no approval prompt (reported as BLOCKER) | Valid trade-off, owner's decision | True. The owner chose `network` on 2026-12-30 knowing this limit. Servers come only from `VOX_EXTERNAL_MCP_SERVERS`, and chat does not offer the tool to the model yet. The prompt is MCP-03, Phase 754. `prefixed_tools` and `refresh` must be settled there too |
| 2 | The fixture is a normal `[[bin]]`, so publishing the crate would expose it | Noise | `release-crates.yml` `PUBLISH_ORDER` does not include `vox-orchestrator-mcp`, and its `verify-order` job fails on extra crates. Release archives name their files |
| 3 | `#[serial]` does not cover other tests that change the environment without it | Noise | CI runs `cargo nextest`, one process per test. The unserialised tests named set other variables. Plain `cargo test` on this binary was already order-dependent before this change |
| 4 | No case with a dead stdio server before a live HTTP one | Noise | `list_configured_tools` is one loop that collects each server's error and goes on, whatever the transport. Both transports have their own live test |

## Code review, plan 01 (Codex, 2026-12-30)

Artifact: `51bae2147..9eaf41b31` on `v132/751-01-ship-skill-mcp`. Three findings, all accepted.

| # | Finding | Class | Fix |
|---|---|---|---|
| 1 | Smoke commands had no time limit, so one hang would hold a release job for up to 6 h | Valid + actionable | 120 s limit per command; the process is stopped and reaped |
| 2 | On Windows the smoke inherited `APPDATA` and `LOCALAPPDATA`, so it could touch the developer's profile | Valid + actionable | Both now point into the temp folder, and so do the four `XDG_*_HOME` variables (same gap on Linux) and `VOX_PLUGINS_DIR` |
| 3 | A failed stop of the MCP server was ignored | Valid + actionable | The smoke now fails |

Found outside the review: ungating `mcp` made the GUI offer a generic form for a server that does not
end. `mcp` is now classed as a long-lived daemon like `serve` and `lsp`, so the form refuses to run it,
and its coverage exemption, which the gate calls stale, is removed. `serve` and `lsp` have none either.

### Second cycle, the fixes only (`5f30d21db`, `583458063`)

| # | Finding | Class | Reason |
|---|---|---|---|
| 1 | After the kill, `child.wait()` has no limit of its own (reported as BLOCKER) | Valid trade-off | The kill is SIGKILL or TerminateProcess, which a program cannot refuse. Only a process stuck inside the OS kernel would still block, and the job limit covers that |
| 2 | When a skill is missing from the output of a command that succeeded, the message shows stdout, not stderr | Valid trade-off | The missing text is a stdout matter, and the message names the step. Failed commands do show stderr |

Only trivial findings are left, so the review of plan 01 stops here. No code change.

## Code review of plan 751-04 (Codex, `f3224498a..b209581c5`)

| # | Finding | Class | Reason or change |
|---|---|---|---|
| 1 | An inline `vox skill search` without its argument passes | Valid trade-off | Inline text names a command; only fenced lines are copied and must be complete. A wrong subcommand or option still fails |
| 2 | On the four listed pages, other `vox` commands in a "was removed" or similar sentence are skipped | Valid trade-off | `AGENTS.md` has to name retired and forbidden commands. `skill`, `mcp` and `serve` are never skipped |
| 3 | Commands in plain prose, without code formatting, are not seen | Contract misread | The contract meant commands formatted as code. Known limit |
| 4 | `vox ci toestub-scoped` can skip and still succeed, so the `AGENTS.md` line got weaker | Actionable, fixed | Now `cargo run -p vox-code-audit --bin toestub -- <path>`: same engine and rules, lists each finding |

## Code review of plan 751-03 (Codex, `f3224498a..1199c0ff1`)

| # | Finding | Class | Reason or change |
|---|---|---|---|
| 1 | A crate name such as `vox_cli` passes as a tool name | Valid trade-off | Skills name crates in prose; the plan chose this rule. Known limit |
| 2 | A bare file name in backticks is not checked, the corrected `brainstorming` path included | Actionable in part, fixed | That path is now `./visual-companion.md`, a form the check reads. Other bare names stay unchecked: all 60 were outputs or outside files |
| 3 | `vendor-skills.vox` overwrites two patched skills | Valid trade-off | The check fails when the old text returns, and `SOURCES.toml` says to reapply |
| 4 | Directory walk errors are dropped in `agentskills_compliance.rs` | Noise | CI reads a fresh checkout |
| own | A pull request that changes only a workspace plugin's `*.skill.md` or `Plugin.toml` did not select the check | Actionable, fixed | `affected.rs` selects `vox-cli` for these files; its test was red first |

## Code review of plan 751-05 (Codex, `5e57d3632..413ca15f0`)

| # | Finding | Class | Reason or change |
|---|---|---|---|
| 1 | voxup can leave a new daemon with an old `vox` and not say so | Actionable, fixed | The error now says so and to run voxup again |
| 2 | voxup removes the old file before it copies the new one | Actionable, fixed | Copied beside it, then renamed into place |
| 3 | Workflows do not check the member list of the `vox` archive | Contract misread | The archive is made in the same run, and its smoke fails when a program is missing |
| own | `stage_binary` replaced `~/.vox/bin/vox-orchestrator-d` only by a newer file, so an upgrade could keep the old daemon | Actionable, fixed | Compares content and renames into place |

Tests for 1, 2 and own were red first (`bb7e57895`); fixes `2d6f3f4ac`, `4d49dbb48`.

### Second cycle, the fixes only (`4f32d3d3b..4d49dbb48`)

| # | Finding | Class | Reason |
|---|---|---|---|
| 1 | On Windows `rename` does not replace a file | Noise | Rust's `fs::rename` does. Only a running daemon blocks it, the documented exception |
| 2 | An older archive without the daemon leaves an existing newer daemon | Valid trade-off | Only a downgrade to a release from before this change; none is public |
| 3 | A `.old` file that still runs blocks a second replacement on Windows | Valid trade-off | As before; the error says how to stop the program |

## Plan 06: skill removals and two tool fixes (2026-12-31)

Codex reviewed `origin/main..53e9f34a5` read-only, one cycle, with the contract and without the author's claims.

| Finding | Class | Result |
|---|---|---|
| `gsd-plan-phase` overstates when a plan is refused | actionable | text corrected: a known verb among the first six words |
| `gsd-verify-work` shows `--evidence` as required | actionable | text corrected |
| A failed move whose undo also fails leaves part of the plan in the backup folder | trade-off | nothing is lost and the error names the folder |
| A reused phase number loads the old plan | trade-off | existed before; the skill warns about it |
| "Only the date" in the milestone summary is a timestamp | noise | left as it is |

No second cycle: only two sentences changed after the review.
