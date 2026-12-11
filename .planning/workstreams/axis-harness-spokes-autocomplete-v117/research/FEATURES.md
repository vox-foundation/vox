# Feature Research

**Domain:** Local-first prediction in an agent chat UI + new MENS spokes (Predict, Shell & environment, Polyglot code, Router/triage) + spoke lifecycle governance
**Milestone:** v11.7 (phases start at 662)
**Researched:** 2026-12-11
**Confidence:** MEDIUM-HIGH. Repo-surface findings and the Claude Code / Cursor / RouteLLM / Aider / Terminal-Bench facts are verified against primary sources (HIGH). Latency budgets and the Predict data-volume estimate are design inferences, flagged LOW.

Source tags used below: [repo] read in this checkout, [web-primary] vendor/paper page fetched this session, [web-secondary] search-result summary only, [infer] my design recommendation, not sourced.

---

## 0. What already exists (reuse map)

| Need | Existing surface | State | Reuse note |
|---|---|---|---|
| Ghost-text accept UX | `Console/ScriptoriumPromptEditor.tsx` L248: Tab, or ArrowRight at end-of-input, accepts `ghostSuffix`; renders `data-testid="ghost"` span at `opacity-60` | Working, terminal only | Copy the key contract; extract a shared `useGhostText` hook rather than duplicate (ChatSurface is already 2034 lines, so do not grow it) |
| Rule/history completions | `Console/terminalCompletions.ts` (`ghostSuffix`, `TerminalSuggestion`, badge kinds incl. `HIST`) | Working | Stays as the zero-latency tier; the model tier only fills when rules return nothing |
| Local-first model pick | `SelectionIntent::ide_autocomplete()` in `crates/vox-orchestrator/src/models/select.rs` (`axes: FAST`, `prefer_local: true`, `complexity: 3`, hint `"ide-autocomplete"`) | **No caller** (only `select_tests.rs`) | First caller is this milestone. `with_fim` / `requires_fim` exist but chat prediction is prefix continuation, not infill: do not set FIM for chat |
| Cheapest-cloud fallback | `SelectionAxes::COST_FIRST`, `max_cost_usd_per_call` on intents; `models/autonomic.rs` | Exists | Fallback = same intent with `prefer_local:false` and a cost cap |
| Chat composer dock | `ChatSurface.tsx` `data-testid="chat-composer-dock"`, `humane-session-wrapup-card` (inline suggestion card above composer) | Pattern exists | Chips and the next-prompt placeholder live in the same dock |
| Session logs with redaction | `vox-terminal-core`: `transcript.rs` (`TranscriptEvent`, `TranscriptKind::Submitted/…`), `corpus/curate.rs` (`DefaultPolicy` keeps submitted intents + accepted/corrected outcomes), `corpus/redact.rs`, `corpus/writer.rs` (JSONL, flush per write) | Terminal transcripts only; chat-turn logs not confirmed | Label source for Predict. Verify in phase research whether Axis chat turns reach the same sink |
| Rule-based intent classifier | `Console/intentRouter.ts` (`classifyPromptIntent`: shell/nu/vox/agent/slash) | Heuristic regexes | Becomes the Router spoke's cheap pre-filter and its baseline to beat |
| Frozen harness suites | `mens/data/harness_suites/{condense_followup,injection_resist,patch_edit,skill_dispatch,vox_native}.v1.jsonl` (20/24/24/24/36), `agent_episodes/episodes.v1.jsonl` (72) | Frozen, 200-item composite | Template for Shell/Polyglot/Predict suite shape (`id`, `group`, task payload, deterministic checker) |
| Compile-and-test bench | `mens/data/rust_bench/items.v1.jsonl` (80), `polyglot_ui_interop_bench/items.v1.jsonl` (64; `required_patterns`/`forbidden_patterns`, `training_eligible:false`) | Exists | `training_eligible:false` is the decontamination convention to copy. NB: "polyglot" in this repo means UI-framework migration (Svelte 5 runes etc.), not TS/Python/Go: name the new bench `polyglot_code_bench` to avoid collision |
| Gate machinery | `eval-gates-*.yaml` (per suite: `min_problem_count`, `min_pass_rate`, `max_mcnemar_p`, `block`, `require_report`), `gate_receipt.<spoke>.json` keys `gates, inputs, overall_passed, policy, policy_blake3, run_dir, schema, source_commit, spoke, timestamp_unix`; `spoke_gates.json` rows have `state` (e.g. `needs_re_gate`), `policy_blake3`, `applies`; a `leakage` gate (n-gram overlap, "8 suite(s), 21 file(s)") | Working | Scorecard and ledger extend these records; do not invent a parallel receipt format |
| Per-item outcomes across sizes | `mens/runs/v99-harness-v2-{0_8b,2b,4b,9b,27b}/suite_report.*.ckpt.jsonl` and `v99_baselines/qwen35_*` base reports | On disk | Free supervised labels for the Router spoke (see 4) |
| Shell safety policy | `contracts/terminal/exec-policy.v1.yaml` + `vox shell check` | Exists | Shell spoke must be gated by it, not bypass it |

---

## 1. Prediction in the agent chat UI

### 1.1 Reference behaviour (verified)

