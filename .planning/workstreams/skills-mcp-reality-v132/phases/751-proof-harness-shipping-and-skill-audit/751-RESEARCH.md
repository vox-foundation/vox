# Phase 751: Proof harness, shipping and skill audit - Research

**Researched:** 2026-12-30
**Code read at:** `origin/main` `625690c0a` (static reading only; nothing was built or run)
**Domain:** Rust CLI packaging, MCP client/server test fixtures, CI checks for docs and bundled skills
**Confidence:** HIGH for code facts, MEDIUM for anything that needs a compile (marked ASSUMED)

Marks: **VERIFIED** = read on `origin/main` (file:line). **ASSUMED** = not proven; confirm while implementing.
Short paths: `cli/` = `crates/vox-cli/`, `mcp/` = `crates/vox-orchestrator-mcp/`.

## User Constraints

No `CONTEXT.md` exists. The approved requirements hold the decisions.

### Locked decisions (REQUIREMENTS.md, STATE.md)
- "A requirement is done only when a named test drives the **production entry point** (released binary, MCP dispatch, or the chat loop with a scripted model). A unit test of a helper with no production caller does not count."
- "**[new]** items: the PR includes the test and its recorded failure against the commit before the change. **[exists]** items: already on `main`, unproven. Prove the test by deliberately breaking the code and watching it fail." "No failing test is merged; `main` stays green."
- v12.6 code is not ported unless a requirement here needs it.
- The MCP-03 security change is approved (implemented in Phase 754, not here).
- No cross-model second opinion.
- v13.1 Phases 746-748 edit some of the same files; coordinate.

### Out of scope
- v12.6's MENS spoke swapping, distillation and token-lease code.

## Phase Requirements

| ID | Description | Research support |
|----|-------------|------------------|
| PROOF-01 | Fixture MCP server (stdio and HTTP) that records every call, joined to the scripted-model harness; lands green | Q1 |
| PROOF-02 | Release `vox`, no extra flags: `skill list`, `skill add <fixture>`, `mcp` handshake + tools list; checked on the artifact | Q2 |
| PROOF-03 | Every command in skills/MCP docs and `AGENTS.md` parses; read-only ones run | Q3 |
| PROOF-04 | Grade every v12.6 requirement with a file reference | Q4 |
| QUAL-01 | CI rejects a bundled skill with an unknown tool, invalid manifest or missing file | Q5 |
| QUAL-02 | One copy of each bundled skill; each kept, fixed or dropped | Q6 |

## Project Constraints (from AGENTS.md / CLAUDE.md)

- Automation is `.vox` only; no new `.sh`/`.py`/`.ps1` under `scripts/`.
- Every new Rust `pub fn` needs an adjacent test (tdd-guard).
- Local verification is touched crates only (`cargo check -p`, `cargo nextest run -p`, `cargo clippy -p`); never `--workspace` or `--full`. Hosted CI is the gate. The machine kernel-panicked on 2026-12-30 under build load: background builds, one at a time, wrapped in `~/dev/bin/run-watched`.
- No new workspace crate edge without an owner-authorised exception (`vox ci crate-edges`). Nothing below needs one.
- Never hand-edit generated files (`command-registry.yaml` CLI rows, `*.generated.md`, `SUMMARY.md`); edit the source and regenerate.
- Secrets only via `vox_secrets`; LLM calls only through `vox_actor_runtime::llm`.
- Docs under `docs/src/` need frontmatter; do not expand the kb-facet backlog.

## Summary

Shipping (PROOF-02) is much cheaper than the roadmap's warning suggests. `vox mcp` does **not** need `populi-transport`: the only blocker is a `#[cfg]` in `cli/src/commands/mcp.rs` plus one re-export of a gated module. `ars` is an empty feature. So: add `ars` to `default`, compile `vox mcp` unconditionally, and leave the `mcp-server` feature as the optional mesh add-on. That adds **no new crates**.

Two things are worse than recorded. A released `vox mcp` forwards every `tools/call` to `vox-orchestrator-d`, which releases do not ship, so it can handshake and list but not execute. And the skill problems are five files, not two: `vox-graph`, `brainstorming` and the `v0` plugin skill also fail the proposed check.

**Primary recommendation:** five small plans: (A) ship `skill`/`mcp` + release smoke, (B) harness, (C) skill check + fixes + dedupe, (D) docs command check + doc fixes (after A), (E) v12.6 grades and keep/drop table (documents only).

## Architectural Responsibility Map

| Capability | Primary tier | Secondary | Rationale |
|---|---|---|---|
| Fixture MCP server + recorder | Test code in `mcp/` | - | Only crate that depends on `rmcp` |
| `skill` / `mcp` in releases | `cli/` features and cfg | release CI | Feature flags, not packaging YAML |
| Release artifact smoke | `cli` `ci release-build` | release workflows | One Rust step covers every target |
| Docs command check | `cli` `ci docs_cli_claims` | vox-doc-pipeline | Already runs on every PR |
| Skill check | `cli/tests/static_contracts` | vox-cli-ci | `assets` changes already select vox-cli tests |

## Standard Stack

Everything is already a dependency. **No new packages; Package Legitimacy Audit: not applicable.**

