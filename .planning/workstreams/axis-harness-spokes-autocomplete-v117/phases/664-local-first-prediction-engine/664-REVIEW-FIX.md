---
phase: 664-local-first-prediction-engine
fixed_at: 2026-12-12T00:00:00Z
review_path: .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/664-local-first-prediction-engine/664-REVIEW.md
iteration: 1
findings_in_scope: 9
fixed: 9
skipped: 0
status: all_fixed
---

# Phase 664: Code Review Fix Report

**Fixed at:** 2026-12-12
**Source review:** `664-REVIEW.md`
**Iteration:** 1

**Summary:**
- Findings in scope: 9 (WR-01 to WR-07, plus the info items IN-03 and IN-04 the coordinator pulled in)
- Fixed: 9
- Skipped: 0
- Left open on purpose (out of scope): IN-01, IN-02, IN-05, IN-06, IN-07, IN-08, IN-09, IN-10, IN-11

Verification ran in the main worktree checkout, not in an extra throwaway git worktree. The
machine was under very heavy load (load average 50 to 145) for most of the run, which is why a few
timing tests are noted below.

How each fix was proven. For every fix a test was written that fails without it, and the fix was
then removed again by a scripted mutation (one edit that adds a marker exactly once, run the
tests, restore from a copy, confirm the marker count is 1 while applied and 0 after, and that the
file hash is byte-identical to before). Nothing was committed while a mutation was applied: the
marker count over `crates`, `contracts`, `docs`, `docs-astro` and `scripts` was 0 before every
commit. (`.planning` is excluded from that count because older plan documents already quote the
marker word.)

## Fixed Issues

### WR-01: loopback predicate wider than the egress layer's

**Commit:** `b55197d14`
**Files:** `vox-llm-egress/src/wire.rs`, `vox-llm-egress/src/lib.rs`, `vox-actor-runtime/src/llm/mod.rs`, `vox-orchestrator-mcp/src/predict/route.rs`, `vox-ml-cli/.../predict_bench.rs`, `predict_eval.rs`, `predict_bench_tests.rs`
**Fix:** the egress layer's own `is_loopback_http_url` is now public and re-exported through
`vox-actor-runtime` (no new crate edge). The engine's `is_loopback_base_url` requires that
predicate AND a real URL parse with scheme http, no userinfo and a host in `127.0.0.1`,
`localhost`, `[::1]`. The benchmark and eval gates use the same test, and their HTTP clients are
built no-proxy and no-redirect (`loopback_client`).
**Tests:** `127.1`, `0x7f.0.0.1`, decimal address, expanded IPv6, a backslash-userinfo trick,
`user@`, `user:pw@`, `:pw@`, a trailing-dot host, lookalike hosts; a redirect test and a proxy test
for the measurement client. Route tests were run red before the fix (two failed on `127.1`).
**Mutations:** dropping the egress predicate (route and bench gates), the username check, the
password check, the host check, `.no_proxy()` and `.redirect(none)` were each detected.
**Honest notes:** the ml-cli tests were written after the fix, so their red evidence is the
mutation run, not a separate failing run. The first mutation (dropping the userinfo check) survived
because the password check caught the same input; I added username-only and password-only inputs and
both are now detected.
**Tests run:** mcp `predict::route|context|model_check` 34 passed; ml-cli (`--features gpu`)
`predict_bench|predict_eval` 38 passed; egress `loopback` 2 passed.

### WR-02: shell-fence scrubber missed common tags

**Commit:** `39a89933a`
**File:** `vox-orchestrator-mcp/src/predict/context.rs`
**Fix:** the tag of a fence is its leading run of letters, digits, dash and underscore (after
skipping a leading brace or dot), compared case-insensitively against a longer list (sh, bash, zsh,
fish, ksh, csh, tcsh, dash, shell, shellsession, console, terminal, pwsh, powershell, ps1, cmd, bat,
batch, zsh-session); attributes after the tag no longer hide it. A shell-tagged fence, or an
unlabeled fence with a prompt-looking line (`$`, `>`), is dropped whole. Other fences keep their
fences and still have prompt and credential lines filtered. `shader`, `bashful`, `rust`, `json`,
`yaml {1}` are kept.
**Tests:** two new tests, red before the fix. Six mutations detected.

### WR-03: timeouts never counted toward demotion