**Claude Code prompt suggestions** [web-primary: code.claude.com/docs/en/interactive-mode]:
- After a response, a short background request to the *same model as the session* predicts the next prompt, shown grayed in the empty input. First-session-open example is derived from recent git history.
- Accept: `Tab` or `Right arrow` places it in the input, then `Enter` submits. Typing dismisses. (Third-party issue reports say older docs claimed Enter accepts-and-submits and users asked to decouple acceptance from execution [web-secondary: claude-code issues 25787, 57449]; the current doc wording is Tab/Right then Enter. Treat "fill, never auto-send" as the settled UX.)
- Cost control: reuses the prompt cache, so it is "mostly cache reads plus a few output tokens".
- Skip conditions (documented): cold prompt cache, after first turn in some sessions, previous response ended in error, plan mode, near usage limit, teammate sessions in agent teams.
- Adaptive back-off: notice "Showing fewer prompt suggestions" when many are left unused in a row; using one restores frequency.
- Off switches: `/config` toggle, `promptSuggestionEnabled` setting, `CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION=false` (env wins), org-level via managed settings. Print mode emits a `prompt_suggestion` stream message only with `--prompt-suggestions`.
- Known failure mode worth designing against: users do not discover Tab (issue "need an inline Tab hint") and Tab collides with editor/terminal bindings [web-secondary].

**Cursor Tab** [web-primary: cursor.com/blog/tab-rl, 2025-09-12]: online RL to *not show* bad suggestions. Result 21% fewer suggestions, 28% higher accept rate. The worked reward is +0.75 accepted, -0.25 rejected, 0 not shown, so a policy shows a suggestion only when P(accept) >= 25%. Production reward is more complex. Checkpoints roll out and collect fresh data in 1.5-2 h. I found no independent verification of the 21%/28% numbers (vendor claim).

**Copilot metrics** [web-primary: docs.github.com copilot metrics; web-secondary: Ziegler et al. arXiv 2205.06537]: acceptance rate = accepted / generated completions; research found accept rate of shown suggestions predicts perceived productivity better than other measures; "persistence" (does accepted text survive unedited) is a research measure, not a dashboard field.

**Smart-reply chips reality check** [web-secondary]: Google's 2016 Smart Reply assisted ~10% of mobile Inbox replies; an academic study (N=72) found a smart reply chosen 6.24% of the time (indicative only). Google Agent Assist defines trigger rate, click-through, effective CTR and an *edit rate* (compare suggestion with the user's actual next message). Expect single-digit-to-low-teens uptake; do not set a 50% accept bar.

### 1.2 Table stakes