| Need | Use | Where (VERIFIED) |
|---|---|---|
| MCP server over stdio | `rmcp` 3.17.0 (`server`, `transport-io`) | `mcp/Cargo.toml:56`; requirement `3.9` at `Cargo.toml:378` |
| Fake model and fake HTTP MCP server | `wiremock` 0.6 | dev-dep `mcp/Cargo.toml:179`, `cli/Cargo.toml:287` |
| Env isolation | `serial_test` | `mcp/Cargo.toml:173` |
| Tool names | `vox_mcp_registry::TOOL_REGISTRY` | `cli/Cargo.toml:230`; generated by `crates/vox-mcp-registry/build.rs:88` |
| Skill parsing | `vox_plugin_host::skill_parser::parse_skill_md` | `crates/vox-plugin-host/src/skill_parser.rs:53` |

## Flow that the phase proves

```
scripted model (wiremock) <-- chat_message() --> agent loop --> handle_tool_call
                                                                  |
                          VOX_EXTERNAL_MCP_SERVERS --> external_mcp::connect
                                        |                         |
                          stdio fixture bin (log file)   HTTP fixture (wiremock)

release binary --> skill add <fixture> --> skill list
              \--> mcp (stdio): initialize, initialized, tools/list  [local]
                                tools/call --> vox-orchestrator-d  [NOT SHIPPED]
```

## Q1. PROOF-01 harness

### Existing scripted-model tests (all VERIFIED)
| File | What it gives |
|---|---|
| `mcp/src/chat_tools/chat/agent_loop/tests.rs` | `test_state()` :12, `plain_response_body` :78, `tool_call_response_body` :91, `model_spec` :484; `chat_message_default_path_sends_tools_bearing_request` ~:803-920 is the production path |
| `mcp/src/chat_tools/chat/message/tests.rs` | `test_state` :26, `model_spec` :62, `plain_response_body` :84 |
| `mcp/tests/it/autonomous_chat_research_test.rs` | integration test already calling `chat_message` with `ServerState::new_full(load_config())` |

**Reuse:** the helpers are private `#[cfg(test)]` unit-module code, and `CHAT_MESSAGE_ENV_LOCK` is `pub(crate)` + `cfg(test)` (`agent_loop.rs:44`). An integration test cannot import them. It can rebuild them (about 60 lines) from public API:
- `ServerState::hermetic_stub` (`mcp/src/server_state.rs:1015`, not test-gated) or `new_test` (:1102).
- Public fields `orchestrator.models_handle()` and `mcp_chat_model_override`.
- `vox_orchestrator_mcp::chat_tools::chat_message` (`message.rs:56`) and `handle_tool_call` (`lib.rs:242`; `vox_chat_message` routes at `dispatch_domains/chat_session.rs:97`).

**State and turn setup to copy** (`agent_loop/tests.rs`): `OrchestratorConfig::for_testing()`, `SessionConfig { persist: false, .. }`, a **temp** repository root (not `.`, which indexes the workspace), set `OPENROUTER_BASE_URL` and `OPENROUTER_API_KEY`, call `vox_config::snapshot::bump(&["OPENROUTER_BASE_URL"])`, register an OpenRouter `model_spec`, set the override, call `chat_message` with `json!({"prompt": ...})`. The mock also receives a background "gap analyst" request (model `openrouter/auto`); filter recorded bodies by model id.

### rmcp 3.17.0 capability
| Server transport | Works with enabled features? | Note |
|---|---|---|
| stdio | **Yes** | `server` + `transport-io`; production uses `rmcp::transport::stdio()` (`mcp/src/lifecycle.rs:81`), `VoxMcpServer` implements `ServerHandler` (`server.rs:293`) |
| streamable HTTP | **No** | missing feature `transport-streamable-http-server` (pulls server-session, server-side-http, worker pieces) |

**Do not enable the HTTP server feature.** Write the HTTP fixture as a `wiremock` responder that answers `initialize`, `notifications/initialized` (202), `tools/list`, `tools/call` with `application/json`. `received_requests()` is the recorder. No manifest or lockfile change. ASSUMED: the rmcp client accepts plain JSON replies and tolerates a refused GET stream; if not, fall back to the feature as a dev-dependency (not a new workspace edge; hakari impact unchecked).

The client uses the legacy `initialize` lifecycle (rmcp `src/service/client.rs:903-920`, read from the local registry source). The 2026-07-28 form is MCP-09, Phase 755.

### Shipping the stdio fixture
No fixture MCP server exists today: `mcp/src/external_mcp.rs` tests (:589-1000) only use unreachable `127.0.0.1:1`.

**Use a small `[[bin]]` in `mcp/`** (`test = false`, source under `tests/fixtures/` or `src/bin/`), found with `env!("CARGO_BIN_EXE_<name>")`. Cargo sets that only for `[[bin]]` targets of the same package (precedents: `crates/vox-cargo-shim/tests/*.rs`, `crates/vox-lsp/tests/cli_flags.rs`). Releases build only the four packages at `release_build.rs:31`, so it never ships. Bins cannot see dev-dependencies; `rmcp`, `tokio`, `serde_json` are normal deps.
Rejected: re-running the test binary (libtest output corrupts stdout), `harness = false` or `[[example]]` (no `CARGO_BIN_EXE_*`). ASSUMED: no contract enumerates workspace binaries; check before adding.

Pass the log-file path in `args` or config `env`: stdio launch does `env_clear` and keeps only `PATH`, `config.env`, `ENABLE_TOOL_SEARCH` (`external_mcp.rs:131` onward). Each log line is one received JSON-RPC method with params.

Server config for tests (`VOX_EXTERNAL_MCP_SERVERS`, JSON array): `name`, `command`/`args` or `url`, `allow_unpinned: true` (the pin hash helper is not exported), `egress_allowlist`, `env`. Loopback passes egress. Tool names appear as `mcp__<server>_<tool>`.