**Commit:** `ea3b3e58b`
**Files:** `engine.rs`, `tier_runtime.rs` (doc), `tests/predict_engine.rs`
**Fix:** a `live_ghost` that times out, on either the whole-request deadline or the dispatch's own
attempt deadline, reports `TIMEOUT_OBSERVATION_MS` (`u32::MAX`) to the observer. Other kinds report
nothing.
**Tests:** two engine tests (both deadline paths) plus a negative for `next_prompt`; red before the
fix (no observation). Four mutations detected.
**Note:** `the_whole_request_runs_under_one_deadline` and some `predict_egress` tests flaked under
load in batch runs and pass alone or with `-j 2`; this timing sensitivity is already recorded in
`deferred-items.md`.

### WR-04: verified name differs from the name asked, and the pin is bound by id only

**Commit:** `6a638b4ce`
**Files:** `route.rs`, `engine.rs`, `status.rs`, `gui_ops/dto/predict.rs`, `e2e_tests.rs`, `tests/predict_engine.rs`, TS (`transport.ts`, `tauriMock.ts`, `tauriMockRich.test.ts`), SSOT doc
**Finding on the endpoint:** `vox mens serve` lists only `id`, `object` and `owned_by` at
`/v1/models`; there is no revision or digest, so a stronger check is not possible from this side.
**Fix:** `select_local_route` sets the request model to `route::served_name()`, the function the
engine's check uses (moved out of `engine.rs`), so what is verified is what is asked (before: the
registry id `predict/qwen3.5-0.8b` was sent). The status DTO gains `model` with
`served_model`, `verified_by: served_model_id` and `revision_verified: false`, and the SSOT doc
states the limit. Nothing claims the pinned revision is verified.
**Tests:** route unit test, wire-level body test, status test; all red before the fix. Three
mutations detected. One shared e2e helper that asserted the old (wrong) wire name was updated.
**Fallout fixed later:** the `vox-gui` status test fixture lacked the new `model` field; it was
fixed inside the WR-07 commit (same file), see below.

### WR-05: stale arrival after finish accepted; Tauri ids restart at 1

**Commit:** `543de1316`
**Files:** `supersede.rs`, `vox-gui/src/commands/predict.rs`, `vox-gui/src/commands/predict/restart_tests.rs` (new)
**Fix:** `finish` records the finished id per (session, kind) in a bounded table (1024 keys, oldest
evicted first; a key with a live entry is never in it, so a live entry is never evicted) with a 60 s
time-to-live so a restarted client is not refused for long; `register` takes the higher of the
live and finished ids. The Tauri process counter starts at the wall clock in milliseconds times
1024, so a restarted GUI starts above every id the previous process issued.
**Tests:** late older id refused after finish (both `register` and `guarded`, the work future never
polled), bounded table keeps a live entry, TTL expiry, restart seeding and wall-clock seeding.
Red before the fix; five mutations detected (the first Tauri mutation failed to compile, a comment
swallowed the closing semicolon, and was redone as a block comment).
**Design note:** the 60 s time-to-live is a bound I chose: it trades a short window where a
restarted client below the daemon's mark is refused against never refusing a late older request.
The Tauri seeding covers the restart on the GUI side; the daemon-side TTL covers the case where the
GUI cannot be seeded.

### WR-06: tier runtime froze its host key at first use

**Commit:** `c33b020d6`
**Files:** `tier_runtime.rs`, `deps.rs`, `tier_trigger_tests.rs`, `tests/predict_tier.rs`
**Fix:** `TierRuntime::for_privacy(cfg)` re-keys a runtime on the endpoint and endpoint source the
configuration resolves to now and builds the benchmark for it (`BenchFactory`). Runtimes for one
endpoint share one benchmark state; another endpoint gets its own (table capped at 16, cleared when
exceeded, which only loses a dedupe). `PredictDeps::production()` reads the configuration once and
takes the runtime for it. The existing `BenchFn` shape is unchanged.
**Tests:** a measurement of one endpoint is `Unmeasured` for another; the benchmark measures the
endpoint asked about and per-call runtimes share one run; the endpoint source follows; production
deps follow the environment variable between two calls. The unit tests were red as compile errors
(the API did not exist). Five mutations detected.

### WR-07: draft over 2000 characters was a hard error