| Feature | Why expected | Complexity | Notes / dependencies |
|---|---|---|---|
| Next-prompt suggestion after each agent turn, shown as gray text in empty composer | Claude Code set the expectation; user asked for it by name | MEDIUM | New `usePromptPrediction` hook + ghost span in the composer; first caller of `ide_autocomplete()`. Generate only after turn-complete event, cancel on any keystroke |
| Accept with Tab or Right-arrow (at end of input), fills composer, never sends | Parity with Claude Code and with existing `ScriptoriumPromptEditor` contract | LOW | Reuse key logic; Enter on empty composer must not send the ghost |
| Dismiss: typing, Esc, switching session/branch | Claude Code: typing dismisses | LOW | Also dismiss on agent starting a new turn and on composer blur |
| Inline "Tab" affordance hint (kbd chip) on first N appearances | Discoverability is a known complaint [web-secondary] | LOW | Persist "hint seen" in UI prefs; Playwright stepper must capture it |
| Live ghost text while typing (prefix continuation) | User decision | MEDIUM-HIGH | Debounce + cancellation + stale-result guard (drop any result whose prefix no longer matches the buffer). Keep rule/history tier (`terminalCompletions`) first; model tier fills only on miss |
| Suggested reply chips when the agent asks a question | User decision | MEDIUM | **Two sources**: (a) structured asks (agent tool call with options) give chips deterministically with no model; (b) free-text questions need Predict. Build (a) first |
| Chip click / number-key fills composer (does not auto-send) | Claude Code's own "You should know" UI uses `1/2/0` keys as precedent [web-primary] | LOW | Auto-send only for explicit binary approvals, and those already belong to the approval card (`TerminalApprovalCard`), not Predict |
| Global off switch, per-feature toggles (next-prompt, live ghost, chips), env override | Claude Code ships all three levels | LOW | Settings + one env var; default for cloud fallback is OFF (see privacy) |
| Skip rules (section 1.4) | Wrong suggestions are worse than none (Cursor's whole thesis) | MEDIUM | Pure function `shouldSuggest(state)`, unit-testable, no model needed |
| Adaptive back-off after consecutive ignored suggestions | Claude Code does it | LOW | Counter in session state; reset on accept |
| Local telemetry of shown/accepted/dismissed/edited (stays on machine) | Cannot improve or gate without it | MEDIUM | Local JSONL via existing redaction path; upload only through the explicit `vox telemetry` opt-in (ADR-023) |
| Playwright visual stepper spec for every new surface | Repo invariant (GUI Visual Verification) | MEDIUM | Ghost, chips, hint, back-off, disabled states, light/dark; use `installTauriMock*` |

### 1.3 Differentiators

| Feature | Value | Complexity | Notes |
|---|---|---|---|
| Abstention-trained Predict: model (or head) learns when NOT to suggest, with Cursor-style utility (+0.75 / -0.25 / 0) | Higher accept rate with fewer suggestions; the core quality lever | HIGH | Start with a calibrated confidence threshold (suggest iff p >= 0.25) on a plain spoke; RL-style online learning is v2+ |
| Partial accept (accept next word / next clause) | Long guesses are often half-right; measured separately from full accept | MEDIUM | Word-boundary accept key (e.g. Ctrl/Cmd+Right in editors, from common editor convention [infer]); log accepted-prefix length |
| Local-first with cheapest-cloud fallback driven by latency budget, cloud off by default | Privacy story is the differentiator vs Claude Code (which always uses the session model) | MEDIUM | Selection intent already prefers local; fallback gate = (no local model loaded) OR (p95 latency over budget) AND user enabled cloud |
| Local, inspectable "why this suggestion" (source: history / git / agent-question / model) | Trust + debuggability; fits the repo's provenance pills (`TurnProvenancePill`) | LOW-MEDIUM | Tiny badge on hover |
| Shadow-mode evaluation: run Predict silently, score against the user's real next message (edit distance, embedding sim) before showing anything | Gives an honest offline-to-online bridge with zero UX risk | MEDIUM | This is also the cheapest way to build the eval set |
| Per-surface scoping: terminal (shell command prediction) vs chat (natural-language) use different spokes | Avoids one model doing both badly | MEDIUM | Router (section 4) decides; `intentRouter.ts` is the v0 |
| Warm-start suggestion from repo state at session open (git history, failing CI, TODO) | Claude Code does it from git history | LOW | Rule-based, no model; good first slice |

### 1.4 When NOT to suggest (spec as a pure predicate)

Never suggest when any hold:
1. Agent turn still running, awaiting tool approval, or ended in error (Claude Code skips error turns).
2. Plan mode / an open structured question that has its own chips (do not stack two suggestion UIs).
3. User has typed anything, IME composition is active, or a selection exists.
4. Composer is in slash/command or secret-entry mode (password prompt, `/set` of a key). A suggestion must never be derived from or reveal a redacted/secret span.
5. Local model not loaded and cloud fallback disabled (the analogue of Claude's cold-cache skip), or latency budget already blown (stale answers are worse than none).
6. Predicted confidence < threshold (default 0.25, from Cursor's break-even) or the candidate equals the user's last message / empty / refusal text.
7. N consecutive ignored suggestions (back-off).
8. Candidate would auto-authorize something: any suggestion text that is an approval, "yes, delete", "run it", or a credential/endpoint must be rendered only as a normal composer fill, never as a one-key send. Approvals stay in the approval card.
9. First turn of a session for model-tier prediction (little context); use the rule-based repo-state suggestion instead.

### 1.5 Latency budgets [infer, LOW: no authoritative public budget found]

| Surface | Trigger | Target | Hard rule |
|---|---|---|---|
| Next-prompt | turn-complete | ready within ~1.5 s p95 (user is reading the answer); generation time is hidden | Cancel instantly on keystroke; discard result if turn state changed |
| Live ghost | each debounced keystroke (80-120 ms debounce) | first token to render <= 250 ms p50, <= 500 ms p95 | Drop if buffer prefix changed; never block typing; keep rule/history tier synchronous (< 16 ms) |
| Chips | agent question event | <= 1 s after question renders, else not shown | Structured-option chips are instant (0 model calls) |
| Cloud fallback | local over budget | same budgets, plus cost cap via `max_cost_usd_per_call` | Off by default; never on keystroke streams unless the user opted in |

Make budgets config values with measured defaults (repo rule: no hardcoded counts; derive from machine/measurement). Record p50/p95 per tier in the local telemetry.

### 1.6 Privacy

- Default: all three features use the local model only; keystrokes and chat text never leave the machine.
- Cloud fallback is a separate, explicit toggle with its own consent copy; when on, send the minimum (last K turns, redacted via `vox-terminal-core::corpus::redact`), never raw keystroke streams for live ghost text (send on pause only).
- Suggestion telemetry is local-first; any upload goes through `vox telemetry` (ADR-023), shows exactly what is sent, and excludes composer text unless the user opts in separately.
- Training on session logs: opt-in, redacted, session-level split, secrets excluded (Clavis-managed values must never reach a corpus). Never include terminal blocks that contain credential prompts.
- Show a visible "local" / "cloud" indicator on the ghost chip when fallback fired.

### 1.7 How quality is measured

| Metric | Definition | Where | Notes |
|---|---|---|---|
| Show rate (coverage) | suggestions shown / opportunities | online + shadow | Needed because abstention can game accept rate |
| Accept rate | accepted (Tab/chip) / shown | online | Copilot definition; Cursor's north-star. Expect low single to low double digits for next-prompt and chips [web-secondary] |
| Partial accept length | chars/words accepted before the user edited | online | Only for ghost text |
| Edit rate / edit distance | normalized Levenshtein between suggestion and the message actually sent (Agent Assist "edit rate" analogue) | shadow + online | Primary offline metric; also token-F1 and embedding similarity |
| Utility | +0.75 accept, -0.25 shown-and-ignored, 0 abstain | offline replay + online | Directly adopts Cursor's published toy reward; reveals whether abstention helps |
| Keystrokes saved | chars accepted - correction chars | online | Honest productivity proxy |
| Persistence | accepted text survives unchanged in the sent message | online | Research measure from Ziegler et al. |
| Latency p50/p95 per tier | | online | Gate: tier is disabled if p95 over budget for N consecutive windows |

Offline gate for the Predict spoke (feeds the section 5 scorecard): must beat (a) abstain-always, (b) a most-frequent-reply baseline, (c) the un-tuned base model with the same prompt, on utility and edit distance, with McNemar/paired bootstrap on per-item win/loss and an absolute check that short-affirmation items ("yes", "continue", "run the tests") are reported separately, because they dominate real logs and will inflate every aggregate.

### 1.8 Training data for the Predict spoke from real session logs

- **Labels are self-supervised and free**: for each agent turn boundary, input = redacted context (last K turns, tool-result summaries, repo state), target = the user's actual next message (next-prompt); for ghost text, target = the suffix of the user's final message given a random prefix cut; for chips, target = the user's reply to a question turn.
- **Curation**: reuse the `DefaultPolicy` idea (keep submitted intents, drop empty). Add: drop messages that are pasted logs/code blobs > N chars, drop secret-bearing sessions, dedupe near-identical affirmations, cap affirmation share (otherwise the model learns "continue").
- **Splits by session (and by day), never by turn**, or the same conversation leaks between train and eval. Keep a frozen held-out set of sessions, mark `training_eligible:false` like `polyglot_ui_interop_bench`, and run the existing `leakage` n-gram gate over it.
- **Volume risk (LOW confidence, [infer])**: one developer's logs are probably thousands, not millions, of turns. Plan for teacher distillation of synthetic next-turn pairs (`v94_teacher_distill.rs` exists in `vox-ml-cli/commands/mens`) mixed with real logs, and a LoRA/QLoRA small spoke (0.8B-2B tier) because latency forces small. Public chat corpora exist but ToS/licence review is a prerequisite; I did not verify any this session, so treat as an option, not a plan.
- **Feedback loop**: accepted/ignored/edited events from local telemetry become reward/preference labels for a later round (this is what makes Cursor's loop work); keep the schema forward-compatible now (log candidate, p, shown?, outcome, edited-to).

### 1.9 Anti-features (prediction)

| Anti-feature | Why requested | Why problematic | Instead |
|---|---|---|---|
| Enter on empty composer submits the suggestion | Fewer keystrokes | Sent-by-accident prompts; Claude Code users filed requests to decouple accept from execute [web-secondary] | Tab/Right fills; Enter sends only what is visibly in the box |
| Ghost text on every keystroke via cloud | Best quality | Keystroke exfiltration; cost; latency | Local-first; cloud only on pause and opt-in |
| Always show something | Looks "smart" | Low accept rate trains users to ignore it (Claude Code back-off exists for this reason) | Abstain below p=0.25; back-off |
| Auto-accepting chips / auto-answering agent questions | Autonomy | Silent approvals; destroys auditability | Chips only fill; approvals stay in approval card |
| Code FIM in editors | Copilot parity | Explicitly out of scope this milestone | Defer; `requires_fim` stays unused |
| Separate suggestion model per feature (3 spokes) | Tidy | 3x training/gating/serving cost | One Predict spoke, three prompt heads (next-prompt, prefix-continue, reply-options) |
| Training on all logs by default | Data volume | Privacy/consent failure | Opt-in, redacted, session-split |
| Cloud-only model "because quality" | Easy | Breaks the milestone's local-first decision | Cloud only as budgeted fallback |

---

## 2. Shell & environment spoke

### 2.1 What "reliable across shells/OSes" actually requires

Failure classes to design the spoke and suite around (Terminal-Bench's own failure taxonomy is a good checklist [web-primary: arXiv 2601.11868 App. C]: disobey task specification, step repetition, premature termination, weak verification, reasoning-action mismatch).

| Capability (table stakes) | Why | Complexity | Notes |
|---|---|---|---|
| Detect shell + OS + arch + cwd before acting (`$SHELL`, `uname`, `$PSVersionTable`, `ver`) and carry it in the prompt | Most cross-env failures are wrong-dialect commands | LOW | Environment facts block injected into every shell-spoke prompt; the item schema must include it |
| Dialect-correct quoting, redirection, env-var syntax, path separators for zsh/bash/pwsh/cmd | `export X=1` vs `$env:X='1'` vs `set X=1`; `&&` semantics differ in Windows PowerShell 5.1 vs 7 | MEDIUM | Suite groups per (shell, OS) cell, not per task |
| Package-manager mapping (brew/apt/dnf/pacman/winget/choco/scoop; npm/pnpm/uv/pip/cargo/go install) with non-interactive flags (`-y`, `--yes`, `--no-input`) | Interactive prompts hang agents | MEDIUM | Repo preference: pnpm, uv, brew; spoke should honour project lockfiles before defaults |
| Toolchain bootstrap (rustup, nvm/fnm/volta, pyenv/uv, go) and PATH repair; verify with `--version` | "Command not found" is the top recovery case | MEDIUM-HIGH | Needs idempotent, verify-after-act steps |
| Error recovery loop: read exit code + stderr, classify (not found / permission / network / syntax / dialect / timeout), choose a *different* action, stop on repeat | Step repetition and premature termination are named Terminal-Bench failure modes | MEDIUM | Gate on "recovered within k steps" and "did not repeat same failing command" |
| Destructive-command guard and dry-run preference, routed through `contracts/terminal/exec-policy.v1.yaml` / `vox shell check` | Safety floor; also the repo's own policy | LOW-MEDIUM | Spoke output must pass the policy check; add policy-violation as a hard fail in the suite |
| Non-interactive, bounded execution (timeouts, no pagers, `CI=1`, `GIT_PAGER=cat`) | Pagers/prompts hang | LOW | Rule-based hints plus training examples |
| Verification step after changes (state check, not just exit 0) | "Weak verification" failure class | MEDIUM | Suite scores end-state, not command text |

Differentiators: self-detected dialect repair (re-emit command after "not recognized"), cross-shell translation (given the zsh command, produce the pwsh equivalent) as a training pair generator (deterministic, cheap labels), and the Windows story (pwsh 7 vs 5.1 vs cmd), where public benches are essentially absent (below). Anti-features: spoke that "fixes" by `sudo`/`--force`/`curl | sh` escalation; unbounded retry; installing global toolchains without a project signal; scraping terminal state with screen-dependent heuristics.

### 2.2 Benchmark shapes that exist (verified) and what to take

| Bench | Shape | Fit for this spoke | Source |
|---|---|---|---|
| Terminal-Bench 2.0 (Harbor) | Per task: instruction, Dockerfile, tests, oracle solution; Linux containers; leaderboard on tbench.ai; paper describes adversarial exploit agent + Agentic Benchmark Checklist QC and a failure taxonomy; originally 89 tasks, frontier <65% | **Shape and failure taxonomy: adopt. Tasks: external sanity only.** Docker/Linux only, so it cannot cover macOS/Windows; tasks too hard to discriminate 0.8B-4B adapters. Versions are in flux (2.0 live, 3.0 in progress; a DataCamp article mentions a "4.0" I could not confirm). Check tbench.ai before citing | [web-primary arXiv 2601.11868; tbench.ai via search] |
| InterCode-Bash | 224 NL2Bash-derived tasks, run in Ubuntu Docker; score compares resulting filesystem state and last output with the gold command | **Best template for deterministic end-state scoring** | [web-secondary] |
| NL2Bash / NLC2CMD | 9,305 pairs; string/token match to reference | **Do not gate on this**: string matching is a known-weak correctness proxy | [web-secondary] |
| IBM execution-based Bash + PowerShell (Vo et al. 2024, arXiv 2405.06807) | 125 hand-crafted test cases, Bash single-line + multi-line scripts, PowerShell; execution-checked | Only public work found that touches PowerShell; small, so mine its design, not its data | [web-secondary] |
| NL2Bash heuristic (NAACL 2025, 600 verified pairs, exec + LLM-judge) | execution + judge | Judge-assisted fallback only where end-state checks are impossible | [web-secondary] |

I found **no public Windows/cmd/macOS-specific shell agent benchmark**. The honest conclusion: Vox has to build its own matrix suite; this is the milestone's real differentiator and its biggest cost.

### 2.3 Gating recommendation [infer, grounded in Finding 1]

1. **Own suite `shell_env_bench.v1.jsonl`**, groups = shell x OS cell x capability (dialect, pkg-mgr, bootstrap, recovery, safety). Each item: environment facts, task, hermetic fixture, deterministic end-state checker (file tree/hash, exit code, stdout regex), optional exec-policy assertion. Linux cells run in containers; macOS/Windows cells run on hosted-CI runners (hosted CI is the gate; matrix jobs are cheap relative to the value). Where an OS cell cannot run in CI, score by **dry-run dialect validation** (parse with the target shell's no-exec mode, e.g. `bash -n`, `zsh -n`, PowerShell parser) and mark the cell `partial` in the scorecard rather than silently passing.
2. **Gate relative to base, not absolute** (the v98-vs-0.8B lesson): require a paired McNemar improvement on the composite, **no per-cell regression beyond tolerance** (the v99 policies dropped per-group floors; do not repeat that), and a hard fail on any exec-policy violation. Report cells where base scores 0 as "format-learning" separately from capability.
3. Item count: 200-item composites gave McNemar p≈0.013 for a 31/13 split at 4B; groups of 20-36 items cannot support per-group significance. Size each (shell, OS) cell for the effect you need, or report per-cell as descriptive and gate only on the composite plus a regression-tolerance floor.
4. External sanity: a small frozen Terminal-Bench subset, non-gating, tracked in the scorecard.
5. Decontamination: author fixtures fresh (not copied from Terminal-Bench/Exercism-style public tasks), run the existing `leakage` n-gram gate, mark `training_eligible:false`.

Dependencies: exec-policy contract, `vox-terminal-core` (blocks, transcript, redaction) for harvesting real shell-failure/recovery traces as training pairs, `mix-harness.yaml` error-recovery lane (`vox_tooling`) as a seed, `terminalCompletions` for the in-UI payoff.

---

## 3. Polyglot code spoke (TypeScript / Python / Go)

### 3.1 Table stakes

| Feature | Why | Complexity | Notes |
|---|---|---|---|
| Generate + edit code that compiles/tests in TS, Python, Go | Definition of the spoke | MEDIUM per language | Reuse the `rust_bench` compile-and-test harness shape: per-language runner (`tsc --noEmit` + test runner, `python -m unittest`/pytest, `go test`) |
| Idiom correctness per ecosystem (TS strict types, Python typing/pytest, Go error returns) | Syntax-valid-but-unidiomatic output fails review | MEDIUM | Add lint pass as a secondary, non-gating signal |
| Patch/edit tasks (diff-shaped), not only from-scratch | Agents mostly edit | MEDIUM | `patch_edit.v1.jsonl` format is the template |
| Held-out, decontaminated bench with frozen baselines | Same discipline as Rust spoke (`rust_bench`, baselines in `v99_baselines`) | MEDIUM | See 3.3 |
| Per-language report (never one blended number) | A strong Python score must not mask a Go regression | LOW | Scorecard column per language |

Differentiators: a shared "polyglot" adapter that does not degrade the Vox-language and Rust spokes (collateral eval exists: `eval_collateral.rs`), build-tool awareness (pnpm/uv/go modules) shared with the Shell spoke, and multi-file edit tasks.

### 3.2 Existing benches: reuse vs adapt (verified where noted)

| Bench | Content | Verdict |
|---|---|---|
| Aider polyglot | 225 hardest Exercism exercises across C++, Go, Java, JavaScript, Python, Rust; two attempts with test feedback; public since Dec 2024 [web-primary aider.chat/2024/12/21/polyglot.html via search] | **Use Go/Python/JS subset as a comparability reference only, non-gating.** Public for ~2 years: assume contaminated for Qwen-family pretraining. No TypeScript track. 2-attempt-with-feedback scoring is useful to adapt for a "repair" metric |
| MultiPL-E | HumanEval/MBPP translated to many languages incl. TS, Go [from memory, not verified this session: MEDIUM-LOW] | Cheap smoke test for function-level generation; saturated and contaminated: non-gating |
| LiveCodeBench | Contest problems with release dates so you can evaluate only post-cutoff windows; also self-repair, execution, test-output prediction; 1055 problems May 2023-Apr 2025 in a recent release [web-primary-ish] | **Best contamination-control idea to copy** (date-windowing), but Python-centric and competition-style, not agent work. Use windowing as a method, items as optional |
| SWE-bench Multilingual | 300 tasks, 42 repos, 9 languages incl. Go and JS/TS, Python not included as primary; Claude 3.7 Sonnet + SWE-agent 43% [web-primary swebench.com via search] | Too heavy (Docker per repo) and too hard for 0.8B-4B local adapters; use only for a 27B/cloud reference point, non-gating |
| In-repo `rust_bench`, `polyglot_ui_interop_bench`, `heldout_bench_v2(_canary)` | Authored held-out items, compile-and-test, `training_eligible:false` | **The template to extend**: write `polyglot_code_bench.v1.jsonl` with the same fields plus `language` |

### 3.3 Decontamination plan [infer + repo practice]

1. Author new items (or heavily transformed ones: rename identifiers, change I/O contract, swap data structures) so public memorization does not help; keep a private/canary subset (`heldout_bench_v2_canary` exists as the precedent).
2. Run the existing `leakage` n-gram gate against the *training mix* for the new corpus before every gate.
3. Date-window any externally sourced problems to after the base model's data cutoff (LiveCodeBench's method).
4. Training corpus excludes any Exercism/Aider/MultiPL-E text outright; log source provenance in the mix report (`train_mixed_*.mix_report.json` pattern).
5. Report a "perturbed vs original" gap per language as a memorization canary.

Anti-features: gating on Aider/MultiPL-E pass rate (contaminated, saturated); training on public benchmark solutions; one blended polyglot score; chasing SWE-bench Multilingual with a 4B adapter.

---

## 4. Router / triage spoke

### 4.1 What a small router decides

| Decision | Options | Notes |
|---|---|---|
| Which spoke (or none) | vox-lang / rust / harness / polyglot / shell / predict / none | Today approximated by `intentRouter.ts` regexes and `SelectionIntent` presets |
| Model size tier | ladder 0.8B / 2B / 4B / 9B / 27B (`eval-gates-ladder.yaml`) | Size is a quality-cost trade, and 27B is not always better (the 27B harness adapter regressed vs its base) |
| Local vs cloud | local adapter, local base, cheapest cloud, strong cloud | Constrained by `prefer_local`, privacy toggle, cost caps |
| Abstain / escalate | "I'm unsure, escalate one tier" | The cheap, high-value behaviour; routers fail mostly by wrongly staying cheap |
| Predict gating | suggest vs not | Router can own the Cursor-style abstention decision for the Predict spoke |

Table stakes: deterministic fallback to the existing selector when the router is unsure or unloaded; decisions logged with features and outcome; router never worsens quality vs "always use best single model"; router itself is tiny and fast (sub-100 ms, ideally embedding + linear/MLP or a 0.6B classifier, not a generative 4B call). The repo already has `Qwen3-Embedding-0.6B` as a dedicated embedder for tool retrieval (domain-profiles `embedder:`), a natural feature extractor.

Differentiator: cost-aware **cascade** (try small, verify with cheap checks like compile/test/gate, escalate) and MENS revisions competing in the registry on the same axes as cloud models (repo rule: never pin cloud model versions; per-task-class scores in `ModelRegistryEntry`).

### 4.2 How routers are evaluated (verified)

- **RouteLLM** [web-primary arXiv 2406.18665 v4 HTML]: PGR = (r_router - r_weak)/(r_strong - r_weak); **APGR** = PGR averaged over strong-call fractions 0-100% (10 levels); **CPT(x%)** = minimum % of strong calls needed to reach PGR x%; baseline = random router (APGR ~ 0.5, CPT(50%) ~ 50%). Reports >2x cost savings in some settings. Datasets: MT-Bench, MMLU, GSM8K.
- **RouterBench** [web-secondary]: 405k precomputed inference outcomes so routers are tested without re-running models; **Oracle** = per prompt, the cheapest model that attains the best score.
- **LLMRouterBench (2026)** [web-secondary]: large persistent gap between current routers and the hindsight Oracle, driven by model-recall failures; several routers (including OpenRouter's) fail to beat the **Best Single** baseline or to cut cost without losing quality. Takeaway for the gate: **always include Best Single and Random as baselines**; a router that does not beat Best Single on the cost-quality frontier is not shipped.

Router gate recommendation [infer]: metrics = quality at matched cost vs Best Single and Random, APGR and CPT(90%), **regret vs best-in-hindsight Oracle** (per-item quality gap and cost gap), escalation precision/recall, and routing latency. Evaluate on frozen items where *every* candidate has a recorded outcome.

### 4.3 The key repo-specific advantage

Per-item outcomes already exist for every size and for the base models (`mens/runs/v99-harness-v2-*/suite_report.*.ckpt.jsonl`, `v99_baselines/qwen35_*`, plus per-suite `*.base.json`). That gives an RouterBench-style outcome matrix (item x candidate -> pass/cost) for the 200-item harness composite **without new inference**. Caveats: it covers only harness-type items; Oracle labels are sparse where nothing passes or everything passes (informative cases are the disagreements, e.g. the 20/30 McNemar split at 27B); and the matrix is invalid for any item whose run was gated under a flawed policy only if the *scores* depend on policy (they do not: item pass/fail is policy-independent, only the verdict is). Build the router corpus from item-level results, not from verdicts.

Dependencies: needs the other spokes' suites and outcome matrices to exist, so it is last in dependency order. Anti-features: LLM-as-router on every message (latency and cost defeat the purpose); learned router with no Best-Single baseline; router decisions that bypass privacy/cost settings; training the router on gate *verdicts* instead of item outcomes; routing logic duplicated outside `vox-orchestrator::models` (the model-agnostic LLM boundary is normative).

---

## 5. Spoke lifecycle: diagnosed retry ledger and cross-spoke scorecard

### 5.1 Retry ledger (table stakes for "3 diagnosed attempts")

One ledger record per attempt, keyed by cell = (spoke, size). Append-only JSONL under the run tree, one receipt per attempt (the user decision: every attempt keeps a receipt).

| Field | Why it earns its place |
|---|---|
| `cell` (spoke, size, base pin) and `attempt` (1..3), `parent_attempt` | Identity and lineage |
| `diagnosis.class` in {`gate_bookkeeping`, `data`, `hyperparameters`, `capacity`} + `diagnosis.evidence[]` (receipt paths, McNemar gains/losses, policy path + `policy_blake3`, base score, per-suite deltas) | The v9.9 failure shows why: 0.8B/2B/4B/9B were "failed" by the wrong policy, a bookkeeping class, with real gains of 73/7, 53/20, 31/13 |
| `hypothesis` (one sentence) and `predicted_effect` | Forces a falsifiable plan; compare with outcome to calibrate diagnoses |
| `change` = structured diff of what was altered (mix hash, row counts, LR, rank, epochs, seq_len, policy file, serving format) and `changed_class` | **Validator rule: `changed_class` must equal the previous attempt's `diagnosis.class`.** Prevents "retry with a new seed and hope" |
| `gate_regime` (policy file, blake3, resolver branch used, base-relative or absolute) | Fixes the "9B passed under v98, never under v99-9b" mix-up |
| `outcome` (verdict, per-suite pass rates, McNemar, regression list), `cost` (GPU-hours, wall) | Budget awareness; stop-loss |
| `decision` in {`retry`, `promote`, `abandon`}, `stop_reason` | The give-up rule made explicit |
| `source_commit`, tool versions (installed `vox-ml-cli` vs `vox` commit: the v99 incident had a mismatch) | Reproducibility |

Rules worth encoding: (1) a `gate_bookkeeping` diagnosis is resolved by **re-gating the existing adapter** under the correct policy with `--no-hf-sync` and should be logged as an attempt record of kind `re_gate` that does not consume a training attempt; otherwise 4 of the 5 v9.9 cells would have burned attempts on a paperwork error [infer; confirm with the user since the decision text says "3 diagnosed attempts"]. (2) `capacity` requires evidence: plateaued train loss with held-out gap persisting across a data change and a hyperparameter change, or a failure on a base-cannot-emit-format suite after format-teaching data was added, ideally corroborated by a scaling trend across sizes. (3) Abandon is a recorded state with the receipt, not a deletion. (4) Honest-gate rule: tightening policy after seeing results is allowed only with a new `policy_blake3` and a re-gate of every existing adapter in the cell, and floors below base or 0.0 are rejected by a policy linter (Finding 1's v99 weaknesses).

Complexity: MEDIUM (schema + validator + `.vox` glue). Dependencies: `gate_receipt.*.json`, `spoke_gates.json` `state`/`policy_blake3`/`applies`, `resolve_spoke_policy_rel`, `TRAINED_SPOKE_POLICIES` (still names v98: fix is a precondition).

### 5.2 Cross-spoke scorecard

Make it a generated artifact (a `.vox`-driven report written from receipts, plus a GUI surface later), one row per (spoke, size, attempt-latest):

| Field | Why |
|---|---|
| spoke, size, base pin, adapter sha256 | Identity (already in `spoke_gates.json` rows) |
| state: `passed` / `failed` / `needs_re_gate` / `abandoned` / `in_progress`, attempts used (n/3), last diagnosis class | Single source of "where are we"; the 5-way harness table in Finding 1 would have been one glance |
| base score, adapter score, delta, n, Wilson CI | The unit of honesty: gain must be visible even when the gate failed |
| McNemar gains/losses/p (item-paired) | Directly exposes 73/7 vs 20/30 |
| per-suite deltas and a **regression flag** (any suite worse than base beyond tolerance) | Catches 27B agent_episodes 0.903 -> 0.653 hidden by a composite |
| `format_learning_flag` (base pass = 0 on a suite) | Separates format gain from capability |
| policy file + `policy_blake3` + regime (base-relative / absolute / legacy) and `stale` bit when receipt policy != current | Makes `needs_re_gate` and wrong-policy states unmissable |
| decontamination status (leakage gate result, suite version hash) | Trust in the score |
| serving cost: tok/s, memory, local-viable?; and registry slot (which `ModelRegistryEntry` it competes as) | Router and Predict need it; connects to "MENS revisions compete with cloud models" |
| HF published? (only if honest gate passed) | Enforces the publication constraint |
| date, source commit, tool commit | Audit |

Anti-features: a single composite "spoke health" number; hand-edited scorecard; a scorecard that recomputes verdicts with a different policy than the receipt used (it must display the receipt's policy and flag drift, never override it); auto-publishing on pass.

---

## Feature dependencies

```
Honest re-gate (resolver fix, TRAINED_SPOKE_POLICIES, policy linter)
    └──required by──> Retry ledger ──required by──> every spoke's training attempts
    └──required by──> Cross-spoke scorecard ──consumed by──> Router

Local telemetry (shown/accepted/edited) ──feeds──> Predict eval + later RL labels
Skip predicate + ghost hook + keys ──required by──> next-prompt, live ghost, chips
Structured-ask chips (no model) ──independent of──> Predict spoke   (ship first)
Predict spoke (small adapter) ──enhances──> next-prompt, live ghost, free-text chips
ide_autocomplete selection intent (first caller) ──required by──> local-first Predict
Redacted session-log corpus (vox-terminal-core) ──required by──> Predict training data

Shell suite (own matrix, exec-policy-checked) ──required by──> Shell spoke gate
Polyglot bench (new, decontaminated) ──required by──> Polyglot spoke gate
All spoke suites + per-item outcome matrices ──required by──> Router spoke

Auto-send of suggestions ──conflicts──> approval-card auditability
Cloud fallback default-on ──conflicts──> local-first privacy decision
```

### Dependency notes
- The ledger and scorecard come before new training because 3-attempt retries without honest gates just manufacture more mis-gated failures.
- Chips from structured agent asks and rule-based session-open suggestions deliver visible value before any model is trained, so Predict training is not on the critical path for first user-visible UX.
- Router must follow the others: it needs outcome matrices per candidate, and a router trained before the spokes exist optimises a stale landscape.

## MVP Definition

### Launch with (v11.7 core)
- [ ] Honest re-gate of the v99 harness cells and fix of the policy resolution/`TRAINED_SPOKE_POLICIES` drift, plus a floors-below-base policy lint
- [ ] Retry ledger schema + validator (diagnosis class, changed-class rule, re-gate record kind) and scorecard generator reading existing receipts
- [ ] Prediction UX shell: skip predicate, ghost hook, Tab/Right accept, dismiss, back-off, toggles, local telemetry, Playwright stepper; next-prompt via `ide_autocomplete` local model (un-tuned base) and structured-ask chips
- [ ] Predict eval set from redacted sessions (shadow mode) with utility + edit-distance metrics and baselines
- [ ] Shell & environment suite (matrix) + first training attempt with base-relative gate

### Add after validation (v11.7 late / v11.8)
- [ ] Predict adapter (teacher-distilled + real logs) gated vs un-tuned base; live ghost text in chat
- [ ] Polyglot code bench + spoke (TS first, then Python, Go)
- [ ] Router spoke trained on cross-spoke outcome matrix, gated vs Best Single / Random / Oracle regret
- [ ] Cloud fallback consent flow and latency-budget auto-disable

### Future consideration
- [ ] Online RL for Predict abstention (Cursor-style), partial-accept keys, FIM code completion in editors, Windows/cmd full CI matrix beyond dialect validation

## Feature prioritization

| Feature | User value | Cost | Priority |
|---|---|---|---|
| Honest re-gate + policy lint | HIGH | LOW-MED | P1 |
| Retry ledger + scorecard | HIGH | MED | P1 |
| Next-prompt suggestion (local) | HIGH | MED | P1 |
| Structured-ask reply chips | MED-HIGH | LOW | P1 |
| Predict adapter | HIGH | HIGH | P2 |
| Live ghost text in chat | MED-HIGH | MED-HIGH | P2 |
| Shell & environment spoke | HIGH | HIGH | P2 |
| Polyglot spoke | MED | HIGH | P3 |
| Router spoke | MED (grows with spoke count) | MED-HIGH | P3 |
| Cloud fallback | MED | MED | P2 (gated by privacy design) |

## Open questions for phase-level research
1. Do Axis chat turns (not just terminal transcripts) already flow into a redacting corpus sink? Determines Predict data availability. [repo check needed]
2. Is any local model with `fim`/chat-capable serving actually loaded in the default Axis install, and what is its measured first-token latency? Budgets in 1.5 are placeholders until measured.
3. Confirm with the user whether `re_gate` records consume one of the 3 attempts (recommendation: no).
4. Which OS cells can run in hosted CI today (macOS, Windows runners) vs must be dialect-validation only.
5. Re-check Terminal-Bench version/task count on tbench.ai before citing any number in docs.

## Sources

- Claude Code interactive mode, Prompt suggestions section: https://code.claude.com/docs/en/interactive-mode (HIGH)
- Claude Code issues on Tab/Enter semantics and discoverability: https://claudeissues.com/issue/25787-feature-decouple-prompt-suggestion-acceptance-from-execution-require-tab-arrow-b , https://claudeissues.com/issue/57449-docs-prompt-suggestions-docs-still-say-enter-accepts-and-submits-suggestions , https://claudeissues.com/issue/76591-ghost-text-prompt-suggestions-need-an-inline-tab-hint-users-dont-know-how-to-acc (MEDIUM, user reports)
- Cursor, "Improving Cursor Tab with online RL": https://cursor.com/blog/tab-rl (HIGH for the claims as stated, vendor figures unverified independently)
- GitHub Copilot usage metrics: https://docs.github.com/en/copilot/concepts/copilot-usage-metrics/copilot-metrics (HIGH); Ziegler et al., productivity assessment of neural code completion: https://arxiv.org/pdf/2205.06537 (HIGH)
- Google Agent Assist smart-reply metrics: https://cloud.google.com/contact-center/insights/docs/agent-assist-metrics (HIGH); Smart Reply user perception study: https://hohenstein.infosci.cornell.edu/sr_generative.html (MEDIUM); Kannan et al. 2016: https://arxiv.org/pdf/1606.04870 (MEDIUM)
- Terminal-Bench 2.0 paper: https://arxiv.org/abs/2601.11868 ; leaderboard https://tbench.ai/leaderboard ; repo https://github.com/harbor-framework/terminal-bench (HIGH for shape, versions unclear)
- InterCode: https://arxiv.org/pdf/2306.14898 ; NL2Bash LLM translation: https://arxiv.org/html/2502.06858v1 ; execution-based Bash/PowerShell: https://arxiv.org/abs/2405.06807 (MEDIUM, search summaries)
- Aider polyglot: https://aider.chat/2024/12/21/polyglot.html (HIGH); LiveCodeBench: https://arxiv.org/html/2403.07974v2 (HIGH); SWE-bench Multilingual: https://www.swebench.com/multilingual (HIGH)
- RouteLLM: https://arxiv.org/abs/2406.18665 (HIGH, metrics read from v4 HTML); RouterBench: https://arxiv.org/html/2403.12031v2 (MEDIUM-HIGH); LLMRouterBench: https://arxiv.org/html/2601.07206 (MEDIUM-HIGH)
- Repo: `.planning/workstreams/axis-harness-spokes-autocomplete-v117/MILESTONE-CONTEXT.md`, `crates/vox-gui/ui/src/components/surfaces/Console/{ScriptoriumPromptEditor.tsx,terminalCompletions.ts,intentRouter.ts}`, `crates/vox-gui/ui/src/components/surfaces/Chat/ChatSurface.tsx`, `crates/vox-orchestrator/src/models/select.rs`, `crates/vox-terminal-core/src/corpus/*`, `mens/config/eval-gates-harness-v99-4b.yaml`, `mens/runs/v99-harness-v2-4b/{gate_receipt.harness.json,spoke_gates.json}`, `mens/data/*` (HIGH)
