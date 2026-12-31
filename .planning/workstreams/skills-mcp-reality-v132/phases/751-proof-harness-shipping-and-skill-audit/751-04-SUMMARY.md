---
phase: 751-proof-harness-shipping-and-skill-audit
plan: "04"
subsystem: docs-ci
tags: [docs-check, vox-skill, vox-mcp, vox-serve, agents-md]
requires: ["751-01"]
provides:
  - "Second pass in `docs_cli_claims`: documented skill, MCP and serve commands go through the real command parser"
  - "Corrected MCP client configuration and skill/MCP reference pages"
affects: [751-08]
actuals:
  tokens: 8800   # chars/4 over the whole diff
  tasks: 2
  commits: 5
commits: 5
plan_head_before: f3224498ada1ad9e69930c7e3a7bed3a5ee252d3
plan_head_after: b209581c52e18f89a1005da19e6265d581b30c87
tech-stack:
  added: []
  patterns: ["documentation commands are parsed with `VoxCliRoot::try_parse_from`, never run"]
key-files:
  created: []
  modified:
    - crates/vox-cli/src/commands/ci/docs_cli_claims.rs
    - crates/vox-cli/src/command_catalog.rs
    - docs/src/how-to/how-to-mcp-vox-validate.md
    - docs/src/reference/skill_marketplace.md
    - docs/src/reference/cli.md
    - docs/src/architecture/skill-ecosystem-interop-research-2026-06-12.md
    - docs/src/architecture/vox-populi-extraction-followup-plan-2026.md
    - AGENTS.md
key-decisions:
  - "No filter, allowlist or suppression was added; two dated sentences were reworded instead"
requirements-completed: []   # PROOF-03 stays open until 751-08
status: complete
completed: 2026-12-30
---

# Phase 751 Plan 04: documented skill, MCP and serve commands are parsed for real - Summary

A documented `vox skill`, `vox mcp` or `vox serve` command that the real parser rejects now fails
`vox ci ssot-drift`, also inside MCP client JSON, and the five wrong places are corrected.

Branch `v132/751-04-doc-commands` in `/Users/brbrainerd/dev/_wt/vox-751-04`, base `f3224498a`. Not pushed.

## Commits

| Commit | Subject |
|---|---|
| 710aaf711 | test(ci): parse MCP client JSON on doc pages with the real parser |
| 78e2a11cb | test(ci): parse documented skill, MCP and serve commands for real |
| 6341ba7a8 | docs: start `vox mcp` in the MCP client configuration |
| abbf82a4b | docs: correct the `vox skill` and `vox mcp` reference pages |
| b209581c5 | docs(agents): name a language check that every build has |

## Red, at 78e2a11cb

```
documented commands: [
    "AGENTS.md:47: `vox stub-check` does not parse: unrecognized subcommand",
    "docs/src/architecture/skill-ecosystem-interop-research-2026-06-12.md:57: `vox skill list|install|uninstall|search|info|create|run|eval-task|promote|context-assemble|discover` does not parse: unrecognized subcommand",
    "docs/src/architecture/vox-populi-extraction-followup-plan-2026.md:171: `vox skill export --format agentskills xxxx` does not parse: unrecognized subcommand",
    "docs/src/how-to/how-to-mcp-vox-validate.md:37: MCP client JSON runs `vox mcp-server`, which does not parse: unrecognized subcommand",
    "docs/src/how-to/how-to-mcp-vox-validate.md:55: MCP client JSON runs `vox mcp-server`, which does not parse: unrecognized subcommand",
]
     Summary [  10.331s] 21 tests run: 20 passed, 1 failed, 698 skipped
```

For JSON the reported line is the line the block opens on. `xxxx` stands for a `<placeholder>`.

## Green, at b209581c5

| Check | Result |
|---|---|
| `cargo build -p vox-cli` | `Finished ... in 4m 09s` |
| `cargo nextest run -p vox-cli --lib docs_cli_claims` | `21 tests run: 21 passed, 698 skipped`, `PASS skills_and_mcp_pages_parse` |
| `./target/debug/vox ci ssot-drift` | exit 0, `ssot-drift: nested SSOT guards OK` |
| `./target/debug/vox ci pre-push` | exit 0, ``pre-push: profile `fast` — all checks passed in 39480ms`` |
| `cargo clippy -p vox-cli --all-targets --locked -- -D warnings` | exit 0 |
| `git status --short` | empty |