**Commit:** `371d7777c`
**Files:** `context.rs`, `tool.rs`, `input_schemas/chat_and_memory.rs`, `vox-gui/.../predict.rs`, `restart_tests.rs`, SSOT doc
**Fix:** `context::tail_draft` is the one cap (last 1000 characters). `scrub_draft` caps first, then
redacts, then caps again. The tool keeps the tail and refuses only drafts over 65536 characters (the
schema `maxLength` follows). The Tauri command sends the tail.
**Accepted edge:** a secret that straddles the cut leaves only its suffix in the tail, which the
redactor does not know; commented in the code. A live ghost never leaves the machine.
**Tests:** a secret shape in the cut part is not scrubbed (red before the fix), tool keeps the tail
and refuses an absurd draft, Tauri sends the last 1000 characters. Four mutations detected. The
tool and Tauri tests were not run red separately; their evidence is the mutation run.
**Also in this commit:** the `vox-gui` status test fixture got the `model` field that WR-04 added.

### IN-03: `enabled` carried no quality qualifier and ignored the tier

**Commit:** `aee206910`
**Files:** `status.rs`, `tier_runtime.rs`, `gui_ops/dto/predict.rs`, `e2e_tests.rs`, `tier_trigger_tests.rs`, TS, SSOT doc
**Fix:** `enabled` is now the gate open AND the tier serving the kind. New `gate_open` reports the
gate alone, `quality_floor: record_only` is on every kind, and the offline entry gains
`beats_echo` (the recorded rate is above the last-message echo baseline) beside the rate, passed
and n. `refusal` is the gate slug, else the tier slug. `TierRuntime::servable` is `check` without
its side effect, so reading status never starts a benchmark.
**Tests:** a turn-end host with open gates shows the live ghost disabled (`tier_off`); an unmeasured
host with open gates shows all kinds disabled (`tier_unmeasured`) and starts no benchmark; a closed
gate shows closed; floor and echo qualifier; `servable` purity. Red before the fix. Six mutations
detected.

### IN-04: a panicking benchmark left `in_flight` set

**Commit:** `358d96574`
**Files:** `tier_runtime.rs`, `tier_trigger_tests.rs`
**Fix:** a drop guard is created right after the flag is set, before the closure runs, and moved
into the spawned task; finishing marks it settled, otherwise `Drop` clears the flag and records
`panicked`.
**Tests:** a panicking future and a panicking closure both leave the flag clear and the error
recorded, and a later check retries after the backoff. Red before the fix. Three mutations detected.

## Left open on purpose (info items outside the requested scope)

These were not touched, as instructed; no PRED requirement was ticked.

- IN-01 hand-edited generated registries: out of scope; needs the generators.
- IN-02 `vox_predict_status` classed `read_only` although `run_benchmark: true` writes state.
- IN-05 an unreadable model list falls through to the cloud with the flag on, and the list request
  follows redirects. (WR-01 added a no-redirect client for the bench and eval paths only; the engine's
  list request is unchanged.)
- IN-06 memo hits return the tier and model recorded when stored.
- IN-07 the supersede live-table cap can still evict a live entry. WR-05 only guarantees that for the
  new finished-id table.
- IN-08 output filter details.
- IN-09 in remote mode the draft goes to the remote gateway.
- IN-10 weak assertions and hand-mirrored fixtures in older tests.
- IN-11 smaller correctness notes.

## Deviations and caveats

- Several first red runs for new APIs were compile errors, not assertion failures (WR-06 unit tests,
  and the `servable` test, whose red was the missing method before it was added in the same step as
  the refactor).
- Not run: the full `vox-ml-cli` and `vox-gui` suites, workspace-wide clippy, the doc lint and
  doctests for the SSOT edits, Playwright e2e for the TS mock change (only the `vitest` mock test
  was run). The pre-existing test compile error in `tests/autonomous_chat_research_test.rs` was
  avoided by running named test targets.
- Under machine load a few timing tests failed in batch runs (`the_whole_request_runs_under_one_deadline`,
  some `predict_egress` tests, one route test timing out during a mutation run); each passed alone or
  with `-j 2`. This is the sensitivity already recorded in `deferred-items.md`.
- `cargo fmt --all` was never run; touched files were formatted with `rustfmt --config-path . --edition 2024`.
- No push, no `--no-verify`; `.vox/worktree-setup.marker` and `mens/data` were never committed.

---

_Fixed: 2026-12-12_
_Fixer: Claude (gsd-code-fixer)_
_Iteration: 1_