### What a green test can assert today
The only production path that contacts a server is `vox_list_mcp_servers` (`t3_wave3_tools.rs:1775-1840`): `initialize`, `initialized`, `tools/list`. `vox_call_mcp_lazy` (:1866-1893) resolves and never sends.

So Phase 751 asserts: after a chat turn where the scripted model calls `vox_list_mcp_servers`, each fixture received exactly those three methods and **zero** `tools/call`. Phase 754 flips that assertion. Add a second test that drives each fixture directly with an rmcp client and asserts `tools/call` is recorded, so the recorder itself is proven.

ASSUMED: the agent loop dispatches a tool the model names even if it was not offered (`vox_list_mcp_servers` is probably outside the chat lanes `ai`/`app`, `agent_loop.rs:~220`; dispatch is at `batch_and_eval_gate.rs:352,512`; no offered-name guard found). If it does not, the chat-turn assertion becomes "nothing reached the server", and discovery is driven through `handle_tool_call`, which the requirement rule also accepts.

**Owner:** `mcp/`, test target `it` (`mcp/tests/it/main.rs`, single binary with a hermetic `ctor` in `tests/common/mod.rs`). Env-mutating tests need `#[serial]`.

## Q2. PROOF-02 shipping

### Every cfg site (VERIFIED)
| Feature | Definition | cfg sites |
|---|---|---|
| `mcp-server` | `cli/Cargo.toml:50` = `vox-orchestrator/populi-transport`, `vox-orchestrator-mcp/populi-transport` | `cli/src/commands/mcp.rs:7,14,23,43`; `commands/mod.rs` (`pub mod mcp_server`, ~:130) |
| `ars` | `cli/Cargo.toml:102` = `[]` | `cli_dispatch/lanes.rs:105,355,359`; `cli_dispatch/mod.rs:13,416,590`; `commands/ext.rs:13,19,62,66`; `commands/mod.rs:106,137`; `latin_cmd.rs:67,73`; `lib.rs:395` (`Skill`), `:602` (`Openclaw`, hidden) |

`default = ["keyring-store","script-execution","gui"]`.

### What `populi-transport` really adds
- `vox-populi/transport` is **already in the default build**: `mcp/Cargo.toml:107` enables it unconditionally.
- `aes-gcm` is already present (`vox-secrets`).
- Enabling `mcp-server` by default would add `vox-mesh-transport`, `iroh`, `iroh-mdns-address-lookup`, `iroh-tickets`, `fs2` and iroh's third-party tree (workspace-level feature resolution of the manifests; third-party transitive size not measured).
- `vox mcp` itself needs none of it. The sole compile obstacle is `cli/src/commands/mcp_server/mod.rs:10`, which re-exports `populi_startup`, gated at `mcp/src/lib.rs:235-236`. The only runtime difference is mesh publication on start (`lifecycle.rs:59-60`).

### Options
| Option | Covers DEB / MSI / dist-verify / Docker / `cargo install` | New crates | Verdict |
|---|---|---|---|
| Add both features to `default` | yes | iroh stack | works, heavier |
| Add to `release_features()` (`release_build.rs:165`) | **no**: those paths bypass it | iroh stack | reject |
| **`ars` into `default`; drop the cfg gate on `vox mcp`; keep `mcp-server` as the mesh add-on** | yes | **none** | **recommended** |

(Removing the `ars` cfg sites entirely also works but is a larger diff that collides with nothing useful.)

Edits:
1. `cli/Cargo.toml`: `default` gains `"ars"`.
2. `commands/mcp.rs`: unconditional body; delete `run_without_mcp_server_feature_errors_with_rebuild_instruction`; ungate `profile_tests`. `commands/mod.rs`: ungate `mcp_server`. `mcp_server/mod.rs`: remove `populi_startup` from the re-export (nothing uses it). ASSUMED: it then compiles without `populi-transport`; it has only ever been built with it.
3. `command_catalog.rs:822` test `stub_commands_report_their_real_feature_gate`: update the `mcp` half.
4. `contracts/operations/catalog.v1.yaml` (~:26053): drop `feature_gate: mcp-server` for `mcp`, then regenerate `command-registry.yaml` (it is generated from the catalog, header lines 1-4). `ars` rows stay true and need no edit.
5. `cli/tests/fixtures/command_catalog_paths_baseline.txt` gains `skill/...` paths (`UPDATE_CLI_CATALOG_BASELINE=1`); `cli-command-surface.generated.md` regenerates.
6. `docs/src/reference/cli.md` (~:677-745, :992) "Not in default builds" text.
7. Keep the `mcp-server` feature: `docker-eval.yml:86` passes it. ASSUMED worth a look: `contracts/gui/coverage-exemptions.v1.yaml:26` also mentions it.

`ars` also compiles in the hidden `vox openclaw`. Tell the user; it is a surface change. `nightly.yml:126` already builds with `ars`.
Measure in the PR: stripped `vox` size before and after (from CI, not locally).

### Where the artifact is smoke-tested today
`release-binaries.yml:180` (Unix) and `:232` (Windows) run only `--version`; `build-apple` `:418` likewise; `nightly-artifacts.yml:172,185` likewise. `dist-verify` (`release-binaries.yml:737-781`) builds its **own** binary and runs `cli/tests/dist_binary_e2e.rs`, so it is not the artifact.

