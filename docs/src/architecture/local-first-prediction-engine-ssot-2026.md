---
title: "Local-First Prediction Engine SSOT (2026)"
description: "Reference for the local-first prediction engine: kinds and caps, latency tiers, the offline gate and its recorded rates, cloud and privacy rules, telemetry, cancellation and the file map."
category: "Architecture SSOTs"
status: "current"
topic: "model-routing"
domain: "orchestration"
authorship: "llm-assisted"
authorship_model: "claude-sonnet-5-5"
training_eligible: false
---

# Local-First Prediction Engine SSOT (2026)

<!-- kb:summary -->
Reference for the prediction engine behind the Axis composer: next prompt, live ghost text and reply chips, served by a small local model on a loopback endpoint. It states the per-kind caps, how a host earns a latency tier, the record-only offline gate and the weak recorded pass rates, the cloud and privacy rules, the counts-only telemetry, the cancellation chain, the shared-versus-dedicated engine verdict and where each file lives. It does not claim the predictions are good: the recorded rates are low for two of three kinds.
<!-- /kb:summary -->

## Status in plain words

The engine is built end to end on the backend and in the Tauri commands. The composer UI that shows predictions is Phase 665 and does not exist yet. The prediction gate is open, but only because it is a record-only floor: a kind is enabled once a hash-bound offline result file exists for it, and no minimum score is enforced.

The recorded numbers (Section "Offline gate") are weak. `next_prompt` passes 3 of 30 items and `live_ghost` passes 2 of 30. These rates come from 30 items per kind that were written by a language model with no independent human review, measured on one machine (Apple M5 Max, Metal only). They are a coarse regression signal. They are not validated quality, and nothing here should be read as evidence that a prediction will be useful to a person.

## The three kinds and their caps

All values are from `crates/vox-populi/src/mens/predict_core.rs` (`Kind`), the one copy used by both the live engine and the offline evaluation.

| Kind | Output tokens | Character cap | Items | Shape |
|------|---------------|---------------|-------|-------|
| `next_prompt` | 48 | 200 | 1 | one line |
| `live_ghost` | 24 | 120 | 1 | one line, continues the typed draft |
| `reply_chips` | 48 | 80 per chip | 3 | up to three short replies, one per line |

`live_ghost` needs a draft (longer drafts are cut to their last 1000 characters at the tool boundary and again before the scrub; one over 65536 characters is refused); `next_prompt` and `reply_chips` reject one. The engine reads only the last assistant turn (tail 1500 characters) and the draft (tail 1000 characters).

## Latency tiers

A host earns its tier from its own measurement. The rule reads the p95 time to first token (not the median) against the tracked budgets in `contracts/mens/predict-latency-tiers.v1.yaml`:

| Item | Value in the tracked file |
|------|---------------------------|
| Live budget (`live_p95_ttft_ms`) | 280 ms |
| Turn-end budget (`turn_end_p95_ttft_ms`) | 1388 ms |
| Reference hardware | `apple-m5-max-macos-aarch64-metal` |
| Reference live p95 | 224 ms |
| Reference turn-end p95 | 1110 ms |
| Minimum samples | 20 |
| Measurement lifetime | 168 hours |
| Demotion | after 3 consecutive over-budget live answers |
| Benchmark retry backoff | 300 seconds |

A budget of `null` means the reference host could not stay 25 percent under the ceiling, so that tier is reported as not feasible. A host with no valid measurement is `off` and is refused with `tier_unmeasured`; asking for the status with `run_benchmark` true starts one background benchmark that uses synthetic prompts only. CUDA and CPU are unmeasured and never receive `local-live`.

## Offline gate

A kind is served only when `contracts/mens/predict-offline.v1.json` holds a result for the pinned base model that still matches the embedded frozen set, prompt file, caps, logic version and scorer. Anything else fails closed with `gate_no_offline_result`, `gate_stale` or `gate_unreadable`. The floor is record-only (decision D-664-3): there is no minimum pass rate.

Recorded result for `Qwen/Qwen3.5-0.8B@2fc06364715b967f1860aea9cf38778875588b17` on Metal, scorer `predict_score v1: content-token F1 >= 0.25`, 30 gate items per kind, recorded 2026-12-12:

| Kind | Model passed | Model rate | Last-message echo baseline |
|------|--------------|------------|----------------------------|
| `next_prompt` | 3 of 30 | 0.100 | 1 of 30 (0.033) |
| `live_ghost` | 2 of 30 | 0.067 | 0 of 30 (0.000) |
| `reply_chips` | 13 of 30 | 0.433 | 5 of 30 (0.167) |

Read these honestly. The sets are in `contracts/mens/predict-suites/`, are marked LLM-generated, and have not been reviewed by an independent person. Matching one reference with word overlap is a harsh measure for open-ended text, so a low rate does not prove the output is useless, and it does not show it is good either. The status tool reports each rate with `n` and the echo baseline so that the UI never has to invent a verdict.

## Cloud rule

Cloud fallback is off by default and is a configuration key only: `VOX_PREDICT_CLOUD_FALLBACK` (Bool, default false). The other prediction key is `VOX_PREDICT_LOCAL_ENDPOINT` (Url, default empty). No tool argument and no Tauri command parameter can switch cloud on. A cloud request needs a typed grant that exists only when the kind is not `live_ghost`, the inference privacy mode is `any` and the flag is on. Prediction consent is separate from chat consent: the chat cloud-fallback policy is never read.

## Privacy rules

- Only the last assistant turn is used. Stored user text and tool output are never inputs.
- Terminal envelopes, shell-tagged code blocks, shell prompts, credential lines and `@term` mentions are removed, then redaction runs.
- If a secret shape survives, or more than 8 spans needed masking, or nothing is left, nothing is sent (`privacy_secret`, `privacy_too_many_redactions`, `privacy_empty`).
- With the flag off the route is local-only and the resolved host must be loopback (`route_not_loopback`).
- `vox_predict_complete`, `vox_predict_status` and `vox_predict_feedback` are exempt from the generic operation capture, the tool-call event and the trace paths, so a draft or a prediction is never stored by them.
- The status result carries no free text and never the endpoint URL, only a source slug.

## Telemetry vocabulary

One metric type, `predict.event`, defined in `crates/vox-telemetry/src/predict_events.rs` and mirrored by `contracts/telemetry/predict-event.v1.schema.json`. A row holds closed words and numbers only, and the session value is the constant `predict`.

| Field | Values |
|-------|--------|
| `kind` | `next_prompt`, `live_ghost`, `reply_chips` |
| `source` | `local`, `cloud`, `memo`, `none` |
| `tier` | `local-live`, `local-turn-end`, `off`, `none` |
| `outcome` | `shown`, `accepted`, `dismissed`, `cancelled`, `refused`, `empty`, `error`, `benchmarked` |
| `reason` | the 18 refusal slugs of `Refusal::ALL` (for example `gate_stale`, `tier_off`, `timeout`) |
| numbers | `latency_ms`, optional `ttft_ms` |

Accepted and dismissed counts arrive through `vox_predict_feedback`, which takes only the kind and one of those two outcomes.

## Cancellation chain

The newest request for a session and kind wins, at three layers.

1. Client: the `predict_complete` Tauri command takes a strictly increasing id per (session, kind), sends it as `request_id`, makes an older call return `superseded` at once, drops its in-flight daemon request, and reports a reply that arrives after a newer request as `superseded`. The client deadline for this tool is 8 seconds.
2. Backend: `SupersedeRegistry` (256 entries at most) cancels the older request's model call when a request with a higher id for the same session and kind registers, and refuses a request whose id is not higher.
3. Serve: a closed client connection stops decoding, and a queued request nobody waits for is skipped and counted under `stop_cancelled` on `/metrics`. Prefill itself cannot be interrupted, so the counter can legitimately stay at zero.

Whole-request deadlines in the engine are 1000 ms for `live_ghost` and 5000 ms for the other kinds.

## Engine sharing and the default endpoint

