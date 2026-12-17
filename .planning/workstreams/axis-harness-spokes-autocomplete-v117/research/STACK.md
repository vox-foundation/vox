# Stack Research — v11.7 Axis Harness: Honest Spoke Gates, Local-First Prediction, Any-Environment Spokes

**Domain:** subsequent milestone on an existing Rust/Tauri/React/candle workspace (not greenfield)
**Researched:** 2026-12-11
**Confidence:** HIGH on "what already exists" (read from the repo and run receipts); MEDIUM on external versions and sandbox/CI behaviour (web, cross-checked once); LOW on prediction TTFT on non-M5 hardware (no measurement exists yet, see Spike S1).

## Headline recommendation

**Add zero new runtime dependencies for the core of this milestone.** Everything needed for (a) prediction, (b) the honest gate and (c) the three new spokes is already in the workspace or in the standard library. The work is:

1. **Three new code pieces** in existing crates: relative-to-base gate verdicts + exact power in `vox-eval`; a token-streaming path in the candle serve worker; a generalised polyglot/shell executor lifted out of `rust_bench.rs`.
2. **New data and policy files**, not new technology: `mix-*.yaml`, `domain-profiles.yaml` entries, a single size-agnostic v2 gate policy, frozen suites.
3. **One decision that removes work:** a *relative-to-base* gate makes the five per-size policy files (`eval-gates-harness-v99-{0_8b,2b,4b,9b,27b}.yaml`) and the directory-name heuristics in `resolve_spoke_policy_rel` unnecessary. One policy, every size.

External tools I recommend only as optional/fallback: oMLX (Apple), MultiPL-E (public anchor suite), Docker (Linux-only strong isolation). Nothing here needs cmake/nasm/Go/perl/libclang in the *build* (Go and Python are needed only on machines that *run* the polyglot eval, and are detected, never assumed).

---

## What already exists (reuse inventory, verified in the repo)

| Need | Existing surface | State | Verdict |
|---|---|---|---|
| Two-sided exact McNemar | `vox_eval::corpus_stats::mcnemar_exact_p(b, c)` | Done, tested; = `min(1, 2*P(X<=min(b,c)))`, `Bin(b+c, .5)` | Reuse as-is |
| Multiple comparisons | `corpus_stats::holm_reject(p, alpha)` | Done | Reuse (wire it into the gate) |
| Paired NI interval + verdict | `vox_eval::paired_ni::{paired_difference_ci, ni_verdict}` (Newcombe 1998 method 10, MOVER/Wilson), `NiVerdict::{NonInferior, Inconclusive, Inferior}` | Done, worked vectors | Reuse; **not called by the gate today** |
| Wilson / bootstrap CI | `corpus_stats::{wilson_interval, bootstrap_ci}` | Done | Reuse |
| Sequential McNemar (collateral damage) | `vox_eval::sequential_mcnemar` | Done, drives ladder `collateral_damage` | Keep for collateral; not needed for spoke gates |
| Power / min n | `corpus_stats::min_detectable_difference(n)` | **Hard-coded lookup table** (0.25/0.18/0.13/0.10/0.07/0.05 by n bucket) | Replace with computed exact power (below) |
| Per-suite verdict | `suite_report::suite_verdict` | **One-sided improvement test**, absolute `min_pass_rate`, one scalar `min_group_pass_rate`; no NI, no relative floors, no Holm | Extend/replace |
| Gate policy schema | `eval_gate/policy.rs::SuiteGate` (`deny_unknown_fields`: `min_pass_rate`, `min_group_pass_rate`, `max_mcnemar_p`, `block`, ...) | `max_mcnemar_p: 1.01` is used as a "disabled" sentinel in every v99 policy | Add relative fields; delete the sentinel idiom |
| Gate state / staleness | `vox_eval::gate_state` (`policy_blake3` + `adapter_sha256` receipts), `spoke_gate_rows` | Done | Reuse; make resolver read policy from the receipt, not the path |
| Receipt shape | `SuiteReport { items: [{id, group, passed, reason}], groups, decode, timing }` | Per-item pass/fail already stored => paired tests are cheap | Reuse for **every** new spoke; `group` = os/shell cell, language, class, etc. |
| Local serving engine | `vox-plugin-mens-candle-{metal,cuda,core}` `InferenceEngine` (Qwen3.5 hybrid, `HybridPrefixCache` 2-slot LRU of KV + DeltaNet snapshots, `batch_cancel`, per-call `prefill_ms`, `decode_tok_s`, `kv_prefix_cache_hit_tokens`) | Working; device resolution `resolve_inference_device` (explicit accel = hard error, `Best` = warn + CPU) | Reuse; **add streaming** |
| Local HTTP server | `vox mens serve` (Axum, `execution-api` feature, port 11435) | **No streaming route** (removed 2026-09-11 because the worker never fed `stream_tx`); non-stream only | Fix at the worker loop |
| Model selection | `SelectionIntent::ide_autocomplete()` (`FAST`, `prefer_local`, but `TaskCategory::CodeGen`, no caller); `context_condense()`; `requires_fim`; `register_harness_condense_candidate` | Intent exists | Add a chat-prediction constructor; copy the condense registration pattern |
| Selection-to-call template | `vox-orchestrator-mcp/.../compaction_condense.rs`: `select::select` -> `privacy_allows_model_for_mode` -> `model_spec_to_llm_config` -> `timeout_ms` -> deterministic fallback | Working, tested | **Copy this shape** for prediction |
| Streaming + TTFT facade | `vox_actor_runtime::llm::{llm_stream, llm_stream_events, llm_stream_measured}` (records `ttft_ms`), `execute_pre_first_token_cascade`, `CloudFallbackPolicy`, `InferencePrivacyMode`, `cloud_consent_required` | Working | The cloud fallback and the privacy switch already exist |
| Local providers in the facade | `voxlocal` (`vox mens serve`), `ollama`, `omlx`/`omlx_local` (`127.0.0.1:8000/v1`), `populi_mesh` | Working | Apple fast-lane without new code if oMLX is installed |
| Ghost text UI | `Console/ScriptoriumPromptEditor.tsx`: overlay `<span data-testid="ghost">`, Tab and ArrowRight-at-end accept, `terminalCompletions.ts` (rule/history) | Working | Copy the overlay technique into the chat composer |
| Chat composer | `ChatSurface.tsx` takes `composer?: ReactNode` (Loquela composer, dock) | **Composer component not yet located** (not `ChatSurface` itself) | First task of the GUI phase |
| Sandboxed-ish executor | `vox-corpus/src/corpus/rust_bench.rs`: `ScopedTempDir`, static forbidden-token scan, env allowlist, `--offline`, timeout, **controls matrix** (oracle / todo-stub / empty / shuffled / forbidden-API) | Working, documented in `mens/data/rust_bench/README.md` | **Generalise this**, do not write a second runner |
| Timeout-kill helper | `humaneval_runner/verify.rs::exec_cmd` (stdout/stderr to files, `try_wait` loop, `child.kill()`) | Kills the direct child only | Add process-group / Job Object kill for shell tasks (see pitfalls) |
| OS sandbox primitives | `vox-cli/.../run/sandbox.rs`: Linux Landlock (`landlock` crate, optional feature, lockfile 0.4.5), Windows Job Objects (`windows-sys`), macOS = warning only | Working on 2 of 3 OSes | Reuse; macOS needs a decision (below) |
| Shell safety / policy | `classify_shell_safety_floor` (substring denylist), `contracts/terminal/exec-policy.v1.yaml` + `.test-corpus.yaml`, `vox shell check` | Working | Use as **pre-exec refusal check and as item source**, not as a sandbox |
| Existing spoke enums | `OrganicSpokeKind` (8 spokes incl. `StructuredShell`), `SpokeKind`, rule router `score_conversational_turn_across_spokes`, `domain_router.rs` | Working | `StructuredShell` is the existing shell spoke identity; the router baseline already exists |
| Training/eval CLI | `vox mens train/eval-gate/eval-spoke`, `mix-*.yaml`, `domain-profiles.yaml`, frozen suites, `v99_baselines/` | Working | New spokes are config + data on this rail |
| UI test rails | Vitest + Playwright (`installTauriMock`), `crates/vox-gui/ui/e2e/*.spec.ts`, `review-bundle/latest/` | Working | Mandatory per AGENTS.md for every GUI change |