**Recommended:** one Rust function `smoke_vox_binary(path)` in `cli/src/commands/ci/release_build.rs`, called after the `vox-cli` package is built (the same file that gets archived). It covers every matrix target and `build-apple` with no bash/PowerShell duplication. Call the same function from a `cli/tests/it` test with `env!("CARGO_BIN_EXE_vox")` so PR CI proves it. Failing it fails the release build. ASSUMED: nightly artifacts are also produced through `release-build`; if not, add one line to its smoke steps. Rehearse with `gh workflow run release-binaries.yml --ref <branch> -f tag=v0.7.0-rc.5` (no tag or release is created); this needs the user's go-ahead as it spends runner time.

Smoke sequence, in a temp working directory:
1. `vox skill add <repo>/crates/vox-cli/tests/fixtures/smoke-skill` (a directory with `SKILL.md`; `user_install.rs:185-219`).
2. `vox skill list` contains the fixture name.
3. `vox mcp`: write `initialize`, `notifications/initialized`, `tools/list`; assert a non-empty `tools` array; close stdin and kill.

### Hermetic handshake
| Need | Setting |
|---|---|
| Home / config / data | temp `HOME` (and `USERPROFILE`), `VOX_HOME`, `VOX_DATA_DIR` |
| Database | `VOX_DB_PATH` in temp |
| Daemon | `VOX_ORCHESTRATOR_DAEMON_SOCKET=127.0.0.1:1` so a developer's running daemon cannot change `tools/list` |
| Transport | unset `VOX_MCP_HTTP_ENABLED` (if `1`, stdio is skipped) |
| Ports | none |

`initialize` and `tools/list` are answered locally; only calls go to the daemon (`mcp/src/daemon_route.rs:1-21`).

## Q3. PROOF-03 docs

### An existing gate already does most of this
`cli/src/commands/ci/docs_cli_claims.rs`, stage in `vox ci ssot-drift` (`run_body_helpers/ssot_drift.rs:495-497`), run on every PR by `vox ci pre-push --ci` (`ci.yml:257`). It checks `AGENTS.md`, agent rule files and reader-facing `docs/src` pages that have `status: current`.

Gaps (why wrong commands pass):
1. `docs/src/reference/cli.md` and `vscode-mcp-compat.md` have no `status: current`.
2. JSON `mcpServers` blocks are not extracted.
3. Parsing is approximated from the command catalog (`check_command` :138-332); registry-only commands skip flag checks.

**Recommended:** extend `docs_cli_claims::run` with a second pass over a fixed list of skills/MCP pages plus `AGENTS.md`: reuse the existing extractor (`vox-doc-pipeline/src/claims/extractor.rs`), add a small JSON extractor for `"command": "vox"` + `"args"`, and check each with the real parser `VoxCliRoot::try_parse_from` (`cli/src/lib.rs:128`). No new CI wiring. Do not just add `status: current` to `cli.md`; that pulls the whole page into the older approximate check with unknown fallout. "Read-only ones run": add `skill list`, `skill search`, `mcp --help` (and similar) to the smoke test, not to the doc gate.

Suggested page list: `how-to/how-to-mcp-vox-validate.md`, `reference/skill_marketplace.md`, `reference/cli.md`, `reference/vscode-mcp-compat.md`, `reference/capability-profiles.md`, `how-to/how-to-ai-agents.md`, `how-to/troubleshooting-faq.md`, `AGENTS.md`.

### Wrong on main
| Place | Problem |
|---|---|
| `how-to-mcp-vox-validate.md` ~:42, ~:60 | `"args": ["mcp-server"]`; must be `["mcp"]` |
| same, ~:29 | says the default build includes the MCP server (false until this phase) |
| `skill_marketplace.md` | `vox skill *` absent from default builds; bootstrap path at :87 is stale (real: `crates/vox-cli-research/src/extras/ars/registry.rs`); bundled counts do not match `SOURCES.toml` (superpowers is only `brainstorming`) |
| `cli.md` ~:677-745, :992 | "not in default builds" (becomes false) |

Also mention sites to re-read: `capability-profiles.md:71-76`, `vscode-mcp-compat.md:54`, `how-to-ai-agents.md:117`, `troubleshooting-faq.md:98`, `AGENTS.md:41`.

## Q4. PROOF-04: v12.6 first-pass grades

Source: `.planning/workstreams/skills-mcp-spokes-panel-v126/REQUIREMENTS.md` (**24** IDs, all ticked; the file is in the working tree, not on `origin/main`). Commit `5947d422b` touches 21 files. Absent from `origin/main`: the audit doc, `CapabilitiesPanel.tsx` + test, `chat-capabilities-panel.spec.ts`, `brprompts_sync.rs`, `capability_lifecycle.rs`, `spoke_telemetry_coordinator.rs`, the spokes SSOT doc.

Grades: NOM = not on main; UNR = code exists but is unreachable.

