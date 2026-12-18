---
phase: 664-local-first-prediction-engine
reviewed: 2026-12-12T00:00:00Z
depth: deep
files_reviewed: 58
files_reviewed_list:
  - crates/vox-orchestrator-mcp/src/predict/route.rs
  - crates/vox-orchestrator-mcp/src/predict/engine.rs
  - crates/vox-orchestrator-mcp/src/predict/dispatch.rs
  - crates/vox-orchestrator-mcp/src/predict/context.rs
  - crates/vox-orchestrator-mcp/src/predict/filter.rs
  - crates/vox-orchestrator-mcp/src/predict/messages.rs
  - crates/vox-orchestrator-mcp/src/predict/memo.rs
  - crates/vox-orchestrator-mcp/src/predict/supersede.rs
  - crates/vox-orchestrator-mcp/src/predict/model_check.rs
  - crates/vox-orchestrator-mcp/src/predict/gate.rs
  - crates/vox-orchestrator-mcp/src/predict/tier_runtime.rs
  - crates/vox-orchestrator-mcp/src/predict/benchmark.rs
  - crates/vox-orchestrator-mcp/src/predict/candidate.rs
  - crates/vox-orchestrator-mcp/src/predict/deps.rs
  - crates/vox-orchestrator-mcp/src/predict/tool.rs
  - crates/vox-orchestrator-mcp/src/predict/status.rs
  - crates/vox-orchestrator-mcp/src/predict/refusal.rs
  - crates/vox-orchestrator-mcp/src/predict/telemetry.rs
  - crates/vox-orchestrator-mcp/src/capture_exempt.rs
  - crates/vox-orchestrator-mcp/src/capture_exempt_canary.rs
  - crates/vox-orchestrator-mcp/src/dispatch.rs
  - crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop.rs
  - crates/vox-orchestrator-mcp/src/llm_bridge/tool_selection.rs
  - crates/vox-orchestrator-mcp/src/gui_ops/dto/predict.rs
  - crates/vox-orchestrator/src/models/select_predict.rs
  - crates/vox-orchestrator/src/models/registry/predict_candidate.rs
  - crates/vox-populi/src/mens/predict_core.rs
  - crates/vox-populi/src/mens/predict_score.rs
  - crates/vox-populi/src/mens/predict_offline.rs
  - crates/vox-populi/src/mens/predict_set.rs
  - crates/vox-populi/src/mens/predict_tier.rs
  - crates/vox-populi/src/mens/predict_tier_policy.rs
  - crates/vox-populi/src/mens/predict_base.rs
  - crates/vox-telemetry/src/predict_events.rs
  - crates/vox-telemetry/src/json_entries.rs
  - crates/vox-telemetry/src/research_trial.rs
  - crates/vox-ml-cli/src/commands/mens/predict_eval.rs
  - crates/vox-ml-cli/src/commands/mens/predict_bench.rs
  - crates/vox-ml-cli/src/commands/ai/serve/stream.rs
  - crates/vox-ml-cli/src/commands/ai/serve/worker.rs
  - crates/vox-ml-cli/src/commands/ai/serve/metrics.rs
  - crates/vox-gui/src/commands/predict.rs
  - crates/vox-gui/src/remote/calls.rs
  - crates/vox-gui/ui/src/transport.ts
  - crates/vox-gui/ui/e2e/lib/tauriMock.ts
  - crates/vox-gui/ui/e2e/lib/tauriMockRich.test.ts
  - crates/vox-llm-config/src/keys.rs
  - contracts/mens/predict-offline.v1.json
  - contracts/mens/predict-latency-tiers.v1.yaml
  - contracts/mens/predict-prompts.v1.json
  - contracts/mcp/tool-registry.canonical.yaml
  - contracts/capability/capability-registry.yaml
  - contracts/gui/command-backends.v1.yaml
  - crates/vox-orchestrator-mcp/tests/predict_egress.rs
  - crates/vox-orchestrator-mcp/tests/predict_live_smoke.rs
  - crates/vox-actor-runtime/src/llm/stream.rs
  - crates/vox-llm-egress/src/wire.rs
  - crates/vox-orchestrator/src/tool_receipt.rs