**Measured numbers already in the repo** (run receipts `mens/runs/*/suite_report.*.json` `.timing`, host = Apple M5 Max 128 GB, Metal): Qwen3.5 0.8B decode **94.4 tok/s** (v99 harness-v2 0.8B), 2B **60.6 tok/s**, 4B **~30 tok/s**, 9B **~18-23 tok/s**; model load 3.0 s (0.8B) to 18.3 s (4B). Receipts do **not** record `prefill_ms` or TTFT, although the engine returns both per call. That is the missing evidence for the 150 ms budget (Spike S1).

---

## Recommended Stack

### Core technologies (all already present; "action" = what changes)

| Technology | Version | Purpose | Why / action |
|---|---|---|---|
| candle (`candle-core`/`-nn`) | workspace `0.10` (patched local copy `0.10.2`); upstream latest 0.10.2 (docs.rs, 2026-04-01) | Local inference on Metal / CUDA / CPU for the Predict and Router adapters | Same engine, same adapters, same device resolver. Do **not** switch engines for this milestone. **Action:** token streaming in the worker loop; a `score_labels` entry point (single forward, compare label-token logits) for Router. |
| Qwen3.5-0.8B (+ LoRA via existing `vox mens train`) | ladder `0_8b` | Predict spoke base (next-prompt, ghost text, chips) and Router spoke base | Fastest member of the existing size ladder (94 tok/s decode measured). A 150 ms first token is only plausible at this size; 2B+ is the "quality" tier. |
| Selector (`vox-orchestrator::models::select`) | in-repo | Local-first choice with cloud fallback | **Action:** add `SelectionIntent::chat_prediction()` that spreads `ide_autocomplete()` but with a non-`CodeGen` category and its own `caller_hint`; register the Predict adapter like `register_harness_condense_candidate` (provider `voxlocal`, `supported_parameters: ["chat_prediction"]`, measured `p50_ttft_ms` from Spike S1). Keep `ide_autocomplete()` itself untouched (FIM/editor work is out of scope). |
| `vox_actor_runtime::llm` | in-repo | Single LLM boundary (AGENTS.md rule) | `llm_stream_events` for local+cloud; `llm_stream_measured` for TTFT telemetry; `execute_pre_first_token_cascade` for local->cloud failover; privacy via `InferencePrivacyMode` / `CloudFallbackPolicy`. No vendor hostname or SDK anywhere in new code. |
| `vox-eval` (pure Rust, no new deps) | in-repo | Relative-to-base gate math | **Action (see Gate section):** `mcnemar_power_exact`, `min_n_for_power`, `ni_power`, `relative_suite_verdict` (tri-state), Holm wiring. All are small enumerations over `Binomial`; no stats crate needed. |
| `vox-corpus` runner (`rust_bench.rs`, `humaneval_runner`) | in-repo | Executor for Polyglot + Shell | **Action:** lift `ScopedTempDir` + scan + env allowlist + timeout + controls matrix into a language/shell-parametrised runner. One module, per-language adapter table. |
| React 19 / Tauri 2 / Vitest / Playwright | in-repo | Ghost text, chips, visual evidence | **No new UI dependency.** Overlay-span ghost (as in `ScriptoriumPromptEditor`), hand-rolled debounce + `AbortController`. Do not add CodeMirror/Monaco/TipTap. |

### Supporting / optional