| ID | Grade | File reference | Now covered by |
|---|---|---|---|
| AUDIT-01..04 | NOM (4) | `.planning/skills-audit/ORCHESTRATOR_SKILLS_AND_SPOKES_AUDIT.md`, spokes SSOT absent | - |
| PREC-01 | NOM | no GSD-over-superpowers precedence | - |
| PREC-02 | UNR | `assets/skills/brainstorming`; chat reads an empty registry (`mcp/src/chat_tools/mod.rs:348`) | SKILL-01 |
| PREC-03 | NOM | no `BrainstormHandoff` | - |
| CTX-01 | UNR | `skill_catalog.rs:464,475,519`; injected at `chat_tools/mod.rs:371`; registry empty | SKILL-01/02 |
| CTX-02, CTX-03 | NOM (2) | no TTL leases or auto-unload | SKILL-08 |
| CTX-04 | NOM | only the tool prefix lock (`ast_slice_and_preflight.rs:26`) | - |
| SPOKE-01..03 | NOM (3) | `local_supervisor.rs:128` exists; no coordinator | out of scope |
| TELEM-01 | UNR | `vox-db/src/store/ops_skills.rs:75` has no caller | QUAL-04 |
| TELEM-02 | NOM | `EvalTask` is not an A/B harness | QUAL-03 |
| TELEM-03 | NOM | - | - |
| SYNC-01..03 | NOM (3) | `brprompts_sync.rs` absent | ECO-06 (no bridge) |
| UI-01, UI-04 | NOM (2) | no `CapabilitiesPanel` | - |
| UI-02 | NOM | `ContextWindowMeter.tsx` has no skills/mcp slices | - |
| UI-03 | NOM | `SkillsPlugins` surface exists; edit/unload not checked | SKILL-08 / ECO-04 |

Total 24: 21 not on main, 3 unreachable, 0 working. Before publishing, the executor should open each cited file once; absence grades rest on path and symbol searches.

**Where it lives:** `751-V126-CLOSEOUT.md` in this phase directory. Do not edit the v126 workstream.

## Q5. QUAL-01: the skill check

### What validates skills today (VERIFIED)
| Check | Covers | Runs in CI? |
|---|---|---|
| `vox ci agentskills-compliance` (`crates/vox-cli-ci/src/agentskills_compliance.rs:86`) | frontmatter, name, description for plugin and `assets/skills` | **No.** No workflow, pre-push or ssot-drift call |
| `cli/tests/static_contracts/vendor_skills_fixture_test.rs` | `SOURCES.toml` entries have `SKILL.md`; discovery | yes (vox-cli tests) |
| `crates/vox-plugin-catalog/build.rs:~115-145` | catalog rows' `bundle-path` has `SKILL.md` | yes (build) |
| `vox ci plugin-skill-parity` | plugin manifest `tools.exposes` == `vox-tools` (not whether tools exist) | yes (ssot-drift) |
| `scripts/audit-skill-licenses.vox` | licence files | ASSUMED not wired |

### Smallest addition
One test file, `cli/tests/static_contracts/bundled_skills_lint_test.rs`, added to that directory's `main.rs`. PR CI runs it when `assets/` changes (`crates/vox-cli-ci/src/reader_map.rs:82` lists vox-cli as a reader). All dependencies are already on `vox-cli`.

Scope: `assets/skills/*/SKILL.md` and `crates/vox-plugin-*/*.skill.md`.

1. **Manifest:** call the existing compliance logic, after changing `run()` into `run_at(root)` (it uses cwd-relative paths, so calling it from a test today passes without checking anything), plus `parse_skill_md`.
2. **Tool names:** every token `\bvox_[a-z0-9_]+\*?` anywhere in the file, including the `description`, except (a) followed by `::` and (b) equal to a crate directory name with `_` for `-` (`vox_orchestrator`). A trailing `*` must match at least one registered prefix. Registered = `TOOL_REGISTRY` names plus `tool_aliases::canonical_tool_name`. No allowlist file; reword the sentences instead. `::`-paths and crate names were the only legitimate false positives in the current corpus.
3. **Missing files:** outside fenced code, check relative markdown links, and backtick paths starting with `./`, `skills/`, `scripts/`, `references/`, `reference/`, `assets/`, `templates/`, or a subdirectory of that skill. A broader rule flags dozens of artifact names such as `STATE.md`; this one flags exactly one file today.

Mutation proof: unit cases feeding the checker a bad tool, a bad manifest and a missing link.

### What it fails on today
| Skill | Finding | Fix |
|---|---|---|
| `gsd-discuss-phase` | `vox_search_query` unregistered | replace with `vox_repo_query_text` |
| `browser-research` | `vox_browser_research` | reword (see below) |
| `vox-graph` | `vox_discover`, `vox_search` (description), `vox_graphify_*` (history note) | description names `vox_search_structural` / `vox_search_neighbors`; delete the history sentence |
| `brainstorming` | `skills/brainstorming/visual-companion.md` does not resolve | write `visual-companion.md` |
| `vox-plugin-skill-v0` (plugin) | `vox_write_file` unregistered | ASSUMED replacement `vox_apply_structured_edit`; confirm it fits |

### The two recorded cases
- **`vox_browser_research`: no tool was meant.** The text is a prohibition: "Do not invent a `vox_browser_research` tool." Reword to "There is no single browser-research tool; use the steps above."
- **`vox_search_query`: meant a repository text search.** Evidence: "Inspect codebase crates/files touched by the phase using `vox_search_query` or `rg`." The registry entry for that is `vox_repo_query_text`, "Search cataloged local repositories for text or regex matches". `vox_search_query` is a GUI Tauri command name (`crates/vox-gui/src/commands/search.rs:50`) and is not among the 446 MCP tools. Caveat: `vox_repo_query_text` is lane `platform`, so chat lanes may not offer it (matters for Phase 752, not for this check).
- Code references to the dead name: `ast_slice_and_preflight.rs:30` (frozen prefix; already lists `vox_repo_query_text`), `llm_bridge/tool_selection.rs:277`, `tool_refusal_detector.rs:38`; `gui_ops/search.rs:2` is only a comment. They match nothing, so deleting them changes no behaviour. Optional; not required by QUAL-01; `chat_tools/**` belongs to Phase 746.