## Mutations, run with `vox ci ssot-drift` and undone

One `vox skill list` changed to `vox skill lists`, plus a new page with `status: research` that says a
wrong command "was removed": exit 1.

```
docs_cli_claims: FAIL docs/src/architecture/planted-page.md:8: `vox mcp --no-such-flag` does not parse: unexpected argument found
docs_cli_claims: FAIL docs/src/reference/skill_marketplace.md:83: `vox skill lists` does not parse: unrecognized subcommand
```

The older pass reports the second one too, because that page is `status: current`. The Cursor block set
back to `mcp-server`: exit 1.

```
docs_cli_claims: FAIL docs/src/how-to/how-to-mcp-vox-validate.md:55: MCP client JSON runs `vox mcp-server`, which does not parse: unrecognized subcommand
```

## Commands the pass checked

72 mentions of skill, MCP and serve commands on the maintained pages, two client JSON blocks, and every
other `vox` command on the four short-list pages. All parse. Placeholders are shown as written.

| Command | Read-only | Where it runs |
|---|---|---|
| `vox skill list`, `search <query>`, `info <id>` | yes | 751-01 smoke, output checked |
| `vox skill discover` | yes | 751-01 smoke |
| `vox skill add <source>` | no | 751-01 smoke, local fixture |
| `vox skill run` | no | not run |
| `vox skill` (group name) | - | not a complete command |
| `vox mcp`, `vox mcp --profile <ids>` | yes | 751-01 smoke, handshake with and without a profile |
| `vox serve`, `--profile <ids>`, `--profile models`, `--profile models,knowledge` (line goes on after `\`) | no | not run |
| `vox serve --profile mesh --bind 100.101.102.103:3921 --behind-tunnel` | no | not run |
| `vox serve --profile mesh --bind 0.0.0.0:3921 --tls-cert cert.pem --tls-key key.pem` | no | not run |
| `vox serve --profile research --behind-tunnel` | no | not run |
| `vox ci secret-env-guard`, `secrets-parity`, `crate-edges` | yes | `nightly.yml` |
| `vox ci cache-key-lint` | yes | `nightly.yml`, and a stage of `ssot-drift` |
| `vox ci gui-catalog-parity` | yes | a stage of `ssot-drift` |
| `vox ci toestub-scoped <path>` | yes | not found in a workflow under this name; `pre_push.rs` calls the same function |
| `vox ci sync-ignore-files` | no, it writes | a step in `pre_push.rs` |
| `vox ci check-changed` | runs tests | not found in a workflow |
| `vox graph query`, `coverage`, `crate-map` | yes | not found in a workflow |
| `vox graph refresh --auto` | no | not found in a workflow |
| `vox --json diagram check <file>`, `vox audit` | yes | not found in a workflow |
| `vox bundle apply`, `vox codex import-skill-bundle --file <bundle.json>` | no | not run |
| `vox run scripts/...` (`fmt`, `vendor-skills`, `audit-skill-licenses`, `sync-cursor-skills`) | varies | not run by this plan |
| bare `cargo run -p vox-cli` in AGENTS.md | - | not a complete command |

"Not found in a workflow" comes from a text search of `.github/workflows`, not from reading every job.

## Reworded sentences

Two, both named in the plan; the check found no others. No filter was added for skill, MCP or serve commands.

- `skill-ecosystem-interop-research-2026-06-12.md:57`: `vox skill`, then each subcommand in its own backticks.
- `vox-populi-extraction-followup-plan-2026.md:171`: "A proposed `export` subcommand of `vox skill` (`--format agentskills <id>`) flattens ...".

## AGENTS.md: one line, for the user to see before a push

Before: `- **Language enforcement (`vox stub-check`):** Network callers require ...`

After: `- **Language enforcement (`vox ci toestub-scoped <path>`):** Network callers require ...`

The rest of the line and file is unchanged. Evidence, read at `f3224498a`:

- `vox stub-check` is behind `#[cfg(feature = "stub-check")]` (`crates/vox-cli/src/lib.rs`), so the default build rejects it.
- It calls `ToestubEngine::new(config)` (`vox-cli-research/src/stub_check/mod.rs`) with no rule filter unless `--rules` is given.
- `vox ci toestub-scoped` starts the program `toestub`, which calls the same `ToestubEngine::new` with no filter unless
  `--rules` is given, and `toestub-scoped` passes none.
- `ToestubEngine::new` always loads `detectors::all_rules`. That list holds the six detectors behind the line:
  `effect_net_decl`, `pure_fn_impure`, `workflow_nondeterministic`, `id_at_boundary`, `anonymous_error`, `state_machine_unreachable`.
- Both default to the lowest reported level `warning`, and neither limits the languages, so `.vox` files are included.

This is from the source. I did not run the two commands side by side (see "Not verified").

Limits of the new command:

1. It needs the separate program `toestub`, which `scripts/setup.vox` installs. Without it, it says it was skipped and succeeds.
2. It prints how many findings there are, not where they are. Only critical findings are listed with their place, when it fails.
3. The named-errors rule reports at the lowest level (`info`), which both commands hide by default.
4. It also applies `contracts/toestub/suppressions.v1.json`, which `vox stub-check` does not.

Alternative that lists each finding with its place and needs no installed program:
`cargo run -p vox-code-audit --bin toestub -- <path>`.

## Deviations from Plan

1. **One red run for both tasks.** Task 1's commit was not run by itself. Its queued run had not started, so I
   withdrew it and ran both checks at 78e2a11cb, to save a build on a loaded machine. The Task 1 check before
   expansion was therefore skipped; the red output names the how-to page twice, as asked.
2. **`parse_documented` returns `clap::Error`, not `ErrorKind`.** The rejected value is needed to tell a complaint
   about a placeholder from a real one.
3. **`run_on_big_stack` is no longer test-only** (`command_catalog.rs`), because the check now calls it outside tests.
4. **Shared command splitting.** The prefix and shell-operator code moved out of `check_command` into `cli_tokens`.
   It now also skips cargo's own options before `--`, so `cargo run -p vox-cli --features x -- skill ...` is checked.
5. **`#` ends a command.** A shell comment after a fenced command is not part of it.
6. **`cli.md` row for `skill`** also said `ars`; changed to `default`, as for `mcp`.
7. **How-to link.** The page linked `crates/vox-orchestrator/src/mcp_tools/code_validator.rs`, which exists but is a
   14-line stub. It now links the one in `vox-orchestrator-mcp`. The prerequisites also say tool calls need `vox-orchestrator-d`.
8. **The registry path on `skill_marketplace.md`** was already right on this base.

## Not verified

- `git merge-base --is-ancestor origin/main HEAD` exits 1: `origin/main` has moved to `8881a0b68`. Not rebased, as told.
- The two AGENTS.md commands were not run on a sample file. The shell guard refused `toestub`, and I did not go round it.
- "A released `vox` includes the MCP server" and "lists no bundled skills outside the repository" come from the plan
  and 751-01. No release artifact was tested (751-08).
- Hosted CI, Windows, and the other tests of `vox-cli`.

Known limits of the check:

- It sees what the existing extractor sees. A line that starts with an environment variable (`VOX_PROFILE=x vox mcp`) is not extracted.
- After `--color <when>` the group name is not recognised.
- Client JSON that gives the command as a list (`"command": ["vox", "mcp"]`) is not read.

Still saying the commands need a feature, left alone because the plan allows nothing else on dated pages:
`skill-ecosystem-interop-research-2026-06-12.md:59` and `suite-status-audit-2026-09-21.md:68`.

## Known Stubs

None. No entry was added to `.planning/WINDOWS.md`.

## Self-Check: PASSED

All five commits are ancestors of `HEAD`, each ends with the co-author line, and the worktree is clean.
