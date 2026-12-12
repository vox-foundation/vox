BASE=dd3d4c65f6d8446cc74beaa3fb024f195562ae55

---
phase: 664-local-first-prediction-engine
plan: 09
subsystem: tauri-predict-commands-reference-page-and-live-smoke
tags: [tauri, newest-wins, command-manifest, ipc-wrappers, ssot-page, live-smoke, mutation-proof]
status: complete
requires:
  - phase: 664-local-first-prediction-engine
    provides: "664-04/08 tools and DTOs, 664-05 supersede registry and serve cancel, 664-06 tiers, 664-07/08 gate and recorded result"
provides:
  - "vox-gui commands::predict: predict_complete, predict_status, predict_feedback with a client-side Tracker (newest-wins, stale replies reported superseded)"
  - "deadline_for_tool arm (8 s) for vox_predict_complete; never auto-retried"
  - "contracts/gui/command-backends.v1.yaml rows for predict and the previously missing mens_cell_scorecard"
  - "transport.ts predictComplete, predictStatus, predictFeedback with typed DTOs; tauriMock cases; a Vitest case for the three shapes"
  - "docs/src/architecture/local-first-prediction-engine-ssot-2026.md (the engine reference page) and a where-things-live row"
  - "tests/predict_live_smoke.rs: opt-in live smoke over PredictDeps::production() with a real-serve supersede step"
affects: []
requirements-completed: []
actuals:
  tokens: 13200
  tasks: 3
  commits: 3
plan_head_before: dd3d4c65f6d8446cc74beaa3fb024f195562ae55
plan_head_after: 3689334a0efa816b58cfd69cfaca4442ec948238
tech-stack:
  added: []
  patterns:
    - "Client newest-wins: one id counter, a watch channel per (session, kind), select between the daemon call and 'a newer id exists', plus a post-reply staleness check"
key-files:
  created:
    - crates/vox-gui/src/commands/predict.rs
    - crates/vox-orchestrator-mcp/tests/predict_live_smoke.rs
    - docs/src/architecture/local-first-prediction-engine-ssot-2026.md
  modified:
    - crates/vox-gui/src/commands/mod.rs
    - crates/vox-gui/src/main.rs
    - crates/vox-gui/src/remote/calls.rs
    - crates/vox-gui/ui/src/transport.ts
    - crates/vox-gui/ui/e2e/lib/tauriMock.ts
    - crates/vox-gui/ui/e2e/lib/tauriMockRich.test.ts
    - contracts/gui/command-backends.v1.yaml
    - contracts/index.yaml
    - docs/src/architecture/where-things-live.md
key-decisions:
  - "Request ids come from one global counter, so they strictly increase per (session, kind) and never repeat after a key's entry is removed; the plan said 'per-key sequence number', the property tested is the same (second id > first id)"
  - "The command module carries its tests in the same file (481 non-blank lines, under the 500 Error line, over the 400 Warning line); splitting would need a manifest row for the extra file"
  - "The smoke test prints the stop_cancelled delta and asserts only the deterministic parts"
---

# Phase 664 Plan 09: Tauri commands, reference page and live Mac smoke Summary

The desktop console can now ask for predictions, read the engine's status and report accepted or dismissed counts through three Tauri commands that reach the MCP tools through the daemon backend. A newer call for the same session and kind supersedes the older one on the client. A live run on this Mac with the real Qwen3.5-0.8B base measured a tier, produced a prediction for every kind, and exercised a real-serve supersede step.

**Read this first: the predictions are not shown to be good.** The gate is open only because the floor is record-only. The recorded pass rates are `next_prompt` 3/30 (0.100) and `live_ghost` 2/30 (0.067); `reply_chips` is 13/30 (0.433). They come from 30 items per kind, written by a language model with no independent human review, measured on one machine (Apple M5 Max, Metal only). CUDA and CPU are unmeasured. The SSOT page, the status surface and this summary state the rates with `n` and the echo baseline and do not describe them as validated quality.

## Commits

| Task | Commit | What |
| ---- | ------ | ---- |
| 1 (tracer) | `dd51cb31b` | `commands::predict` (three commands, Tracker), `deadline_for_tool` arm, `generate_handler!` and `mod.rs` wiring, manifest rows `predict` and `mens_cell_scorecard` |
| 2 | `c1a7a0548` | `transport.ts` wrappers, mock cases and Vitest case, reference page, where-things-live row, contracts index row |
| 3 | `3689334a0` | `tests/predict_live_smoke.rs` (ignored by default) |

`commits:` is measured: `git rev-list --count $BASE..HEAD` = 3 before this docs commit.

## Tests (run in this worktree)