## Q6. QUAL-02: copies and skill table

### Readers
| Tree | Read by |
|---|---|
| `assets/skills` | discovery (`vox-config/src/paths.rs:296-308`), plugin catalog (45 `[[skill-bundle]]` rows + `build.rs`), `vendor_skills_fixture_test`, compliance check, `vox-corpus` `extract_gsd.rs`, `vox-openclaw-runtime/src/hermes_adapter.rs:59`, `scripts/vendor-skills.vox`, `NOTICE` |
| `crates/vox-skills/skills/gsd` | `scripts/sync-gsd-skills.vox:111` only; text mentions in `antigravity-pipeline.skill.md:13`, `gsd-integration-ssot-2026.md:21`, `tauriMock.ts:457` (a string) |
| `crates/vox-skills/skills/superpowers` | `.agents/skills` symlink (`GEMINI.md:55-63`), `sync-superpowers-skills.vox`, `research_index_retirement_test.rs:36` |

No code embeds either crate tree (`install_builtins` is a no-op, `vox-skills/src/builtins.rs:14`). All 30 GSD pairs are **byte-identical**.

**Delete `crates/vox-skills/skills/gsd/`.** Then: repoint `sync-gsd-skills.vox` at `assets/skills/gsd-*/SKILL.md` (or delete the script), fix the three text mentions. **Keep** `superpowers/`: its `brainstorming` differs on purpose (Vox adaptation) and it is not a bundled skill. It is still a second `brainstorming`; ask the user whether "one copy" covers it.

Note: releases do not ship `assets/skills`; discovery finds it only when the workspace is this repo (`paths.rs:308`). That is ECO-05, Phase 753. So `skill list` on a fresh install shows no bundled skills.

### Bundled skills (proposals for the user, not decisions)
Size = `SKILL.md` bytes / directory bytes. Licences: A = Apache-2.0 anthropics/skills (`LICENSE.txt`); M-sp = MIT obra/superpowers; M-gsd = MIT open-gsd (`LICENSE.upstream`); none = no licence file and not in `SOURCES.toml` (ASSUMED Vox-authored).