findings:
  critical: 0
  warning: 7
  info: 11
  total: 18
status: issues_found
---

# Phase 664: Code Review Report

**Reviewed:** 2026-12-12
**Depth:** deep (cross-file trace: tool -> engine -> route/dispatch -> egress client -> serve; and
tool -> dispatch capture sites -> telemetry validator; and gate/tier -> status DTO -> Tauri client)
**Files Reviewed:** 58 (the `.planning/`, `Cargo.lock`, generated docs and `contracts/reports/*.v1.json`
files of the range were excluded as asked; the test files were read for what they assert, not line by line)
**Status:** issues_found

## Summary

The privacy design is sound where it matters most and I could not make a draft, a prior assistant turn
or a prediction reach a cloud endpoint with the flag off, or reach any persisted sink. The cloud route is
only constructible from a `CloudGrant`, the local route is reduced to predict-tagged loopback providers
before selection, the base URL is re-parsed at the end, the server registry is not even read when the
flag is off, the three tools are removed from every persistence site I could find, the telemetry row has
no text field and is re-validated at persistence, and receipts hold hashes only.

I found no blocker. I found seven warnings, the most important being:

1. **WR-01** The loopback test the engine uses is wider than the one the egress layer uses. A form the
   `url` crate normalises to `127.0.0.1` (for example `http://127.1:11436`) passes the engine, but the egress
   layer then fails to recognise it as loopback and picks the proxy-aware, redirect-following client.
2. **WR-02** The shell-fence scrubber misses `shell`, `pwsh`, `fish` and any fence tag with attached attributes.
3. **WR-03** Live-ghost demotion never fires for the slowest hosts, because a timeout never reaches the observer.
4. **WR-04** The "wrong served model" check binds a name, not the pinned revision, and the request names a
   different model string than the one that was verified.
5. **WR-05** A stale arrival after the newer request finished is accepted by the supersede registry
   (already in `deferred-items.md`; still open), and the Tauri counter restarts at 1 on every GUI start.
6. **WR-06** The tier runtime freezes its host key at first use while each request re-reads the endpoint.
7. **WR-07** A draft over 2000 characters is a hard error instead of being tail-capped.

The recorded quality numbers are weak (live_ghost 2/30, next_prompt 3/30). The record-only floor
(D-664-3) is deliberate, and the SSOT page is honest about it. The status DTO does show the rates
beside `enabled`, so I only flag the `enabled` boolean (IN-03).

No tracked path in the range contains `<macos-home>/` (the only hits are two test assertions that the string is
absent, one pre-existing sample string in `vox-cli-research/src/chat.rs:994`, and the hygiene deny-list in
`predict_set.rs`). No `mens/data` and no `review-bundle` path is in the range. `.vox/worktree-setup.marker`
is untracked and not ignored; it is not part of this range.

Severity note: I classed nothing as critical because every privacy path I traced fails closed with the
default configuration (canonical dedicated endpoint, flag off). WR-01 and WR-02 become critical-class if a
user sets a non-canonical endpoint string or turns the cloud flag on while their replies carry `shell`
fences.

## Critical Issues

None.

## Warnings

### WR-01: Engine loopback predicate is wider than the egress layer's, so a "loopback" endpoint can be sent through a proxy-aware, redirect-following client