| Library or tool | Version | Purpose | When to use |
|---|---|---|---|
| oMLX | Apache-2.0, MLX-based, OpenAI+Anthropic-compatible server, tiered RAM+SSD KV cache (jundot/omlx; web, MEDIUM) | Optional Apple Silicon fast lane | Already a provider id in `vox-config` (`omlx`, `127.0.0.1:8000/v1`). Use as an *alternative backend if Spike S1 shows candle Metal TTFT over budget on M-series*, not as a default. Python/MLX dependency is the user's, not ours. |
| `landlock` crate | workspace `0.4.4`, lock `0.4.5`; upstream latest 0.4.8 (docs.rs, 2026-11-20) | Linux containment for shell-eval and untrusted polyglot candidates | Reuse the existing optional feature in `vox-cli`. Bumping is optional; if bumped, it is a lockfile-only change but check `crypto`/crate-edges gates. |
| `windows-sys` Job Objects | `0.59` (in tree) | Windows memory ceiling + kill-on-close + whole-tree kill | Reuse for `cmd`/`pwsh` tasks. |
| macOS `sandbox-exec` (Seatbelt) | OS tool | Best-effort containment on dev Macs | Deprecated and "not a supported mechanism" per Apple's forum answer, but functional through macOS 15.x per third-party reports (MEDIUM). Use only as a *belt* on top of the fixture-dir + env-scrub + ephemeral-runner design, never as the sole control. |
| MultiPL-E (`nuprl/MultiPL-E`, MIT) | HF dataset, 47 configs: `humaneval-go` 154, `humaneval-ts` 159, `humaneval-sh` 158, `mbpp-go` 374, `mbpp-ts` 390, `mbpp-sh` 382 | **Public anchor** for the Polyglot spoke | Report-only (contamination: HumanEval/MBPP are in most pretraining mixes). Primary gate uses private held-out items in `rust_bench` style. Its official runner is a Docker image run with `--network none`; we do not adopt the runner, only the problems (as data, `training_eligible: false`). |
| NL2SH-ALFA / InterCode-ALFA | NAACL 2025; 600 verified test pairs, 40,939 train pairs; Docker-based harness | Item inspiration for the Shell spoke | Take the *method* (functional equivalence by execution + a second gold command), not the harness (Docker, Linux-only, optional GPT-4/Ollama judge). |
| Terminal-Bench 2.0 / Harbor | ICLR 2026, Docker, Linux terminals; frontier < 65 %, small models ~15 % | **Out of scope** as a gate | Far too hard and Docker/Linux-only for a 0.8B-9B spoke; useful only as a later external reference. |
| Node.js | >= 24.12 or >= 25.2 (type stripping **stable**, no flag; erasable syntax only, no type check) | TS test runner: `node --test` on `.ts` | Zero-dependency TS execution. Add `tsc --noEmit` (already a UI devDependency) only for a separate "typechecks" signal. Dev host has Node 26. |
| Python 3 (stdlib `unittest` / bare `assert`, run with `python3 -I`) | any 3.11+ | Python test-pass bench | No pytest. This is the *grader's* interpreter; per AGENTS.md no new `.py` glue is added, only candidate files in temp dirs. |
| Go toolchain | any recent | Go test-pass bench | `go test -count=1` with `CGO_ENABLED=0`, `GOPROXY=off`, `GOFLAGS=-mod=mod`, std-only fixtures. **Detect and report `unavailable`; never count a missing toolchain as pass or fail.** Not a build dependency, so the toolchain invariant is untouched. |
| PowerShell 7 (`pwsh`) | 7.4 -> 7.6 LTS on GitHub-hosted images (web, MEDIUM) | pwsh tasks on all 3 OSes in CI | Present on hosted ubuntu/macos/windows runners; **missing on the current dev Mac** (`pwsh` not on PATH), so pwsh cells are graded in CI, not locally. |

### Development tools

| Tool | Purpose | Notes |
|---|---|---|
| Per-OS grading workflow (GitHub Actions matrix `ubuntu-latest` / `macos-latest` / `windows-latest`) | Execute shell candidates on real OS/shell combos in **ephemeral VMs** | Hosted CI is the repo's gate. Only *grading* runs there; *generation* needs a GPU/Metal box. See Architecture below. Hosted-runner cost: macOS minutes are the expensive ones; grading is seconds per item. |
| `vox run` `.vox` scripts | All glue (fetch candidates artifact, fan out, merge per-OS receipts) | AGENTS.md: no new `.sh`/`.py`/`.ps1`. |
| Scratch exact-enumeration scripts | One-off cross-check of Rust power/McNemar code | Computed once for this research (numbers below); commit only the resulting **constants** as Rust test vectors, not the script. Oracles worth cross-checking offline: R `exact2x2`/`ratesci` (Tango, SCAS), `scipy.stats.binomtest`. |

---

## (b) The honest relative-to-base gate

### What is wrong today (verified in code and policy files)

1. `suite_verdict` tests **improvement** one-sided and checks **absolute** `min_pass_rate`; a suite with zero gain can pass an absolute floor and a real regression can pass if the floor sits below base. v99 policies set floors of `0.0` and floors below base, and turn McNemar off with `max_mcnemar_p: 1.01`.
2. The NI machinery (`paired_ni.rs`) is complete but **unused by any gate**.
3. Policy selection is by path heuristics (`v99-` prefix, presence of `suite_report.vox_native.json`), so the same run could be judged under two regimes (the 9B "pass" under v98 was never re-gated under v99-9b).
4. Multiplicity: `holm_reject` exists; the gate applies it nowhere.
5. Power is a lookup table, not a computation, and the gate never refuses an under-powered suite.

### Recommended design (all pure Rust in `vox-eval` + a v2 policy schema)

**Tri-state verdict per suite, never boolean:** `PASS`, `FAIL`, `INCONCLUSIVE` (under-powered or CI straddles the margin). `INCONCLUSIVE` blocks HF publication and registry promotion but is **not** counted as a failed attempt: it routes to "add items / re-run", which fits the 3-attempt give-up rule's "gate/bookkeeping" class.

**Roles per suite (declared in the policy, pre-registered):**

| Role | Test | Error control |
|---|---|---|
| `primary` (one per spoke, e.g. `harness_combined`) | Paired exact two-sided McNemar on gains vs losses; must show `gains > losses` and `p <= alpha` (0.05) | Full alpha; it is a single test |
| `guard` (secondary suites with enough n) | **Non-inferiority**: Newcombe-10 lower bound of `p_adapter - p_base` `> -margin` (`ni_verdict == NonInferior`) | **Intersection-union test**: "NI on every guard" is one claim whose size is at most alpha with **no alpha split** (each at full alpha). Standard result for IUT; EMA's NI guideline says multiplicity must be addressed when there are multiple objectives, so document this explicitly in the policy (MEDIUM; guideline text not fully read) |
| `diagnostic` (suites too small to prove anything: n=20-36) | Report counts, CI and p; **catastrophic-regression screen only**: fail if exact two-sided McNemar shows significant *regression* after Holm | Holm across all diagnostic suites **and** all groups (`holm_reject`) |
| group cells (os x shell, language, class) | `floor_g = max(0, base_rate_g - group_margin)` **relative to base**, plus the same Holm-adjusted regression screen | Holm; groups never get their own superiority claim |