| Skill | Size | Licence | Missing tool/file | Proposal and reason |
|---|---|---|---|---|
| algorithmic-art | 19769 / 59784 | A | - | drop: unrelated to coding work |
| brainstorming | 10697 / 51459 | M-sp | 1 path | fix: path |
| brand-guidelines | 2235 / 13580 | A | - | drop: Anthropic's brand |
| browser-research | 1124 / 1124 | none | 1 name | fix: reword; add to provenance |
| canvas-design | 11939 / 5554003 | A | - | drop: 5.5 MB of assets |
| claude-api | 71590 / 865778 | A | - | drop or keep: vendor-specific in a model-agnostic product |
| frontend-design | 8260 / 18434 | A | - | keep |
| internal-comms | 1511 / 22393 | A | - | drop: company-comms templates |
| mcp-builder | 9092 / 121756 | A | - | keep: on topic |
| skill-creator | 33168 / 224992 | A | - | keep: on topic (relies on another harness's tooling) |
| slack-gif-creator | 7841 / 43697 | A | - | drop: unrelated |
| theme-factory | 3124 / 144094 | A | - | drop: unrelated |
| vox-graph | 3471 / 3471 | none | 3 names | fix |
| web-artifacts-builder | 3087 / 45840 | A | - | drop: targets claude.ai artifacts |
| webapp-testing | 3913 / 22394 | A | - | keep |
| gsd-discuss-phase | 1216 / 2308 | M-gsd | 1 name | fix |
| gsd-plan-phase | 1255 / 2347 | M-gsd | - | keep: tool matches |
| gsd-execute-phase | 1276 / 2368 | M-gsd | - | keep: tool matches |
| gsd-verify-work | 1299 / 2391 | M-gsd | - | keep: tool matches |
| gsd-new-milestone | 1563 / 2655 | M-gsd | - | keep: tool matches |
| gsd-complete-milestone | 1221 / 2313 | M-gsd | - | keep: tool matches |
| gsd-progress | 1117 / 2209 | M-gsd | - | keep: tool matches |
| gsd-health | 1118 / 2210 | M-gsd | - | keep: status tool fits |
| gsd-add-tests | 1110 / 2202 | M-gsd | - | drop: only calls verify_work |
| gsd-audit-fix | 1128 / 2220 | M-gsd | - | drop: only calls verify_work |
| gsd-audit-milestone | 1142 / 2234 | M-gsd | - | drop: only calls progress |
| gsd-audit-uat | 1064 / 2156 | M-gsd | - | drop: overlaps verify-work |
| gsd-autonomous | 1247 / 2339 | M-gsd | - | drop: overlaps execute-phase |
| gsd-capture | 1086 / 2178 | M-gsd | - | drop: generic document store |
| gsd-code-review | 1108 / 2200 | M-gsd | - | drop: only lists documents |
| gsd-debug | 1134 / 2226 | M-gsd | - | drop: only stores a document |
| gsd-explore | 1083 / 2175 | M-gsd | - | drop: only reads status |
| gsd-extract-learnings | 1165 / 2257 | M-gsd | - | drop: only lists documents |
| gsd-fast | 1007 / 2099 | M-gsd | - | drop: only reads status |
| gsd-map-codebase | 1113 / 2205 | M-gsd | - | drop: list/store only |
| gsd-mvp-phase | 1099 / 2191 | M-gsd | - | drop: duplicates plan-phase |
| gsd-new-project | 1542 / 2634 | M-gsd | - | drop: duplicates new-milestone |
| gsd-next | 1123 / 2215 | M-gsd | - | drop: duplicates progress |
| gsd-pause-work | 1095 / 2187 | M-gsd | - | drop: only reads progress |
| gsd-phase | 1032 / 2124 | M-gsd | - | drop: status only, no phase editing |
| gsd-quick | 1088 / 2180 | M-gsd | - | drop: only stores a document |
| gsd-resume-work | 1095 / 2187 | M-gsd | - | drop: only reads status |
| gsd-ship | 1123 / 2215 | M-gsd | - | drop: "prepare for merge" mapped to complete_milestone |
| gsd-spec-phase | 1235 / 2327 | M-gsd | - | drop: only stores a document |
| gsd-validate-phase | 1086 / 2178 | M-gsd | - | drop: duplicates verify-work |

All GSD skills also end with Vox-internal boilerplate ("parse cleanly via `vox_orchestrator::planning::gsd`"), useless outside this repo. Their `vox gsd <verb>` lines do correspond to `PlanCmd` variants.

Plugin skills (shipped as plugins, not in the catalog's skill bundles): compiler, git, memory, orchestrator, populi, rag, testing, testing-validate are clean; `v0` needs the fix above.
Not bundled (crate tree, superpowers): antigravity-pipeline, brainstorming, deep-research (mentions the retired `research-index.md` only to forbid editing it), delegate-gemini, nushell-structured-shell (`term_run` is unregistered), research.

Dropping a skill means changing all of: the directory, `SOURCES.toml`, its `catalog.toml` row, `GSD_SKILLS` in `vendor_skills_fixture_test.rs`, `contracts/capabilities/capability-index.v1.json` (regenerate), `NOTICE` if a source empties. The fixture test requires `gsd-new-milestone` and `brainstorming` to stay.

## Q7. Collisions with v13.1 (746-748)

From `axis-chat-ddd-isolation-v131/ROADMAP.md` (working tree).

| File 751 may touch | Also touched by | Handling |
|---|---|---|
| `contracts/operations/catalog.v1.yaml` + generated registry | **747** (atomic sync wave) | one-line edit; rebase and regenerate, never merge generated output by hand |
| `mcp/tests/it/main.rs` | 746 (ASSUMED, adds integration tests) | one `mod` line |
| `mcp/src/chat_tools/**` (only for the optional dead-name cleanup) | **746** | skip or do last |
| `mcp/src/t3_wave3_tools.rs` | **746** | 751 only reads it |
| `vox-gui/ui/e2e/lib/tauriMock.ts` (string only) | 750 | trivial |

751 needs no change to `dispatch.rs`, `input_schemas/**` or `server_state.rs`. No 746-748 commit was found on `origin/main` (ASSUMED not merged).

## Closest existing code to copy

| New file or function | Copy from |
|---|---|
| chat-turn + fixture test (`mcp/tests/it/`) | `agent_loop/tests.rs` (`test_state`, response bodies, default-path test) |
| stdio fixture bin | `mcp/src/server.rs:293` (`ServerHandler`) and `lifecycle.rs:81` (stdio serve) |
| HTTP fixture | the wiremock model mock in the same tests file |
| `smoke_vox_binary` | `cli/tests/dist_binary_e2e.rs` |
| PR-level smoke test | `cli/tests/it/*` using `CARGO_BIN_EXE_vox` |
| bundled skill lint | `static_contracts/vendor_skills_fixture_test.rs` + `agentskills_compliance.rs` |
| docs pass | `commands/ci/docs_cli_claims.rs` and its unit tests |

## Don't Hand-Roll

| Problem | Use instead |
|---|---|
| Frontmatter parsing | `parse_skill_md`, existing compliance functions |
| Tool name list | `TOOL_REGISTRY`, not a YAML regex |
| Command extraction from docs | `vox-doc-pipeline` claims extractor |
| Command parsing | the real clap `VoxCliRoot` |
| MCP stdio framing | `rmcp` |

## Code Example: fixture server config (values from `external_mcp.rs`)

```json
[{"name":"fx","command":"/path/from/CARGO_BIN_EXE","args":["--log","/tmp/x.jsonl"],
  "allow_unpinned":true}]
```
Set as `VOX_EXTERNAL_MCP_SERVERS`; the HTTP variant replaces `command`/`args` with `"url"`.

## Common Pitfalls

1. **Checks that pass vacuously.** `agentskills_compliance::run()` uses cwd-relative paths. Assert a non-zero file count.
2. **Editing vendored skills.** `vendor-skills.vox` removes and recopies each listed skill from upstream, undoing local fixes. The new check catches the regression; note local patches in `SOURCES.toml`. The GSD `pin` is not a commit hash, so treat those skills as Vox-maintained.
3. **Pin drift.** `catalog.toml` pins `algorithmic-art` to `5754626...`, `SOURCES.toml` says `b29e7cf...`.
4. **Clap stack depth.** The command catalog is built on a large stack (`run_on_big_stack`); do the same for `try_parse_from` in tests.
5. **Developer state leaking in.** Real `HOME` skills, a running daemon or `~/.vox` change `skill list` and handshake output.
6. **Env-var races.** `OPENROUTER_*` and `VOX_EXTERNAL_MCP_SERVERS` are process-global; use `#[serial]`.
7. **Windows smoke.** The binary is `vox.exe`; kill the `mcp` child explicitly.
8. **Hiding the daemon gap.** A handshake-and-list test passes while every tool call fails on the artifact.

Runtime State Inventory: not applicable (no rename or data migration).

## Security Domain

| Area | Applies | Note |
|---|---|---|
| V4 Access control | yes | Releases will newly expose an MCP server (stdio only here) and `vox skill add`. Forwarded calls are marked agent-origin (`daemon_route.rs`). External-call gating is Phase 754 |
| V5 Input validation | yes | `skill add` from git already rejects `-`, `ext::`, `file::`, `fd::` (`user_install.rs:196-201`); keep the smoke fixture local |
| V2/V3 | no | no auth or sessions change |
| V6 Crypto | no | no new crates, so no new TLS provider (a reason not to enable iroh by default) |

Threats: a repo-supplied `.vox/skills` entry is loaded without a trust prompt (SKILL-07, Phase 752); enabling `vox skill` in releases makes that reachable sooner. Mention it to the user.

## Environment Availability

No new external tools or services. Building `vox-cli` and `vox-orchestrator-mcp` tests locally is heavy; prefer CI for anything beyond `cargo check -p`.

## Validation Architecture

| Req | Proof | Command | Runs |
|---|---|---|---|
| PROOF-01 | chat turn + stdio/HTTP fixtures record exactly `initialize`, `initialized`, `tools/list`, no `tools/call`; direct-client test records `tools/call` | `cargo nextest run -p vox-orchestrator-mcp --test it mcp_fixture` | local targeted, PR CI |
| PROOF-02 | `smoke_vox_binary` via `CARGO_BIN_EXE_vox` | `cargo nextest run -p vox-cli --test it release_smoke` (ASSUMED module name) | PR CI |
| PROOF-02 | same function on the built artifact | inside `vox ci release-build` | release workflow (and rehearsal) |
| PROOF-03 | doc command pass; unit case with `args: ["mcp-server"]` must fail | `cargo nextest run -p vox-cli docs_cli_claims`; `vox ci ssot-drift` | PR CI |
| PROOF-03 | read-only commands run | part of the smoke test | PR CI, release |
| PROOF-04 | 24 graded rows, each with a file reference | document review | n/a (no automated test is meaningful) |
| QUAL-01 | lint test + three negative cases | `cargo nextest run -p vox-cli --test static_contracts bundled_skills` (ASSUMED target name; check `cli/Cargo.toml`) | local, PR CI |
| QUAL-02 | existing `vendor_skills_fixture_test` passes after dedupe; add "no `gsd/` under `crates/vox-skills/skills`" assertion | same target | PR CI |

Framework: cargo nextest (`.config/nextest.toml`); existing infrastructure suffices. Wave 0: the smoke-skill fixture directory and the fixture bin.
Required red evidence for [new] items: PROOF-02 smoke fails on `625690c0a` (`vox skill` unknown, `vox mcp` refuses); QUAL-01 lint fails on the five skills above; PROOF-03 fails on `mcp-server`; PROOF-01 has no "before" behaviour to fail, so record it failing with one expected method removed or the fixture not configured.

## Assumptions Log

| # | Assumption | Risk if wrong |
|---|---|---|
| A1 | `mcp_server` module compiles without `populi-transport` | small extra cfg fix |
| A2 | rmcp HTTP client works against a JSON-only wiremock server | add the rmcp server feature in dev-deps |
| A3 | agent loop dispatches non-offered tool names | chat-turn assertion changes shape |
| A4 | no contract enumerates workspace binaries | extra registration for the fixture bin |
| A5 | nightly artifacts go through `release-build` | add smoke line to `nightly-artifacts.yml` |
| A6 | binary size growth is small without iroh | report measured numbers |
| A7 | `browser-research` and `vox-graph` are Vox-authored | licence record needed |

## Open Questions (RESOLVED)

Answered or assigned in `751-CONTEXT.md`: question 1 in D-03 (waiting for the user), question 2 in D-08 and D-09 (waiting for the user), question 3 in D-07, question 4 in D-02.

1. **Releases do not ship `vox-orchestrator-d`.** It is not in `RELEASE_PACKAGES`, and `vox mcp` sends every tool call to it (found next to the binary, in `~/.vox/bin` or on `PATH`: `vox-cli-core/src/daemon_ipc/orchestrator_daemon_ensure.rs:118-215`). PROOF-02 as written (handshake + list) passes; a user's first tool call fails; PROOF-05 will likely find it. Options: (a) add the daemon to the release packages in this phase (larger build, new artifact), (b) have `vox mcp` run tools in-process when no daemon exists (reverses a deliberate unification), (c) record it as a known gap for a later phase. Recommendation: (a) if the milestone means "usable"; otherwise (c), stated in the docs.
2. **Keep or drop** the skills in Q6, and does "one copy" include the Vox-adapted `brainstorming` in the crate tree?
3. **Do plugin skills count as bundled?** Recommendation: yes; it costs one extra glob and one fix.
4. **`vox openclaw` comes with `ars`.** Acceptable as a hidden command?

## Sources

- `git show` / `git grep` on `origin/main` `625690c0a` (HIGH).
- `rmcp-3.17.0` source in the local Cargo registry (HIGH).
- v13.2 and v13.1 planning files in the working tree.
- No web sources; the research-plan seam was not needed.

**Valid until:** about 2027-01-06, or sooner if 746/747 merge.