**File:** `crates/vox-orchestrator-mcp/src/predict/route.rs:219-232` and `:317-330`;
`crates/vox-llm-egress/src/wire.rs:194-214,238-264`; `crates/vox-ml-cli/src/commands/mens/predict_bench.rs:118-131`
**Issue:** `is_loopback_base_url` uses `reqwest::Url::parse` and compares the normalised `host_str()`.
Its own comment (route.rs:223) says `127.1` normalises to `127.0.0.1`. The accepted string is stored
unchanged (`config.base_url = format!("{}/v1/chat/completions", endpoint...)`, route.rs:318-323) and handed
to the egress layer. The egress layer decides which HTTP client to use with its own hand-rolled parser
(`is_loopback_http_url` -> `extract_url_host_lower`, wire.rs:194-214), which compares the raw text between
`://` and the first `/`, `?`, `#`, after splitting on the last `@` and the first `:`. Only the no-proxy,
`Policy::none()` client (wire.rs:250-259) is safe for loopback; every other URL gets
`vox_http_client::client()`, which honours `HTTP_PROXY` and follows redirects.
Forms that `Url::parse` normalises to a listed host but the egress parser does not recognise:
`http://127.1:11436`, `http://0x7f.0.0.1:11436`, `http://2130706433:11436`, `http://[0:0:0:0:0:0:0:1]:11436`,
and `http://127.0.0.1:11436\@x` (the `url` crate reads `\` as `/` for http, the egress parser reads the host as `x`).
Failure scenario: a user sets `VOX_PREDICT_LOCAL_ENDPOINT=http://127.1:11436`, with `HTTP_PROXY` set in the
environment. `select_local_route` returns `Ok`, `verify` fetches the model list (no_proxy client, fine), then
the scrubbed last assistant turn and the draft are POSTed through the environment proxy, and a 307/308 from
the proxy or the server is followed to any host with the body. The canonical default
(`http://127.0.0.1:11436`) is unaffected, which is why the egress tests do not catch it. I read this from the
code and the WHATWG host rules; I did not run it. `route.rs:466-490` and `predict_egress.rs` test none of these forms.
The same wider predicate is also copied into `predict_bench.rs:118` (`check_loopback`), and
`predict_eval.rs` and `predict_bench.rs` then use proxy-honouring default `reqwest::Client`s for
loopback (predict_eval.rs:124-126, predict_bench.rs:352), so S1 numbers can be measured through a proxy.
**Fix:** Make the engine accept exactly what egress will treat as loopback. Cheapest: after the `Url` check,
re-serialise and use that string, and refuse if it differs from the configured one.
```rust
// route.rs: select_local_route, after computing the endpoint
let parsed = Url::parse(endpoint.trim()).map_err(|_| RouteRefusal::NotLoopback)?;
let canonical = format!("http://{}{}", parsed.host_str().unwrap_or(""),
    parsed.port().map(|p| format!(":{p}")).unwrap_or_default());
// only the three spellings egress knows survive this comparison
if !matches!(parsed.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
    || !endpoint.trim().trim_end_matches('/').eq_ignore_ascii_case(&canonical) {
    return Err(RouteRefusal::NotLoopback);
}
```
Better: one shared `vox_http_client::is_loopback_http_endpoint` used by route.rs, `check_loopback`, and
`wire.rs::is_loopback_http_url`, so the three copies cannot drift. Add the five forms above to the
`bad` list of `loopback_hosts_are_parsed_never_substring_matched` and to `a_lan_override_is_not_a_local_route`.
Use `.no_proxy()` clients in `predict_eval`/`predict_bench`.

### WR-02: Shell-fence scrubber misses common fence tags, so terminal output can reach the model (and the cloud, with the flag on)

**File:** `crates/vox-orchestrator-mcp/src/predict/context.rs:21-29,119-134`
**Issue:** `SHELL_FENCES` holds seven exact tags: `bash sh zsh console terminal powershell cmd`. The match
is `info.split_whitespace().next()` compared whole and case-insensitively. Not covered: `shell`,
`shellsession`, `sh-session`, `pwsh`, `fish`, `ksh`, `bat`, `batch`, `ps1`, and any tag with attached
attributes (`bash{1}`, `bash:install.sh`, `bash,ignore`, `sh title="x"` is fine because of whitespace, the
others are not). A reply containing a ```` ```shell ```` block is treated as an ordinary fence (`in_other`) and
its body is sent. Only prompt-shaped lines (`$ `, `PS C:\>`, `user@host:~$`) and credential-shaped lines are
dropped from it; command output lines are kept. The module doc promises that shell/terminal content is
dropped. `shell_fences_go_with_their_bodies_other_fences_stay` (context.rs:287-308) only tests the seven
listed tags.
**Fix:** Match on the leading alphabetic run of the tag, and widen the list.
```rust
const SHELL_FENCES: [&str; 14] = ["bash","sh","zsh","fish","ksh","shell","shellsession","sh-session",
    "console","terminal","powershell","pwsh","ps1","cmd"]; // + "bat","batch"
let tag: String = info.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
SHELL_FENCES.iter().any(|s| tag.eq_ignore_ascii_case(s))
```
Add `shell`, `pwsh`, `bash{1}`, `bash:run.sh` to the test table. Consider treating a bare fence whose first
non-blank line starts with `$ ` as shell too.

### WR-03: Demotion never counts a timed-out or failed ghost request, so the slowest hosts are never demoted

**File:** `crates/vox-orchestrator-mcp/src/predict/engine.rs:219-226`;
`crates/vox-orchestrator-mcp/src/predict/tier_runtime.rs:196-220`
**Issue:** `observe` is called only inside `Ok(out)` for a fresh local `live_ghost` answer. When the model
is slower than the 1000 ms ghost budget the request ends as `Err(DispatchError::Timeout)` or the outer
`tokio::time::timeout` fires, `observe` is not called, and `observe` itself documents that a missing value
"neither counts nor resets". A host whose TTFT is, say, 1.5 s (far over the 280 ms live budget) therefore
stays `local-live` for up to the 168 h measurement TTL, issuing a model call per keystroke that always
times out. Only the mildly slow hosts (TTFT between 280 and 1000 ms) are demoted. That is the reverse of
the intent in D-664-4.
**Fix:** Count a local ghost timeout (and a local failure after the first byte) as an over-budget
observation. In `engine::run_inner`, on `Err(DispatchError::Timeout)` for a local `live_ghost`, call
`(deps.observe)(req.kind, Some(u32::MAX))`; in `run_unreported`, do the same when the outer timeout
elapses for `LiveGhost`. Add a tier_trigger test: three consecutive local ghost timeouts demote.

### WR-04: The "wrong served model" check binds a name, not the pinned revision, and the request names a different model string than the one verified

**File:** `crates/vox-orchestrator-mcp/src/predict/model_check.rs:102-110,153-160`;
`crates/vox-orchestrator-mcp/src/predict/engine.rs:118-121,191-208`;
`crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/turn_events.rs:135-138`;
`crates/vox-ml-cli/src/commands/mens/predict_eval.rs:93-142`
**Issue:** The tier measurement and the offline result are both bound to `PREDICT_BASE_PIN`, which
includes the revision hash. The runtime check confirms only that `/v1/models` lists the id
`qwen3.5-0.8b` (the lower-cased repo name, `served_model_name_of`). Any other revision, a quantisation, a
merged fine-tune or an unrelated model that a user serves under that name passes `Confirmed`, and every
recorded number is then applied to it. Separately, the wire request carries `model: spec.id`, which is
`predict/qwen3.5-0.8b` (turn_events.rs:136-138, candidate id), not the verified `qwen3.5-0.8b`; on a
single-model serve the field is ignored, so the check and the request are not tied together. The
recording side has the same gap: `predict-eval` derives the pin from the `--model-dir` path string only
(predict_eval.rs:100-104) and `verify_served` only checks the id is listed (122-142), so a result can be
recorded under the pinned base while a different model answers.
**Fix:** Make the identity check stronger than a name. Have `vox mens serve` publish the loaded snapshot
revision in `/v1/models` (for example `{"id":"qwen3.5-0.8b","root":"<rev>"}`), compare it to the revision in
`PREDICT_BASE_PIN` in `listing_contains` and in `verify_served`, and refuse on a different revision. Until
the serve side does that, state the limit in the SSOT page. Send the verified served name as the request
`model` for the local route (set `config.model = served_model_name_of(PREDICT_BASE_PIN)` in
`select_local_route`).

### WR-05: Stale arrival after the newer request finished is accepted; Tauri ids restart at 1 on every GUI start

**File:** `crates/vox-orchestrator-mcp/src/predict/supersede.rs:98-137,159-170`;
`crates/vox-gui/src/commands/predict.rs:31-66`
**Issue:** `finish` removes the key's entry, and with it the high-water mark. A request with an explicit id
that arrives after a newer one has completed sees `latest = 0`, passes `id <= latest`, runs, and returns
`ok` with a stale prediction. `deferred-items.md` (664-05) records this and says the client half must
cover it; the Tauri tracker does (a reply that arrives after a newer registration is reported superseded,
test `a_reply_that_arrives_after_a_newer_registration_is_reported_superseded`), but only for a call made
by the same live tracker. The tracker's counter is a process-local `AtomicU64` starting at 0, so after a
GUI restart the first ids are 1, 2, 3 while a still-running daemon request from the previous GUI process
for the same session and kind holds a larger id; the new requests return `superseded` until that request
ends (up to the 5 s deadline). Any other caller that passes `request_id` directly (the MCP tool accepts it
from any client) has no protection at all.
**Fix:** Keep a per-key last-finished id with a short TTL in the registry (`finished: HashMap<Key,(u64,Instant)>`,
10 s) and reject ids at or below it. Seed the Tauri counter from time so restarts stay monotonic:
`AtomicU64::new(unix_ms() << 10)`. Add a registry test: register 5, finish 5, register 3 returns `Stale`.

### WR-06: Tier runtime freezes its host key at first use, but each request reads the endpoint fresh

**File:** `crates/vox-orchestrator-mcp/src/predict/tier_runtime.rs:127-161`;
`crates/vox-orchestrator-mcp/src/predict/deps.rs:49-52`; `crates/vox-orchestrator-mcp/src/predict/route.rs:96-107`
**Issue:** `TierRuntime::global()` calls `PredictPrivacyCfg::from_env()` once and keys the stored
measurement on that endpoint. `PredictDeps::production()` builds a new `PredictPrivacyCfg::from_env()` for
every request, and `resolve_config_str`/`resolve_config_bool` re-read the user config file each time
(env_parse.rs:92-114). If the endpoint is changed in the user config file while the daemon runs,
requests are sent to the new endpoint under the old endpoint's measurement, so an unmeasured engine (a
different serve, a different machine's loopback tunnel) is served at `local-live`. It is noted as a known
limit in `deferred-items.md` (664-06), but it defeats the fail-closed rule "unmeasured host never gets
local-live" for the length of the process.
**Fix:** In `TierRuntime::check`/`status`, take the request's endpoint (or recompute `detect_host` per
call; `detect_chip` is the only costly part, so cache it) and return `Invalid::HostKey` when the
endpoint differs from `self.host.endpoint`. Pass `&deps.privacy` into the tier hook closure
(`tool.rs:180-182`).

### WR-07: A draft longer than 2000 characters is a hard error instead of being tail-capped

**File:** `crates/vox-orchestrator-mcp/src/predict/tool.rs:63-65`; `crates/vox-gui/src/commands/predict.rs:123-129`;
`crates/vox-orchestrator-mcp/src/predict/context.rs:16,186-189`
**Issue:** The engine is designed to tail-cap the draft at 1000 characters (`scrub_draft`), but
`parse_args` rejects any draft over `MAX_DRAFT_CHARS = 2000` before the engine sees it, and the Tauri
command forwards the draft untrimmed. A user with a long message (or a pasted block) gets
`draft: longer than 2000 characters` as an `Err` from `predict_complete` on every keystroke, which the
composer must special-case, instead of a ghost continuation of the tail. The tests pin the error
(`tool.rs:246-248`).
**Fix:** Tail-trim in the Tauri command before sending (keep the last 1000 characters, matching the
engine) and, in `parse_args`, accept any length and let `scrub_draft` cap it (keep a hard byte limit
such as 64 KB to bound memory). Update `invalid_values_name_the_offending_field`.

## Info

### IN-01: Generated registries were edited by hand under "Do not hand-edit" headers

**File:** `contracts/mcp/tool-registry.canonical.yaml:1-3`, `contracts/operations/catalog.v1.yaml`,
`contracts/capability/capability-registry.yaml`, `contracts/index.yaml`,
`crates/vox-orchestrator-mcp/tests/fixtures/dev-advertised-tools.default-features.txt`
**Issue:** 664-04/08 SUMMARYs and `deferred-items.md` say these rows, and the inventory counts
(`catalog_operations` 1458, `mcp_only_operations` 384, `mcp_tool_count` 433), were typed in because the
installed `vox` binary was stale; `operations-verify`, `command-sync`, `config-registry-parity` and
`gui-command-backends` were not run (664-09 SUMMARY). I did not recompute the counts. A wrong count or
a row that differs from the generator's output fails `ssot-drift` on the PR; the autoregen bot may or may not
repair counts.
**Fix:** Run `vox ci operations-sync --target all --write` and `vox ci command-sync` with a current binary
before the PR leaves draft, and commit only if the diff is empty or the generator's.

### IN-02: `vox_predict_status` is classed `read_only` but `run_benchmark: true` writes state and drives load

**File:** `contracts/mcp/tool-registry.canonical.yaml` (`vox_predict_status`, `side_effect_class: read_only`);
`crates/vox-orchestrator-mcp/src/predict/status.rs:100-112`; `crates/vox-orchestrator-mcp/src/predict/tier_runtime.rs:224-275`
**Issue:** With the flag the tool starts a background benchmark that sends 44 completion requests and
writes `predict-tier-state.json`. Anything that keys on `read_only` (read-only profiles, permission modes)
will treat it as harmless. `vox_predict_feedback` is `writes_files` for a telemetry row, so the two are not
classed consistently.
**Fix:** Split `run_benchmark` into its own tool class, or classify `vox_predict_status` as `writes_files`.

### IN-03: `enabled: true` carries no quality qualifier

**File:** `crates/vox-orchestrator-mcp/src/predict/status.rs:52-65`; `crates/vox-orchestrator-mcp/src/gui_ops/dto/predict.rs:60-68`;
`contracts/mens/predict-offline.v1.json`
**Issue:** The recorded rates are live_ghost 2/30 (echo 0/30), next_prompt 3/30 (echo 1/30), reply_chips 13/30
(echo 5/30). `KindStatusDto.enabled` is true for all three, and `kinds[].enabled` also ignores the tier, so
it can be true while every request returns `tier_off`. The DTO documents "whether it may be shown". The
numbers are present in `offline`, and the SSOT page says the numbers are weak, so this is not an
overstatement today, but Phase 665 will key on `enabled`. For `live_ghost` the echo baseline of 0 does not
mean much: the echo is the last sentence of the assistant turn, not a continuation of the draft.
**Fix:** Add `floor: "record_only"` (or `quality_checked: false`) to `KindStatusDto` and `servable_now: bool`
that also folds the tier, and have the UI show the rate next to the toggle.

### IN-04: A panicking benchmark task leaves `in_flight` set forever

**File:** `crates/vox-orchestrator-mcp/src/predict/tier_runtime.rs:237-275`
**Issue:** `in_flight = true` is set before `runtime.spawn(...)`, and reset only after `run.await` returns.
A panic inside the benchmark future (or the runtime shutting down) never resets it, so the host reports
`benchmark: running` and never re-measures until restart. The once-per-host guard itself is correct under
concurrent first calls (check and set happen under one lock).
**Fix:** Run the future through `tokio::spawn(...).await` inside a wrapper task and reset `in_flight` on the
`JoinError` path, or hold a drop guard that clears the flag.

### IN-05: An unreadable model list falls through to the cloud when the flag is on, and the list request follows redirects

**File:** `crates/vox-orchestrator-mcp/src/predict/engine.rs:192-217`;
`crates/vox-orchestrator-mcp/src/predict/dispatch.rs:162-196`;
`crates/vox-orchestrator-mcp/src/predict/model_check.rs:114-135`
**Issue:** `Unverified` (timeout at 500 ms, non-2xx, unparseable body) sets `skip_local`, and with the flag on
and privacy `any` the cloud route is then used for `next_prompt` and `reply_chips`. A healthy but briefly
slow local serve therefore diverts text to the cloud for the 5 s negative TTL. With the flag off the result is
`model_unverified` (verified: serve down refuses). Also, the listing client keeps reqwest's default redirect
policy, so a 302 from the loopback port to another host that lists the model yields `Confirmed`; no user
text is sent by that request.
**Fix:** Treat `Unverified` caused by a timeout as `local_failed` without cloud for one retry, or raise the
verify budget; add `.redirect(reqwest::redirect::Policy::none())` to `model_check::CLIENT`.

### IN-06: Memo hits return the tier and model recorded when the entry was stored

**File:** `crates/vox-orchestrator-mcp/src/predict/engine.rs:184-188,243`
**Issue:** A hit changes only `source` and `latency_ms`. The `tier` slug (and `model_id`) are those of the
original call, and an entry stored from a cloud answer is returned for up to 10 minutes after the user turned
the flag off (no new egress, but the answer came from the cloud and is labelled `memo`).
**Fix:** Overwrite `hit.tier` with the tier the hook just returned, and key the memo on
`cfg.cloud_fallback` or drop cloud-sourced entries on a flag change.

### IN-07: Supersede table cap can evict a live entry

**File:** `crates/vox-orchestrator-mcp/src/predict/supersede.rs:116-125`
**Issue:** Past 256 entries the oldest registration is forgotten even if it is still running. A later request
for that key then registers with `latest = 0` and does not cancel the evicted one, so two run. Entries are
removed on every exit, so reaching 256 needs 256 simultaneous in-flight requests; I count this as
unreachable in practice but the doc says "the oldest registration is forgotten".
**Fix:** Evict only entries whose token is cancelled, or refuse the new registration with `Stale`/a busy
refusal at the cap.

### IN-08: Output-filter details

**File:** `crates/vox-populi/src/mens/predict_core.rs:244-246,333-355`
**Issue:** (a) `filter_chips` splits with `str::lines`, which does not split on a bare `\r`; `without_controls`
then deletes it, so `yes\rno` becomes one chip `yesno`. The streaming collector in `dispatch.rs:101` does
treat `\r` as a line end, so the two paths disagree. (b) `without_controls` removes only `Cc` characters;
bidirectional overrides and zero-width characters (`Cf`) pass into UI text. (c) The redaction marker that
`scrub_draft`/`scrub_turn` inserts can be echoed back as a prediction. None of these leaks a secret.
**Fix:** Split chips on `['\n','\r']`; also drop `Cf` characters in `without_controls` (add a test per class).

### IN-09: In remote mode the draft goes to the remote gateway

**File:** `crates/vox-gui/src/commands/predict.rs:185`; `crates/vox-gui/src/remote/backend.rs:17-19,115`
**Issue:** `predict_complete` routes through `backend.current()`, which can be `Backend::Remote`. The draft and
the scrubbed assistant turn are then sent to the remote gateway, whose own engine runs the model. This is
consistent with chat in remote mode, but the "local-first" and "never leaves the machine" statements in the
SSOT page and tool descriptions do not mention it.
**Fix:** State it in the SSOT page and the tool descriptions; optionally make `predict_complete` return
`refused: remote_backend` unless the user opts in for prediction.

### IN-10: Weak or vacuous test assertions and hand-mirrored fixtures

**File:** `crates/vox-gui/ui/e2e/lib/tauriMockRich.test.ts` (the `not.toMatch(/https?:\/\//)` and
`cloud_fallback === false` assertions test the mock's own literal); `crates/vox-gui/ui/e2e/lib/tauriMock.ts`
(status numbers 3/30, 2/30, 13/30 and `enabled: true` copied from `predict-offline.v1.json` by hand, no
drift check); `crates/vox-gui/src/commands/predict.rs:510-520` (`no_command_signature_can_carry_a_cloud_setting`
greps the module source for three words); `crates/vox-orchestrator-mcp/tests/predict_live_smoke.rs`
(`is_loopback` is a `starts_with` check).
**Issue:** These pass whatever the production code does. The engine-level egress, canary and supersede tests
do carry positive controls and I did not find a vacuous one there.
**Fix:** Generate the mock's status from the tracked offline file in the Playwright setup, or add a vitest that
compares them; replace the grep test with a type-level check (the command has no such parameter).

### IN-11: Smaller correctness notes

**File:** `crates/vox-orchestrator-mcp/src/predict/context.rs:192-198` (the context is the last assistant turn
even when a user turn is pending after it, so `reply_chips` and `next_prompt` can answer a stale turn;
the memo key then returns the same answer for the whole pending period);
`crates/vox-ml-cli/src/commands/mens/predict_eval.rs:265-281,298` (`--record --report-out <path>` accepts any
plain relative path under the root, including `contracts/mens/predict-offline.v1.json`; the set digest is read
after the run, not before);
`crates/vox-orchestrator-mcp/src/predict/route.rs:229` (`localhost` is trusted by name, so the resolver decides
whether it is loopback; literal `127.0.0.1` and `[::1]` would not need that trust).
**Fix:** Refuse when the last history entry is a user turn (or key the memo on it); restrict `--report-out`
to `contracts/reports/predict-offline/`; hash the set before the run.

---

## What I checked and found clean

- **Cloud off / live_ghost / privacy != any (priority 1a).** `evaluate_cloud_grant` orders kind, privacy, flag;
  `CloudGrant` has no public constructor; `select_cloud_route` consumes it by value; the server registry is
  not read when the flag is off (`tool.rs:159-168`) and `candidate::registry_for` returns a one-model
  registry; the local attempt is `LocalOnly` and the registry is hard-reduced to predict-tagged loopback
  providers before selection; the tool takes no cloud, model or endpoint argument (`deny_unknown_fields`).
  The benchmark forces `cloud_fallback: false` for its own requests. The flag is parsed with a closed word list.
- **Persisted sinks (1b).** `agent_operations` capture (`dispatch.rs:516-532`), the Ludus `mcp_tool_called` and the
  `ops_agent_telemetry` fallback (`dispatch.rs:595-641`), the agent-loop trace (`agent_loop.rs:680,777`), and the
  chat-model tool offer (`tool_selection.rs:219`) are all handled; `grep` found no other `spawn_capture` or
  `insert_event` site that sees tool args. Tool receipts hold a BLAKE3 hash of args and result, in memory.
  `llm_stream` with `telemetry_skip_interaction` records no `ModelCall` row (`stream.rs:87,249`). The telemetry row
  has closed vocabularies, a constant session value, duplicate-key-safe parsing and a prefix-variant guard.
  The memo and the supersede table are in-process only.
- **Non-loopback (1c).** Userinfo URLs, lookalike hosts, `https`, LAN addresses, IPv6 literal, uppercase hosts
  are refused by the parsed-host check; the egress layer's loopback client uses `.no_proxy()` and
  `Policy::none()` for canonical forms (exception: WR-01).
- **Scrubber coverage (1).** Every outbound text goes through `build_context`/`scrub_draft` (engine and
  benchmark); the benchmark's corpus is fixed text, run through the same scrubber, and sends no caller data.
- **Fail closed (2).** Unmeasured, missing, unreadable, wrong-schema, wrong-host-key, wrong-thresholds, expired and
  future-dated tier files each return `Unmeasured`; the production gate is embedded, compares set, prompt, caps,
  logic version and scorer hashes, requires `n == embedded set size`, and refuses on any parse failure;
  conformance (`predict_recorded.rs`) checks the report, set and prompt digests against the tracked files.
  Serve-down with the flag off returns `model_unverified`. Mismatch never reaches the cloud.
- **Concurrency (3).** Register/finish ordering by id equality is correct; cancellation is `biased` so a
  cancelled request never starts `work`; the once-per-host benchmark check-and-set is one critical section.
  Tracker ticket drop/register is serialised by the map lock.
- **Scoring (4).** `STOP_WORDS` is sorted (binary search is valid); `score_item` treats an empty list as a
  failure; `rate_ok` rejects NaN, out-of-range and `n == 0`; the echo baseline runs the same filter and scorer;
  `replacen` inserts the draft literally and once.
- **Serve cancel hardening.** `ev_tx.closed()` and `skip_if_closed` behave as the tests assert; a skipped
  request is counted `cancelled`, not failed.
- **Tracked paths.** No `<macos-home>/`, `mens/data` or `review-bundle` path in the range.

_Reviewed: 2026-12-12_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