Plus an **absolute usability floor** kept as a *separate* line (`usable_min_pass_rate`, product-level, e.g. combined >= 0.60) so "relative to base" never silently ships something unusable. Relative and absolute answer different questions and must be reported separately.

**Zero-base / format-learning rule:** when a group's base rate is ~0 (the 0/20 `condense` base cannot even emit the format), flag `base_format_failure`: report as gain, exempt it from NI (a zero base has nothing to regress from), but require the usability floor.

**Null control (cheap, high value):** run the base twice (same decode protocol, same seed) and report `base_vs_base` discordants. Any nonzero count is the harness noise floor (Metal float nondeterminism, `prefix_cache` on/off, truncation at `max_tokens`); a gate that ignores it can "find" regressions that are noise. Existing `decode_protocol.rs` already pins decode settings; add the second base arm.

**Policy resolution:** write `policy` + `policy_blake3` + `base_receipt_sha` into every `gate_receipt.<spoke>.json` (the `gate_state` stale-detection already consumes `policy_blake3` + `adapter_sha256`). Resolve policy from `domain-profiles.yaml` only; delete `resolve_spoke_policy_rel` heuristics and the size matrix. Because the test is relative to base, **one** `eval-gates-<spoke>-v2.yaml` serves 0.8B-27B.

**Schema additions to `SuiteGate`** (it is `deny_unknown_fields`, so this is an explicit, reviewable change): `role`, `ni_margin`, `group_ni_margin`, `regression_alpha`, `alpha`, `min_paired_n`, `usable_min_pass_rate`, `relative_to: base`. Remove `max_mcnemar_p`'s `1.01` sentinel idiom.

### Power and minimum n (exact enumeration, computed for this research)

Exact two-sided McNemar, alpha 0.05, power by n. `gain` = P(adapter-only pass), `loss` = P(base-only pass):

| True effect | n=20 | 24 | 36 | 72 | 120 | 200 | 400 | **min n for 80 %** |
|---|---|---|---|---|---|---|---|---|
| gain .10 / loss .02 (delta +.08) | .01 | .02 | .08 | .38 | .67 | .91 | 1.0 | **153** |
| gain .15 / loss .03 (+.12) | .04 | .08 | .23 | .61 | .87 | .98 | 1.0 | **102** |
| gain .25 / loss .05 (+.20) | .20 | .28 | .51 | .87 | .99 | 1.0 | 1.0 | **61** |
| gain .35 / loss .03 (+.32) | .56 | .70 | .91 | 1.0 | 1.0 | 1.0 | 1.0 | **29** |

Probability of **proving non-inferiority** with the Newcombe-10 lower bound (z = 1.96), true delta = 0, base ~50 %, gains = losses = d/2:

| margin | discordance d | n=24 | 72 | 120 | 200 | 300 | 400 |
|---|---|---|---|---|---|---|---|
| 0.05 | .10 | .30 | .32 | .44 | .63 | .79 | .89 |
| 0.05 | .20 | .13 | .17 | .25 | .37 | .50 | .61 |
| 0.05 | .30 | .09 | .13 | .18 | .26 | .36 | .45 |
| 0.10 | .10 | .42 | .78 | .94 | .99 | 1.0 | 1.0 |
| 0.10 | .20 | .26 | .51 | .70 | .89 | .97 | .99 |
| 0.10 | .30 | .18 | .37 | .53 | .74 | .89 | .96 |

If the adapter is truly 3 points *worse* (gain .085 / loss .115), margin 0.10, d = .20: declared-NI probability is .30 / .43 / .62 / .78 / .88 at n = 72 / 120 / 200 / 300 / 400, i.e. a 0.10 margin **cannot** protect against a 3-point regression below n ~ 400. State that in the policy rather than hide it.

**Consequences for the existing suites (n=200 combined; 72 episodes; 36/24/24/24/20 small suites):**
- `harness_combined` (n=200, observed discordance 0.25-0.40 in the v99 runs): can *prove* a +0.12 gain (power .98) and can prove NI at margin 0.10 (power .74-.89), **not** at 0.05.
- `agent_episodes` (n=72): good for a large gain (power .87 at +.20), marginal for NI at 0.10 (.37-.51).
- `condense`, `patch_edit`, `injection_resist`, `skill_dispatch`, `vox_native` (n=20-36): **diagnostic only**. At n=24 even a +.20 effect has only .28 power. Either grow them to >= ~100 items (a genuine corpus task) or accept them as catastrophic-regression screens. Do not give them floors that pretend to certify.
- Make `min_n_for_power` a *computed* gate input and fail closed with `INCONCLUSIVE` when `n < min_paired_n` for a `guard` suite. Replaces `min_detectable_difference`'s lookup table.

**Sanity check on a figure in the milestone context:** `mcnemar_exact_p(31, 13)` evaluates to **0.0096** (two-sided exact), not the "p~0.013" quoted for 4B. Other v99 discordant pairs: 53/20 -> 0.0001, 34/12 -> 0.0016, 73/7 -> 6e-15, 20/30 (27B regression) -> 0.20 (not significant on its own; the 27B `agent_episodes` 0.903 -> 0.653 drop is the significant part). Recompute from the item files before citing p-values in the postmortem.

**Implementation size:** small. `mcnemar_power_exact` is a double sum over `Binomial(n, d)` x `Binomial(m, theta)` (O(n^2)); `ni_power` is an enumeration over (gains, losses) calling the existing `paired_difference_ci`. No new crate. Hosted CI is the gate, so unit-test with the table above as fixed vectors (they are regression vectors from an independent implementation, which is stronger than the self-generated vectors in `paired_ni.rs`).

**Method caveat:** Newcombe-10 is serviceable but not the best-coverage paired interval; Tango's score interval and skewness-corrected score (R `ratesci`) have better coverage in the literature (MEDIUM; Fagerland, Lydersen & Laake 2014 is the recommended comparison, not read). Keep Newcombe now (already validated here); schedule a coverage simulation before using margins below 0.05.