The S1 receipt (`contracts/reports/mens-predict-ttft-s1.v1.json`) recorded the sharing verdict `dedicated`: predictions use their own loopback serve process and do not share the chat engine. The tracked default endpoint is `http://127.0.0.1:11436` (`dedicated_default_endpoint` in the tiers file).

The status fields report this as `sharing_verdict` (`dedicated` or `shared`) and `endpoint_source`:

| `endpoint_source` | When |
|-------------------|------|
| `configured` | `VOX_PREDICT_LOCAL_ENDPOINT` is set and non-blank; it always wins |
| `dedicated_default` | nothing is set and the verdict is `dedicated` |
| `shared_chat` | nothing is set and the verdict is `shared`; the chat engine is used |

## Surfaces

| Surface | Name |
|---------|------|
| MCP tools | `vox_predict_complete`, `vox_predict_status`, `vox_predict_feedback` |
| Tauri commands | `predict_complete`, `predict_status`, `predict_feedback` |
| CLI | `vox mens predict-bench` (TTFT benchmark), `vox mens predict-eval` (offline evaluation and recording) |
| UI wrappers | `predictComplete`, `predictStatus`, `predictFeedback` in `crates/vox-gui/ui/src/transport.ts` |

The composer UI that calls the wrappers is Phase 665.

## File map

```text
crates/vox-populi/src/mens/predict_core.rs          prompts, caps, filters (one shared copy)
crates/vox-populi/src/mens/predict_tier.rs          tier rule and default endpoint
crates/vox-populi/src/mens/predict_tier_policy.rs   per-host measurement file and policy
crates/vox-populi/src/mens/predict_offline.rs       offline result file and gate decision
crates/vox-populi/src/mens/predict_score.rs         pre-registered scorer
crates/vox-populi/src/mens/predict_set.rs           frozen set validators
crates/vox-ml-cli/src/commands/mens/predict_bench.rs  TTFT benchmark command
crates/vox-ml-cli/src/commands/mens/predict_eval.rs   offline evaluation command
crates/vox-orchestrator-mcp/src/predict/            engine, route, context, supersede, telemetry, tools
crates/vox-orchestrator/src/models/select_predict.rs  chat_predict() candidate selection
crates/vox-telemetry/src/predict_events.rs          counts-only event and allowlist
crates/vox-gui/src/commands/predict.rs              Tauri commands and client newest-wins
contracts/mens/predict-latency-tiers.v1.yaml        budgets, policy, sharing verdict, default endpoint
contracts/mens/predict-offline.v1.json              recorded offline results
contracts/mens/predict-prompts.v1.json              frozen prompt wording
contracts/mens/predict-suites/                      frozen dev and gate sets
contracts/reports/predict-offline/                  per-item reports
contracts/reports/mens-predict-ttft-s1.v1.json      S1 TTFT receipt
contracts/telemetry/predict-event.v1.schema.json    telemetry row schema
contracts/gui/command-backends.v1.yaml              the `predict` module row
```

## Known limits

- The recorded rates are low for `next_prompt` and `live_ghost`, and the floor does not stop them being enabled. A minimum rate, an echo-margin floor, a few-shot prompt or a stronger model are open owner decisions.
- The offline sets are LLM-authored (`independent_human_review` false); a person has not read the 120 gate items.
- Only Apple M5 Max on Metal was measured. The offline gate binds to the base pin and set digests, not to the chip, so a result recorded on one machine enables the kinds on another; the per-host tier measurement is what separates hosts.
- CUDA and CPU are unmeasured.
- The composer UI is Phase 665 and the editor fill-in-the-middle path is out of scope.
- The served model is checked by id only. `vox mens serve` lists `id`, `object` and `owned_by` at `/v1/models` and exposes no revision or digest, so a different build served under the pinned name is not detected. The status answer carries `model.served_model` and `model.revision_verified: false` to say so, and every local request carries the same name the check confirmed.
- A kind's `enabled` in the status answer means its offline gate is open and this host's tier serves it; it is not a quality claim. Each kind also carries `gate_open` (the gate alone), `quality_floor: record_only` and, with the recorded result, `offline.pass_rate`, `n` and `beats_echo` (the rate is above the last-message echo baseline). Reading status never starts a benchmark.
