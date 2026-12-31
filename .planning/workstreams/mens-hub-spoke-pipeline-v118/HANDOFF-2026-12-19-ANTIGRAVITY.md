# Handoff for Antigravity: get PR #826 merged and close v11.8 (2026-12-19)

Repo `~/dev/vox`, branch `wip/v104-aurora-and-mens-v103`, PR https://github.com/vox-foundation/vox/pull/826 (base `main`).
Supersedes `HANDOFF-2026-12-18.md` (its pitfalls list is still valid; read it too).
Written by a Claude Code session; its folder (`~/dev/vox.education`) is unrelated, all work was here.

## How to work (read first: the owner is tired of being stopped)

The owner wants this finished without being asked to approve or do things. Rules that make that possible:

1. **Do not stop to ask.** Everything below is already authorized by the owner (quotes at the end). Make the call, record it in one line in `.planning/workstreams/mens-hub-spoke-pipeline-v118/DECISIONS.md`, keep going.
2. **One owner list, at the very end.** A few things really are the owner's and no handoff can change that (list below). Do not wait on them and do not ask about them mid-work: finish everything else, then send ONE message with what/why/what-happens-next for each.
3. **Never** use `gh pr merge --admin`, edit branch protection, skip or bypass required checks, force-push, rebase, `git reset`, `git stash`, or `--no-verify`. Auto-merge (squash) is already on; the merge happens by itself when checks are green.
4. **No polling.** Auto-fix events wake you on CI failure, conflict, or review comment. Waiting on CI: `~/dev/bin/ci-wait`. Long local commands: `~/dev/bin/run-watched [--stall SEC] -- <cmd>` (progress-based; exit 4 = real hang, read `~/.cache/run-watched/notices.log`). Both are allowed in lean-ctx already.
5. **Another agent also pushes to this branch** (it moved the head 4+ times on 2026-12-18, and duplicated clippy fixes). Always `git fetch origin wip/v104-aurora-and-mens-v103` immediately before pushing and push only if you are on top of it. Work in a worktree detached at the PR head (`~/dev/_scratch/`), not in `~/dev/vox` (it holds the other agent's uncommitted edits; do not touch them).
6. Commit trailer for Claude-written commits: `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`; use your own for yours.

## State at handoff

- PR head at last look: `24f447dfc` (moved after my push `c34987128`). GitHub: OPEN, auto-merge on, `BLOCKED` = required checks still running or red. **Step 1 is to read the real state**: `gh pr view 826 --json mergeStateStatus,statusCheckRollup` and `gh run list --branch wip/v104-aurora-and-mens-v103 -L 5`.
- My round-1 fixes are pushed (clippy over ~20 crates, generated-data test fixes, longer `rust_bench` timeouts, merge of main). **Fix-round budget the owner set: 2 rounds total after the start of that accounting; round 1 is spent, 1 left.** Fixes the other agent made do not count.
- Not verified anywhere yet: Playwright (GitHub-only; specs `e2e/settings.spec.ts:102`, `e2e/settings-spend-remote.spec.ts:22` use `getByTestId('settings-nav-runtime')`).

## Work list, in order

1. Read PR/CI state (above). If all green, auto-merge finishes; go to step 7.
2. For each red required check: read the failing log (`gh run view <id> --log-failed`), fix the root cause in a worktree, run only the diff-scoped tests, push once. That is round 2. Never rerun CI (`ci-wait rerun` only, per `~/dev/AGENTS.md`).
3. If a check is red after round 2: stop fixing, write the owner list (check name, cause, evidence). Leave auto-merge on.
4. **Possible hang in CI:** `vox-cli` lib test `telemetry_spool::prune_tests::batch_400_isolates_poison_pill_and_acks_valid_siblings` deadlocked locally for 90 min at 0% CPU (skipped locally). Find the deadlock (likely a lock held across an await or a blocked channel) and fix it; add a timeout in the test.
5. **Local-only test failure:** `vox-cli` `v79_polyglot_flywheel_proof` fails with NotFound reading `docs/openwiki/interfaces-and-apis.md` (line ~196) on a clean worktree of the unmodified head too. Find out whether the file is gitignored/generated like the v11.8 data was, and make the test self-sufficient or fix the path.
6. **Clean-up debt in my own work:**
   - `handle_repair_escalation_or_harvest_dpo` (`vox-orchestrator-mcp/.../agent_loop/batch_and_eval_gate.rs`) takes 18 args and carries `#[allow(clippy::too_many_arguments)]`; refactor into a context struct.
   - `vox-corpus` rust_bench tests compile in a cold temp dir; consider a shared target dir to cut the 48 s.
   - Two relative-gate implementations coexist: `relative_gate.rs` (v11.8, tri-state) and main's `relative_gate_v2.rs`. Decide which survives, delete the other, update callers and tests. Check `mens/config/eval-gates-harness-v98.yaml` for orphaning and delete if unreferenced.
   - Inline timeout literals at `vox-orchestrator/src/models/credit_health.rs:151-153` (drift warnings): move to the timeouts SSOT.
   - Empty folded-crate dirs keep reappearing under `crates/` (each holds only `.vox/cache/drift`). Root cause is `vox ci` drift-check writing its cache into the crate dir (a fix `74ed0ab84` "keep the cache at the workspace root" landed on the branch on 2026-12-18; verify it holds and the dirs stay gone).
7. After merge: tick the final boxes in `REQUIREMENTS.md` of this workstream, archive the milestone per GSD (`/gsd-complete-milestone`), and write the result to the owner.

## Owner-only items (put these in the single end-of-work message; do not block on them)

| Item | Why it is theirs | If they do nothing |
|---|---|---|
| `gh pr merge 826 --squash --admin` (only if a required check stays red after round 2) | bypasses branch protection | PR waits; nothing else is blocked |
| Ratchet / baseline files for the docs drift gate (`vox audit docs`) | owner-governed by repo rule | do not edit them; fix the docs instead |
| GPU canary runs CANARY-03..05, live vLLM and oMLX checks, a real DoRA merge, Tier-2 edge server GGUF | need their hardware | v11.8 stays "built, hardware-unverified" |
| `cargo hakari verify` fails by design | known, not a regression | ignore |
| The other agent's uncommitted edits in `~/dev/vox` (`vox-publisher` `worthiness.rs`, `scientia_prior_art.rs` security-review findings, `gui_ops/research.rs`, `llm_bridge/providers/{gemini,types}.rs`, docs-astro, `.claude/launch.json`) | not this task's work | left untouched |

## Pitfalls (details in the 2026-12-18 handoff)

- Use a freshly built `target/debug/vox` first on `PATH` with `VOX_SKIP_FRESHNESS_CHECK=1`; rebuild it from the tree you are pushing (an old binary reported a good tour manifest as broken on 2026-12-19). Build with the shared `CARGO_TARGET_DIR=~/dev/vox/target` (a fresh target dir is a 7+ min cold build).
- `FETCH_HEAD` is per worktree. Generated-file conflicts (`contracts/reports/test-inventory.v1.json`, `docs-astro/src/data/tour-manifest.v1.json`, `.github/workflows/docs-drift-refresh.yml` when you did not touch it): take main's/theirs, regenerate (`vox ci test-inventory --output ...`, `vox ci gui-tour-parity --write-fingerprint`).
- Tests that read `mens/data/v118_powered/*.v1.jsonl` now call `crate::commands::mens::ensure_v118_suites()` (generates them once; `*.jsonl` is gitignored). The 4 `mens/data/mix_sources/*.jsonl` (~119 MB) are fetched by `nightly.yml`; their test skips when absent.
- Clippy 1.98 stops dependents at the first failing crate: use `--keep-going`. Exclude `vox-gui` (its `build.rs` needs sidecar binaries). Derive `-p` names from `cargo metadata`.
- Docs drift gate counts mentions of crates that no longer exist: name the crate that holds the code now.
- Shell hook quirks: no `node -e`, `python3 -c`, base64, `PATH=` prefix, `git checkout -- .`; write scripts to a scratch dir. BSD `sed -i ''`. Foreground commands die at 120 s: background them.

## Owner approvals already given (verbatim)

"approved all and address all, no deferences"; "Add both exceptions" (`vox-populi -> vox-constrained-gen`, `vox-ml-cli -> vox-plugin-mens-candle-core`); "skip and diagnose why slow, improve without gutting its utility"; "a" (back up and reset the other session's docs-astro edits, merge main, take main's `docs/src/index.mdx`); "enable auto merge, and watch it merge when rdy"; "if any issues are encountered, fix them then squash merge and skip further cicd get it done after at most 2 rounds of fixes" (read as: no more CI reruns/waiting beyond that; it does not authorize bypassing required checks); "address the missing data issue and fix pipeline"; "add graceful slow test hangouts detection ... timeouts are different with a long queue" (done: `~/dev/bin/run-watched`).