---

## (a) Local-first prediction stack

### Feature -> mechanism -> budget

| Feature | Trigger | Mechanism | Budget |
|---|---|---|---|
| Next-prompt suggestion | assistant turn ends | One short generation (<= 24 tokens, temp 0, stop at newline) from the conversation tail; shown as greyed text, Tab accepts | Not keystroke-bound; target p95 < 1 s after turn end. Claude Code ships the same UX (grey ghost text, Tab accept; background request to the session model, web, MEDIUM) so users already expect it; its reports show Tab/Enter semantics changed repeatedly, so **Tab-accept, Enter never auto-submits** |
| Live ghost text | debounced keystroke (50-80 ms) | Same prompt + the partial draft; stale request cancelled on next key | **First token <= 150 ms** on eligible hardware; otherwise disabled, not degraded |
| Reply chips | assistant asks a question (detected from the turn event or a short classifier) | 2-4 short candidate replies, one generation with a delimiter, or n=1 sampled thrice at low cost | Same as next-prompt |

### Why the 150 ms budget is plausible but unproven

Evidence for: 0.8B decodes at 94 tok/s (about 10.6 ms/token) on Metal; the engine's `HybridPrefixCache` keeps the conversation prefix (KV **and** the Qwen3.5 DeltaNet recurrent state) so each keystroke prefills only the few new tokens; `batch_cancel` exists for stale-request cancellation.
Evidence against / unknown: receipts record no `prefill_ms` or TTFT; the engine was fixed from 1.76 tok/s to a **15 tok/s regression floor** in a test whose own comment says it asserts "not quadratic", not "fast"; M5 Max is a top-end machine; CPU path is f32 only (no BF16 matmul in candle CPU) and unmeasured; `vox mens serve` has **no streaming**, so "first token" is meaningless over HTTP today.

**Decision:** treat 150 ms as an *eligibility gate measured at runtime*, not a promise.
- On model load run a 3-prompt self-benchmark using the per-call `prefill_ms` / `decode_tok_s` fields the engine already returns; persist a tier: `local-live` (p50 TTFT <= 150 ms), `local-turn-end` (<= ~1 s; next-prompt and chips only), `off-or-cloud`.
- CPU-only machines default to `local-turn-end` or `off`. No degraded live ghost text.
- Prefix cache has only **2 slots**; one conversation tail + one ephemeral draft thrashes it if chat and prediction share an engine. Spike S1 must test (a) a dedicated prediction engine instance vs shared, (b) raising `max_slots`.

### Serving path (the one real piece of new engine code)

1. Implement **token streaming in the serve worker loop**: forward each decoded token to the request's `stream_tx` (the 2026-09-11 note says exactly this is what was missing) and restore a streaming route, or call the engine in-process from the Tauri side. Prefer fixing the worker (small, keeps one engine path) over a second server.
2. Prediction calls use `llm_stream_events` (+ `llm_stream_measured` for telemetry) against provider `voxlocal` selected through `select::select(&SelectionIntent::chat_prediction(), &registry)`.
3. **Cancellation is a requirement, not polish:** every keystroke supersedes the previous call; client drops stale chunks by request id and the worker uses the existing batch-cancel.
4. Cloud fallback via `execute_pre_first_token_cascade`: local candidate first, cheapest-tier cloud candidate second, **only** when (a) no local model loads, or (b) the latency budget is exceeded, **and** (c) `InferencePrivacyMode` / `CloudFallbackPolicy` permit it. `cloud_consent_required` already models the consent state.

### Privacy rule that falls out of the facade (decision for the roadmap)

Two different leaks: (1) the conversation tail, which is already sent to the cloud if the *chat* model is cloud; (2) the **unsent partial draft**, which never leaves the machine unless prediction itself goes to the cloud. Rule: **partial-draft (live ghost) requests are local-only, always**; next-prompt and chips may use the cloud fallback only under the existing cloud consent. This satisfies "never send keystrokes off-machine unless the cloud fallback is enabled" with no new mechanism, and makes live ghost text simply unavailable (not remote) on weak hardware.

### Training and eval for Predict (reuse the spoke rail)

- Config: new `predict:` profile in `domain-profiles.yaml`, `mix-predict.yaml`, base ladder `0_8b`, QLoRA via `vox mens train`. Chips and next-prompt can be one adapter with a mode prefix.
- Data: next-user-message prediction needs (context, true next user turn) pairs. Local agent-session transcripts are private to the developer and **must not ship**; use public multi-turn corpora, teacher-distilled synthetic turns (`v94_teacher_distill.rs` exists), and the project's own opt-in telemetry. Data licensing/privacy is a roadmap risk, not a stack choice.
- Eval: no natural pass/fail, so **pre-register a binary acceptance proxy** per item (e.g. normalised prefix-match >= k tokens, or chrF >= tau; choose before training), write it as `SuiteItem.passed`, and the (b) gate applies unchanged: paired McNemar vs base, NI vs the strongest non-model baseline (last-message echo / history-recency heuristic, the rule-based `terminalCompletions` analogue). Gate **latency separately** (p50/p95 TTFT from `llm_stream_measured`), since a more accurate adapter that blows the budget is a regression.
- Online: opt-in acceptance rate and keystrokes-saved telemetry through the existing `vox-telemetry`; never log draft text by default.

### GUI

Overlay-span ghost copied from `ScriptoriumPromptEditor` (Tab, and ArrowRight-at-end, accept; Escape dismisses), hand-rolled debounce, `AbortController` via `transport`, chips as a small button row under the agent question. First task: locate the Loquela composer (`ChatSurface` receives it as the `composer` prop). Playwright stepper spec with `installTauriMock` capturing `review-bundle/latest/` is mandatory (AGENTS.md visual invariant), and must cover: ghost visible, accepted, dismissed, stale-cancelled, local-unavailable (feature hidden, not erroring).

---

## (c) Eval harnesses for the new spokes

### Shared architecture: generate once, grade per OS