| Command | Result |
| ------- | ------ |
| `cargo nextest run -p vox-gui --bin vox-gui predict` | 11 passed (10 in `commands::predict::tests`, 1 in `remote::calls::tests`) |
| `cargo nextest run -p vox-cli-ci gui_command_backends` | 6 passed, including `repository_manifest_is_consistent` over the real manifest, `commands/` directory and surface registry |
| `pnpm exec vitest run e2e/lib/tauriMockRich.test.ts` | 6 passed (1 new: `prediction command mocks (Phase 664)`) |
| `pnpm typecheck` (`tsc --noEmit`) | exit 0 |
| `cargo nextest run -p vox-orchestrator-mcp --test predict_live_smoke` | 1 passed, 1 skipped (the live test shows as skipped/ignored in the default run) |
| Doc lint `target/debug/vox-doc-pipeline --lint-only --paths architecture/local-first-prediction-engine-ssot-2026.md` (and for `where-things-live.md`) | "lint complete - no hard errors" (the plan's `--paths docs/src/...` form is rejected by the tool, which resolves paths under `docs/src`) |

Red evidence: the Rust tests, the Vitest case and the live smoke were written together with the code (no separate red run), so the red evidence is the mutation proofs below; the Vitest case would also fail against a missing mock (the mutation 7 below removes `status`).

### Gate sweep (each command run once, sequentially, in this worktree)

| Gate | Result |
| ---- | ------ |
| `cargo check -p vox-orchestrator-mcp` / `-p vox-ml-cli` / `-p vox-populi --features mens` / `-p vox-telemetry` / `-p vox-gui --tests` | all exit 0 (pre-existing unused-import warnings in vox-ml-cli) |
| `-p vox-populi --features mens predict` | 118 passed |
| `-p vox-telemetry predict` | 16 passed |
| `-p vox-orchestrator-mcp --lib predict capture_exempt` | 142 passed |
| `--test predict_engine` | 23 passed |
| `--test predict_egress` | 18 passed (4 timing tests failed the first try and passed on retry under load; the same load sensitivity noted since 664-05) |
| `--test predict_sets` / `predict_recorded` | 8 / 4 passed |
| `--test predict_tier --test predict_bench --test predict_telemetry --test predict_gate --test predict_core_golden` | 31 passed |
| `-p vox-ml-cli --features gpu serve::` | 82 passed |
| `-p vox-ml-cli --features gpu predict_bench predict_eval` | 36 passed |
| `-p vox-orchestrator predict` | 24 passed |
| `vox ci operations-verify`, `command-sync`, `config-registry-parity`, `gui-catalog-parity`, `contracts-index`, `gui-command-backends` | NOT RUN: no `vox` binary with the `ci` subcommand exists in this worktree (the only `target/debug/vox` is a minimal build that rejects `ci`). `contracts-index` was read statically: it only checks that every listed path exists and the index validates, so a missing row is not flagged. `gui-command-backends` is covered by the `vox-cli-ci` test above. The other four are left to the hosted `ssot-drift` job and its autoregen step. No generated file was edited by hand (`git diff --name-only $BASE..HEAD` has no `*.generated.md`, `capability-index.v1.json` or `model-manifest.generated.json`). |

## Mutation proofs

Each: marker count 1 while applied, 0 after restore, restore byte-identical (`shasum` match), run through `cargo nextest run -p vox-gui --bin vox-gui predict` (or the named runner).

| # | Mutation | Failing test |
| - | -------- | ------------ |
| 1a | `is_superseded()` always false (stale reply no longer reported) | `commands::predict::tests::a_reply_that_arrives_after_a_newer_registration_is_reported_superseded` |
| 1b | the `newer()` comparison can never be true | `commands::predict::tests::a_newer_call_supersedes_the_older_one_and_drops_its_backend_request` (5 s timeout) |
| 2 | the `select!` arm for "newer exists" replaced by `pending()` (equivalent to a plain await of the backend) | the same test as 1b: the older caller never returns until its backend does. 1b and 2 are two sites with one covering test. |
| 3 | tracker keyed by session only (kind dropped from the key) | `other_sessions_and_other_kinds_do_not_supersede` and `a_reply_that_arrives_after_a_newer_registration_is_reported_superseded` |
| 4 | the `deadline_for_tool` arm removed | `remote::calls::tests::predict_complete_gets_a_short_deadline_and_is_never_auto_retried` |
| 5 | `predict` row removed from the manifest | `gui_command_backends::tests::repository_manifest_is_consistent` ("predict: crates/vox-gui/src/commands/predict.rs is not classified") |
| 5b | `mens_cell_scorecard` row removed | the same test ("mens_cell_scorecard ... is not classified") |
| 6 | `feedback_impl` accepts any outcome | `commands::predict::tests::feedback_rejects_anything_but_accepted_or_dismissed_before_any_call` |
| 7 | mock `predict_complete` returns no `status` | Vitest `prediction command mocks (Phase 664) > returns a well-formed DTO ...` ("expected undefined to be 'ok'") |
| 8 | `data_dir_is_isolated` always true | `predict_live_smoke::the_isolation_and_loopback_checks_reject_unsafe_values` |
| 9 | `is_loopback` always true | the same test |

The plan's Task 3 mutation ("treat `refused` as success in the live test") was **not run**: the live test only fails on a refusal when the server cannot serve, and with the server down the test already fails earlier (the benchmark never measures), so the mutated and unmutated runs do not differ on any run I could set up. Mutations 8 and 9 prove the two guard functions instead.

## Live smoke on this Mac (real run, not mocked)

Setup: `vox-ml-cli mens serve` of the cached Qwen3.5-0.8B base (`Qwen/Qwen3.5-0.8B@2fc06364...`, Metal plugin from `target/vox-plugins-664`), host `127.0.0.1` port `18437`, started by this plan as a background process with **pid 77402** and stopped by `kill 77402` (confirmed gone, port closed). The test ran with `VOX_PREDICT_SMOKE=1`, `VOX_PREDICT_LOCAL_ENDPOINT=http://127.0.0.1:18437` and `VOX_DATA_DIR` a fresh directory under `target/`; it refuses any other data directory. Three runs were made (the first printed less; the second added request counts; the third added the stop-reason breakdown). Host load average was about 8 at the start. Numbers below are from run 3 unless stated:

- First call on the fresh host: `refused`, reason `tier_unmeasured` (a benchmark started).
- Measured after about 25 s (runs 1 to 3: 27.7 s, 27.2 s, 25.4 s). Run 3: `tier` `local-live`, `tier_reason` `measured`, measurement `live_p95_ms` 64, `turn_end_p95_ms` 168, `n` 20 (runs 1 and 2: live p95 61 and 77). Budgets in the status: live 280 ms, turn-end 1388 ms. `endpoint_source` `configured`, `sharing_verdict` `dedicated` (equals the tracked tiers file, asserted).
- Offline rates in the status (from the tracked file, n = 30 each): next_prompt 3 passed (0.100, echo 0.033), live_ghost 2 (0.067, echo 0.000), reply_chips 13 (0.433, echo 0.167).
- Per kind, all three enabled, all answered `ok` by `local` at tier `local-live`. Whole-request latency: next_prompt 434 ms (33 chars), live_ghost 747 ms (17 chars), reply_chips 785 ms (3 chips). Runs 1 and 2: next_prompt 497 and 485, live_ghost 914 and 783, reply_chips 816 and 831 ms. These are whole-request times, not time to first token; live_ghost is close to its 1000 ms engine deadline, and the measured p95 TTFT (the tier basis) is a different, much smaller number.
- Supersede step (the real-serve delta check): two overlapping `vox_predict_complete` calls for one session and kind, request ids 1 then 2. The server showed an active request before the second began (`server_showed_active_request_before_newer=true`). Older call returned `superseded`, newer `ok`. `requests_total` before 146, after 148 (both requests reached the server). `stop_cancelled` **before 0, after 0, delta 0**. Stop reasons: `eos` 118 to 120, `max_tokens` 28 to 28, `cancelled` 0 to 0. So the superseded request's generation on the server ended with `eos`, not `cancelled`: the generation is short (one line) and had finished before the dropped connection could stop it, which is the "prefill is uninterruptible, delta can legitimately be zero" case. This run therefore does **not** demonstrate a supersede-driven cancel on the real server.
- Separate ad hoc check (not part of the test): a streaming request with `max_tokens` 256 against the same serve, cut after 1 s by the client, moved `cancelled` from 0 to 1 within 3 s. So the real serve does count a client disconnect during a long generation as `stop_cancelled`; the predict engine's short generations are simply too short to be caught by it.

The first-call refusal, the measured tier, per-kind local answers and the supersede status are asserted by the test; the `stop_cancelled` values are printed and not asserted.

## The reference page

`docs/src/architecture/local-first-prediction-engine-ssot-2026.md` has valid frontmatter (title, description, category, topic `model-routing`, domain `orchestration`, authorship `llm-assisted`, `authorship_model` `claude-sonnet-5-5`, no `human_attested_by`, no `last_updated`), the `kb:summary` block, and states kinds and caps, tier rule and tracked budgets, the gate rule and the recorded rates (with the weak-rate caveat, n = 30, LLM-authored sets, Metal-only), cloud rule and the two keys, privacy rules and the capture exemption, telemetry vocabulary, the cancellation chain, the sharing verdict and default endpoint, and the file map. All 20 files in its file map exist. Spot-checks against sources: live budget 280 ms (`predict-latency-tiers.v1.yaml` `live_p95_ttft_ms`), `next_prompt` 3 of 30 (`predict-offline.v1.json` entry `passed: 3, n: 30`), sharing verdict `dedicated` and endpoint `http://127.0.0.1:11436` (same tiers file; also the receipt's `decisions.sharing`). `git status --short docs/src/SUMMARY.md docs/src/feed.xml` is empty.

## Hit-every-surface checklist

| # | Surface | Status |
| - | ------- | ------ |
| 1 | Entry points | Done. CLI: `vox mens predict-bench` and `vox mens predict-eval` (plans 01, 07); Tauri: `predict_complete`, `predict_status`, `predict_feedback` in `crates/vox-gui/src/commands/predict.rs`, registered in `main.rs` and `commands/mod.rs`; MCP: the three `vox_predict_*` tools (plans 04, 08) |
| 2 | Clients | Done for the IPC layer: `predictComplete`, `predictStatus`, `predictFeedback` in `crates/vox-gui/ui/src/transport.ts` with mocks. The composer that calls them is Phase 665 (not built here) |
| 3 | Providers / adapters | Done in earlier plans: `SelectionIntent::chat_predict()` and the private predict candidate registry (`crates/vox-orchestrator/src/models/select_predict.rs`, `registry/predict_candidate.rs`), the model-agnostic dispatch site |
| 4 | MCP / agent reachability | Done (plans 04, 08): tools registered, dispatched, capture-exempt, covered by `predict_engine` and the e2e tests; the Tauri commands reach them through `call_tool` |
| 5 | Contracts | Done: `command-backends.v1.yaml` (two rows), `contracts/index.yaml` (`telemetry-predict-event-v1-schema`), earlier plans' tiers, offline, prompts, suites and telemetry schema rows. Generated registries are not regenerated here (see "Not verified") |
| 6 | Reverse / error states | Done: the 18 refusal slugs of `Refusal::ALL` (gate, tier, privacy, route, model, draft, local failure, timeout, cloud denied), `superseded`, `empty`; the Tauri layer passes them through unchanged and turns a backend error into a string naming the tool |
| 7 | Connection modes | Local daemon and remote daemon go through the same `BackendCalls::call_tool` (`deadline_for_tool` applies in both); MCP-only clients use the tools directly. Remote mode was not exercised live |
| 8 | Docs | Done: the reference page and the `where-things-live.md` row |

## Final per-plan evidence table

| Plan | Commit | The one command whose pass proves it (result in this worktree) |
| ---- | ------ | ------ |
| 01 | `acf139e32` | `cargo nextest run -p vox-populi --features mens predict` (118 passed; includes the tiers recomputation) |
| 02 | `d16630278` | `cargo nextest run -p vox-orchestrator predict` (24 passed) |
| 03 | `0ecbb6032` | `cargo nextest run -p vox-orchestrator-mcp --test predict_egress` (18 passed, 4 flaky on first try) |
| 04 | `c9c3caf41` | `cargo nextest run -p vox-orchestrator-mcp --test predict_engine` (23 passed) |
| 05 | `1033c7305` | `cargo nextest run -p vox-ml-cli --features gpu serve::` (82 passed) |
| 06 | `ea3b1df2b` | `cargo nextest run -p vox-orchestrator-mcp --test predict_tier --test predict_bench --test predict_telemetry --test predict_gate --test predict_core_golden` (31 passed) |
| 07 | `b7822b470` | `cargo nextest run -p vox-ml-cli --features gpu predict_bench predict_eval` (36 passed) |
| 08 | `2d986d85b` | `cargo nextest run -p vox-orchestrator-mcp --test predict_recorded` (4 passed) and `--lib predict capture_exempt` (142 passed) |
| 09 | `dd51cb31b`, `c1a7a0548`, `3689334a0` | `cargo nextest run -p vox-gui --bin vox-gui predict` (11 passed) plus the live smoke above |

## Deviations from Plan

**1. [Rule 3 - Blocking] Fresh-worktree build prerequisites were stubbed, not built.** `vox-gui` needs the Tauri sidecar files `target/release/vox-aarch64-apple-darwin` and `target/release/vox-ml-cli-aarch64-apple-darwin` and a `ui/dist` folder. Building the real `vox` release binary and the UI bundle was out of proportion for a check/test build, so I copied the existing `vox-ml-cli` release binary to both sidecar names and wrote a one-line `crates/vox-gui/ui/dist/index.html` (all gitignored, nothing committed), and ran with `VOX_GUI_SKIP_SIDECAR_AUTOBUILD=1`. `tauri-build` accepted them, so `cargo check` and `cargo nextest run` for `vox-gui` ran for real, but the resulting binary must never be treated as a bundle. `pnpm install --offline --frozen-lockfile` populated `ui/node_modules` (ignored) so Vitest and `tsc` ran.

**2. [Rule 1 - plan wording] Request ids.** The plan says `request_id` equals the per-key sequence number. Ids come from one global counter (strictly increasing per key, never reset), which cannot regress against the backend registry after an entry is removed. The tested property (second id greater than first) holds.

**3. [Rule 1 - plan wording] Doc lint command.** `cargo run -p vox-doc-pipeline -- --lint-only --paths docs/src/...` is rejected ("did not match any file": paths resolve under `docs/src`). Passing `architecture/local-first-prediction-engine-ssot-2026.md` works.

**4. `contracts/index.yaml` row added although no gate asked.** The research-trial schema has no row and `contracts-index` only validates listed paths, so the plan said to add only if the gate asks; the gate was not runnable, and the plan also says to register files this phase added, so one row was added for `contracts/telemetry/predict-event.v1.schema.json`. The S1 receipt and the per-kind offline report files were not indexed.

**5. Live test assertions are looser than the plan sentence.** The plan says an enabled kind returns `ok`/`local`. The test accepts `ok`/`local`, a `tier_off` refusal or `empty`, because a host that measures slow (or a ghost on a `local-turn-end` host) is a correct refusal, not a failure. On this Mac all three were `ok`/`local`.

**6. `fmt-fix` pre-commit hook** reordered `commands/mod.rs` (`policy`, `predict`, `preferences` order) in the commit; no other file changed after staging.

No auth gates. No package installs. No `Cargo.toml`, `Cargo.lock` or `contracts/ci/crate-edges.allow.v1.json` change (`git diff --stat $BASE..HEAD` for them is empty). Nothing under `mens/data/`, `.vox/` or `review-bundle/` committed; no GUI screenshot capture was run.

## Known Stubs

None in the code added here. (The UI that consumes the commands is Phase 665, by design.)

## Threat Flags

None. The three commands take typed fields only, no cloud argument (`no_command_signature_can_carry_a_cloud_setting` scans the source), validate kind and outcome before any call, and pass only the closed DTOs. The live test refuses any data directory not under `target/` and any non-loopback endpoint.

## Not verified (stated, not hidden)

- `vox ci operations-verify`, `command-sync`, `config-registry-parity`, `gui-catalog-parity`, `contracts-index` were not run (no `vox` binary with `ci` at this commit). The hosted `ssot-drift` job and its autoregen step own them.
- The Tauri commands were not run inside a live Tauri window or against a real daemon; they are tested over `FakeBackend` and a gated test backend. The real daemon path (`deadline_for_tool` use in `Backend::call_tool`) is unchanged code.
- Remote-daemon mode was not exercised.
- A real-serve supersede-driven `stop_cancelled` was not observed (delta 0, see above); the serve-side cancel itself was observed by the separate long-generation check.
- The Task 3 mutation (refused treated as success) was not run (reason above).
- Playwright e2e and review-bundle screenshots were not run (the plan forbids screenshot capture; no new surface exists).

## Owner decisions (carried forward)

1. Whether a record-only floor is acceptable for default-on given 3/30 and 2/30: keep it for the alpha; decide a minimum rate or echo-margin before Phase 665 turns anything on by default.
2. Whether to commission an independent human review of the 120 gate items before anyone quotes the rates as quality.
3. Whether to try a few-shot prompt or a stronger local model for `next_prompt` and `live_ghost` (a new prompt version and a new recorded result).
4. Whether the request-id design should be per-key counters (as the plan wording) or the global counter used here.
5. `live_ghost` whole-request time (747 to 914 ms in the live runs) is close to its 1000 ms engine deadline although the tier measured p95 TTFT at 61 to 77 ms; Phase 665 should decide whether the live ghost budget needs to be about the whole request rather than TTFT.

## Self-Check: PASSED

Commits `dd51cb31b`, `c1a7a0548`, `3689334a0` are on `feat/v117-harness-gates`; `grep -rl MUTATION-MARKER crates contracts docs` finds nothing; the three created files exist; the 20 files named in the reference page exist; no home-directory path string in the tracked files this plan added or changed (grep run, none found); serve pid 77402 stopped.