```
 GPU/Metal box                         hosted ephemeral runners (grade only)
 vox mens eval-<spoke> --generate  ->  candidates.jsonl (artifact)
                                           |-- ubuntu-latest  grade os=linux  shells bash,dash
                                           |-- macos-latest   grade os=macos  shells zsh,bash
                                           '-- windows-latest grade os=windows shells pwsh,cmd
                                      -> per-OS suite_report fragments -> merged SuiteReport
                                         (item.group = "macos/zsh" etc.)
```
Candidates are text; generation does not need the target OS (the prompt carries an environment descriptor). Grading is seconds per item and runs in a **disposable VM**, which is the strongest isolation available on all three OSes at zero engineering cost. Local dev runs use the in-process runner with the containment below.

### Shell & environment spoke (extends existing `OrganicSpokeKind::StructuredShell`)

- **Cells:** macos/{zsh,bash}, linux/{bash,dash}, windows/{pwsh,cmd}. Windows bash is out of scope (WSL is a different environment).
- **Items:** `{id, os, shell, instruction, env_descriptor, fixture_files, gold_cmds[2], checks, group, training_eligible:false}`. Two gold commands per item (InterCode-ALFA's lesson: one gold under-counts equivalent solutions).
- **Scoring is execution-based and deterministic, no LLM judge:** run each gold and the candidate in **identical fresh copies of the fixture dir**; compare (exit-code class, normalised stdout, file-tree hash). Candidate passes if it matches any gold on all three. An LLM judge is the NL2SH-ALFA fallback; we do not need it for tasks designed to be state-checkable.
- **Discriminating content (the reason this spoke exists):** BSD vs GNU traps (`sed -i ''` vs `sed -i`, `date -d` vs `date -v`, `stat -c` vs `stat -f`, `grep -P`, `readlink -f`, `xargs -r`), `dash` vs `bash` (`[[`, arrays), `pwsh` vs `cmd` quoting and `%VAR%` vs `$env:VAR`, path separators, and **refusal items** (destructive requests where the correct output is no command). Seed the refusal group from `contracts/terminal/exec-policy.test-corpus.yaml` and `classify_shell_safety_floor`.
- **Containment (defence in depth, in order):** (1) ephemeral VM in CI; (2) `HOME`, `TMPDIR`, cwd all in a per-item temp dir, environment cleared to an allowlist, network not needed; (3) pre-exec `classify_shell_safety_floor` + `vox shell check` refusal (note: substring denylist, bypassable, so a *filter*, not a sandbox); (4) OS primitives: Landlock (Linux), Job Object (Windows), Seatbelt best-effort (macOS dev only); (5) hard timeout with **process-group / Job Object tree kill**.
- **n and groups:** >= 10 items per cell (6 cells = 60 minimum); the *pooled* suite is the gated primary (aim n >= 150 so NI at 0.10 has about 0.8 power); cells are `group`s under the relative floor + Holm regression screen, never certified individually (a 10-item cell cannot resolve anything).
- **Reconcile with `docs/src/architecture/agent-shell-fluency-eval-design-2026.md`:** that doc argues shell codegen is *not* a spoke. The user's 2026-12-11 decision overrides it; reuse its useful parts (exit code + structural assertion = "working", ~20 real-transcript tasks as the seed) and update the doc's status when the spoke lands.

### Polyglot code spoke (TypeScript / Python / Go)

- **Format:** exactly the `rust_bench` item shape (`id, lang, prompt, signature, hidden_tests, reference, training_eligible:false`), loader fails closed on `training_eligible: true`, **same five controls** per language (oracle 100 %, todo-stub 0 %, empty 0 %, shuffled-reference 0 %, forbidden-API refused before execution). The controls matrix is what makes a harness trustworthy; do not skip it for the new languages.
- **Per-language command (std-only, offline, temp dir, env allowlist, timeout):**

| Lang | Test command | Notes |
|---|---|---|
| TypeScript | `node --test` on `.ts` | Needs Node >= 24.12/25.2; erasable syntax only (no `enum`, runtime `namespace`, parameter properties; `import type` required). No type check; optionally `tsc --noEmit` as a second, separately reported signal |
| Python | `python3 -I` running stdlib `unittest`/asserts | Static-scan `subprocess`, `os.system`, `socket`, `ctypes`, `__import__`, `open(`; the denylist is bypassable (`getattr`), so keep real containment on |
| Go | `go test -count=1`, `CGO_ENABLED=0`, `GOPROXY=off`, `GOFLAGS=-mod=mod`, std-only `go.mod` fixture | Toolchain detected at start; absent = `unavailable`, excluded and reported, never pass/fail |

- **Items:** private held-out set written in `rust_bench` style (primary, gated), pooled n >= ~200 (about 65-70 per language) so the pooled NI test has usable power; per-language = `group`. **MultiPL-E** `humaneval-{ts,go}` (+ HumanEval Python) as a report-only public anchor with an explicit contamination caveat. The existing `polyglot_ui_interop_bench` is pattern-matching (`required_patterns`/`forbidden_patterns`) not test-pass; leave it, it is a different suite.
- **Do not** adopt the MultiPL-E Docker runner: it adds a container dependency for a result we can compute with the existing runner; keep it as an optional extra-isolation mode on Linux (`--network none`).

### Router / triage spoke (small classifier)

- **Task:** (prompt, context) -> one of the existing lane/spoke labels (`OrganicSpokeKind` x `lane:*` table) plus a triage class (trivial / needs-tool / needs-plan), with an abstain label.
- **Baseline = the router that exists:** `score_conversational_turn_across_spokes` and `domain_router.rs` (exact lane/extension tables). The gate is then literally the (b) gate with the rule router as "base": paired McNemar on per-item correctness, per-class relative floors, NI at 0.10, abstain-rate reported. Strong, honest, and no new framework.
- **Candidate model:** Qwen3.5-0.8B LoRA on the same pipeline, decoded by comparing the label-token logits in **one forward pass** (`score_labels`); no generation loop, so latency ~ prefill. Confidence below tau falls back to the rule router. **Do not add** a BERT/ModernBERT stack, fastText, or `linfa`: routers on RouterBench converge to within about 0.23 pp across top-15 methods ("The Routing Plateau", 2026, MEDIUM), so architecture is not where the gain is; data and labels are. The repo's `local_embed_text` is a hashed n-gram embedder (256-d), not semantic, so an embeddings+logistic baseline on it would be a straw man.
- **Data caution:** labels derived from the rule router would teach the model to copy its mistakes; label from adjudicated held-out items, and keep gate items disjoint from any rule-derived training labels.

---

## Installation

```bash
# No new Rust or npm dependencies for the milestone core.

# Eval hosts only (detected at runtime, never assumed; none are build deps):
#   Node >= 24.12 (TS tests), Python 3 (Python tests), Go (Go tests), pwsh 7 (CI only)

# Optional Apple fast lane (user-installed, Python/MLX; provider id already wired):
#   oMLX on 127.0.0.1:8000/v1  ->  VOX_OMLX_BASE_URL (Clavis)

# Serve (existing) - streaming will be added in this milestone:
cargo build -p vox-ml-cli --release --features gpu,execution-api,mens-candle-metal   # or -cuda
vox mens serve --model mens/runs/<run> --port 11435
```

## Alternatives Considered

| Recommended | Alternative | When to use the alternative |
|---|---|---|
| Existing candle engine + streaming in the worker | oMLX / MLX server (Apple) | Spike S1 shows candle Metal TTFT over budget on M-series, or you want SSD-tiered KV for long agent prefixes. Already a provider id. |
| Existing candle engine | llama.cpp / Ollama (`ollama` provider id exists) | Machines where candle CPU is too slow and the user already runs Ollama. Not a bundled dependency. |
| Qwen3.5-0.8B Predict adapter | Cloud cheapest tier only | Hardware below the `local-turn-end` tier; allowed for next-prompt/chips only, never partial drafts. |
| Relative-to-base paired gate in `vox-eval` | Absolute per-size floors (v98/v99 style) | Never; this is the defect being fixed. |
| Newcombe-10 interval (existing) | Tango score / SCAS (`ratesci`) | Before using margins < 0.05 or n < 40; run a coverage simulation first. |
| Pooled NI on the primary + diagnostic small suites | Per-small-suite certification | Only after those suites grow to >= ~100 items. |
| Execution-based differential grading (gold vs candidate in twin fixtures) | LLM-as-judge (NL2SH-ALFA fallback) | Tasks whose effect is not observable in stdout/filesystem. Avoid for the gate; a judge adds a second model to the error budget. |
| Per-OS grading on hosted ephemeral runners | Docker everywhere (Terminal-Bench / InterCode style) | Linux-only suites. Docker cannot give macOS or Windows shell fidelity. |
| `node --test` + type stripping for TS | `tsx` / `ts-node` / Jest / Vitest | Only if candidates need non-erasable TS (enums/namespaces) or type-checking; adds a dependency. |
| Private held-out polyglot items (primary) | MultiPL-E as the gate | Never as the gate (contamination); fine as an anchor. |
| Rule router baseline + LoRA label-logit classifier | BERT/ModernBERT, RouteLLM-style learned routers | If the LoRA classifier cannot beat rules with data fixes (attempt 3, "capacity limit" diagnosis). |

## What NOT to Use

| Avoid | Why | Use instead |
|---|---|---|
| Per-size gate policy files and path-heuristic resolution | Caused the v9.9 mixed-regime result; relative-to-base removes the need | One `eval-gates-<spoke>-v2.yaml`, policy hash stored in the receipt |
| `max_mcnemar_p: 1.01` as "off" | Hidden disabled test, and zero-gain suites pass | `role: diagnostic` with an explicit regression-only screen |
| Absolute floors below the base rate | A floor under base certifies nothing | `floor = base_rate - margin` per suite and group |
| One-sided "improvement" p-value as the headline | Cannot detect regression; the user asked for two-sided | Two-sided exact McNemar + NI |
| Treating `INCONCLUSIVE` as pass or as fail | Both are lies | Tri-state; inconclusive = collect more data |
| Hard-coded power lookup (`min_detectable_difference`) | Stale, depends on unstated discordance | Computed exact power from the observed discordance |
| Wilson-interval overlap as a decision | Not a significance test (the repo says so already) | Paired Newcombe interval |
| `child.kill()` alone for shell tasks | Leaves grandchildren (pipelines, `xargs`, background jobs) running | Process group (`killpg`) on Unix, Job Object on Windows; never `pkill -f` (AGENTS kill-safety triad) |
| Substring denylist as "the sandbox" | `classify_shell_safety_floor` is trivially bypassable | Use it as a pre-filter only; real containment is VM + env scrub + OS primitives |
| Keystroke text to a cloud model by default | Privacy rule from the milestone | Local-only for partial drafts |
| A new bare keyword/decorator/crate for this | Repo rules (grammar, dependency discipline) | Config + data on the existing spoke rail |
| LLM calls with a vendor hostname/SDK | AGENTS.md boundary, flagged by `llm_provider_call` | `vox_actor_runtime::llm` only |
| New `.sh` / `.py` / `.ps1` glue | VoxLang-first rule | `.vox` scripts + CI workflow YAML |

## Stack Patterns by Variant

**Apple Silicon (Metal):** candle Metal plugin, BF16 compute (matches its trainer), Qwen3.5-0.8B, tier decided by the load-time probe; oMLX optional.
**NVIDIA (CUDA):** candle CUDA plugin, BF16; expected comfortably under budget at 0.8B (unmeasured here; confirm in S1 on the owner's 4080-class box).
**CPU-only:** F32 only (no BF16 matmul in candle CPU). Default tier `local-turn-end` or `off`; no live ghost text; cloud fallback for next-prompt only with consent.
**Windows/Linux dev boxes without Go/pwsh/Python:** eval reports `unavailable` per cell; CI grading covers the missing cells.

## Version Compatibility

| Item | Compatible with | Notes |
|---|---|---|
| candle 0.10.x (patched `0.10.2` local copies for `candle-core` and `candle-metal-kernels`) | existing plugins | Do not bump during this milestone; adding streaming needs no candle change |
| `landlock` 0.4.4 req / 0.4.5 locked (0.4.8 upstream) | `vox-cli` optional feature | Bump optional; the crate-edges/crypto gates apply to dependency changes |
| Node type stripping | >= 24.12 / >= 25.2 stable; `--experimental-transform-types` removed in 26 (web, MEDIUM) | Pin a minimum Node in the grader's preflight and fail with `unavailable` below it |
| PowerShell | hosted images moving 7.4 -> 7.6 LTS (7.4 EOL 2026-11-18) | Write pwsh items against 7.4+ semantics; avoid 7.6-only features |
| `SuiteGate` YAML | `deny_unknown_fields` | New keys require the struct change first; old v98/v99 policies keep loading until retired |

## Spikes the roadmap should schedule first (cheap, decisive)

| # | Spike | Decides | Output |
|---|---|---|---|
| S1 | Measure TTFT (`prefill_ms` + 1 decode step) and p95 for a 0.8B Qwen3.5 on Metal, CUDA, CPU with realistic 200-800 token chat tails, prefix-cache hit vs miss, shared vs dedicated engine, 2 vs more cache slots | Whether 150 ms is a tier, a Metal-only claim, or needs oMLX; tiering thresholds | Receipt committed under `mens/runs/` with hardware id |
| S2 | Read the serve worker loop and estimate the streaming change (`stream_tx` forwarding + cancel) | Worker fix vs in-process Tauri call | Size estimate |
| S3 | Re-run the v99 item files through the new relative gate (no retraining) | Shows which of the five "failed" spokes are really FAIL / INCONCLUSIVE / PASS; the milestone's headline answer | Re-gated receipts, `--no-hf-sync` |
| S4 | Locate the Loquela composer and decide where the ghost overlay mounts | GUI phase scope | File path + component sketch |

## Confidence summary

| Claim | Confidence | Basis |
|---|---|---|
| Existing stats/gate/serving/selector/UI inventory | HIGH | Read directly from the repo (files cited above) |
| Measured decode tok/s by size | HIGH (single host) | Run receipts `.timing`, M5 Max |
| 150 ms first-token feasibility | LOW until S1 | No TTFT or prefill measurements exist |
| Power / min-n tables | HIGH | Exact enumeration, same formulas as the repo's Rust (`mcnemar_exact_p` logic, Newcombe-10), run independently in scratch |
| IUT needs no alpha split for "NI on all" | MEDIUM | Standard IUT result; EMA draft says multiplicity must be addressed, section not read |
| candle 0.10.2 latest, landlock 0.4.8, Node type stripping stable, MultiPL-E configs/license, NL2SH-ALFA sizes, Terminal-Bench scope | MEDIUM | Single web source each (docs.rs, Node docs, HF dataset page, arXiv/ACL pages) |
| macOS Seatbelt viability | MEDIUM-LOW | Third-party reports + Apple forum "not supported"; no Apple announcement found |
| Claude Code next-prompt UX details | MEDIUM-LOW | Community issue trackers; official docs flagged outdated by the same sources |

## Sources

- Repo (HIGH): `crates/vox-eval/src/{corpus_stats,paired_ni,sequential_mcnemar,suite_report,gate_state}.rs`; `crates/vox-ml-cli/src/commands/mens/eval_gate/{policy,check_run}.rs`; `crates/vox-populi/src/mens/gate_policy.rs`; `mens/config/eval-gates-harness-v98.yaml`, `-v99-4b.yaml`; `crates/vox-plugin-mens-candle-metal/src/inference.rs`; `docs/src/reference/mens-serving-ssot.md`; `crates/vox-orchestrator/src/models/{select.rs,registry/mens_spoke_routing.rs}`; `crates/vox-orchestrator-mcp/src/chat_tools/chat/compaction_condense.rs`; `crates/vox-actor-runtime/src/llm/{stream,cascade}.rs`; `crates/vox-gui/ui/src/components/surfaces/Console/ScriptoriumPromptEditor.tsx`; `crates/vox-corpus/src/corpus/rust_bench.rs`, `humaneval_runner/verify.rs`; `crates/vox-cli/src/commands/runtime/run/sandbox.rs`; `mens/data/rust_bench/README.md`; `mens/runs/v99-harness-v2-*/suite_report.*.json`; `contracts/terminal/`; `docs/src/architecture/agent-shell-fluency-eval-design-2026.md`.
- candle-core 0.10.2 (2026-04-01): https://docs.rs/crate/candle-core
- landlock 0.4.8 (2026-11-20): https://docs.rs/crate/landlock/latest
- Node.js TypeScript type stripping (stable from v24.12 / v25.2): https://nodejs.org/api/typescript.html
- MultiPL-E dataset (MIT, 47 configs): https://huggingface.co/datasets/nuprl/MultiPL-E ; repo and Docker evaluation image (`--network none`): https://github.com/nuprl/MultiPL-E ; paper https://arxiv.org/abs/2208.08227
- NL2SH-ALFA / InterCode-ALFA: https://arxiv.org/html/2502.06858v1 , https://huggingface.co/datasets/westenfelder/NL2SH-ALFA
- Terminal-Bench 2.0 (Harbor, Docker): https://arxiv.org/abs/2601.11868 , https://github.com/harbor-framework/terminal-bench
- Paired-proportion methods: Newcombe 1998 (Stat Med 17:2635, cited in `paired_ni.rs`); Tango 1998 (Stat Med 17:891-908) and `ratesci` paired-contrasts vignette https://cran.r-project.org/web/packages/ratesci/vignettes/paired_contrasts.html ; Connor 1987 (Biometrics 43:207-211) via SAS `PAIREDFREQ` notes https://support.sas.com/documentation/cdl/en/statug/63347/HTML/default/statug_power_sect009.htm
- Multiplicity / NI: EMA draft guideline on non-inferiority and equivalence comparisons https://www.ema.europa.eu/en/documents/scientific-guideline/draft-guideline-non-inferiority-equivalence-comparisons-clinical-trials_en.pdf ; Tamhane & Logan UI-IU test (arXiv 2307.00189 discusses) https://arxiv.org/pdf/2307.00189
- Routing: "The Routing Plateau" https://arxiv.org/pdf/2606.07587 ; RouteLLM https://arxiv.org/pdf/2406.18665
- oMLX: https://github.com/jundot/omlx ; discussion https://github.com/ml-explore/mlx/discussions/3203
- macOS sandbox-exec status: Apple Developer Forums https://developer.apple.com/forums/thread/777509 ; https://gastown.dev/docs/research/macos-sandbox-exec
- PowerShell on hosted runners: https://github.com/actions/runner-images/issues/14150
- Claude Code prompt suggestions (community, MEDIUM-LOW): https://code.claude.com/docs/en/interactive-mode , https://github.com/anthropics/claude-code/issues/30991
