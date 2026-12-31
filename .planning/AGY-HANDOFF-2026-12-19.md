# Handoff to Antigravity: finish the open PRs and cleanup (2026-12-19)

You are taking over from a Claude Code session. Everything below is work that is NOT done yet.
Read all of this first, then work top to bottom. Do not ask the owner anything. Section 1 says how.

## 1. Operating rules (read twice)

**Do not stop for approval.** The owner has delegated every decision in this file. When you hit a
choice, pick the option that loses no work and is reversible, do it, and write one line to
`.planning/AGY-DECISIONS-2026-12-19.md` (what, why, how to undo). Never end a turn on "waiting for
you". If something truly cannot be done by you, append it to `.planning/AGY-BLOCKED-2026-12-19.md`
(what, exact command, why only the owner can) and CONTINUE with the next item. The owner reads that
file at the end; nothing blocks on it.

**What you may do without asking:** edit, commit, push to PR branches you own here, merge main into a
PR branch (script below), enable auto-merge (`gh pr merge N --auto`), mark a clean draft PR ready after
reading its body, close a PR that is provably superseded (comment saying which PR replaced it), delete
a local or remote branch ONLY IF its PR is merged or `git merge-base --is-ancestor <branch> origin/main`
is true, remove a worktree ONLY IF `git status --porcelain` is empty and its branch is pushed or merged.

**Hard limits (these never move):**
- Never touch `/Users/brbrainerd/dev/vox` (the main checkout). It holds the owner's uncommitted work.
- Never edit another agent's worktree: `vox-wt-flow`, `vox-wt-hero`, `_scratch/vox-wt-cf`, `vox-wt-frontpage` stay as they are.
- Never force-push, rebase a pushed branch, `--no-verify`, `gh run rerun`, empty commits, or set `VOX_SKIP_FRESHNESS_CHECK`.
- Never pattern-kill (`pkill -f`). Never `cargo fmt --all`. Never symlink `target/`.
- Never weaken the Meta Rule of Two gate, `nextest.toml` quarantine (it is deliberately empty), or any guard/baseline file.
- Never run workspace-wide or `FULL=1` tests locally; CI is the gate. Targeted runs only (recipes in section 5).
- Never run a background job (`&`) inside a headless run.

## 2. Current state

- Repo: `vox-foundation/vox`, main is the default branch.
- **PR 826** (branch `wip/v104-aurora-and-mens-v103`): head `7f7942df0`, auto-merge ON. Last full CI had two red tests, both fixed in `7f7942df0`; its CI was rerunning when this was written.
  Work in worktree `/Users/brbrainerd/dev/_wt/vox-ci-clippy` (local branch `fix/ci-clippy-vox-corpus`, tracks the PR branch, clean except a doc a commit hook regenerates).
- **PR 823** (branch `chore/gui-deps-778-702`): head `0d79916bf`, auto-merge ON, pins `@axe-core/playwright` to `~4.13.0`.
  Work in worktree `/Users/brbrainerd/dev/_wt/vox-pr-823`.
- 835, 824, 748 are merged. Do not redo them.

## 3. Work list, in order

### A. Get PR 826 merged
1. `gh pr checks 826 --repo vox-foundation/vox`. If a check failed on the CURRENT head, read it: `gh run view <run> --repo vox-foundation/vox --log-failed`. A failure on an older head is stale, skip it.
2. Fix forward in the worktree, verify with the section 5 recipes, commit, ONE push per round of fixes (a second push within minutes cancels the first run).
3. A second identical failure is a real bug, not a flake. `e2e/loquela-prediction.spec.ts` once failed in CI and passed locally 3/3, so treat one failure as a flake; if it fails again on a new head, it is a real bug: fix it in its own small PR.
4. If GitHub says `CONFLICTING`, run the merge script (section 5). Otherwise do NOT merge main in just to stay current.
5. Done when 826 is merged. Then `git worktree remove /Users/brbrainerd/dev/_wt/vox-ci-clippy` and delete its local branch.

### B. Get PR 823 merged
1. Same loop as A in `/Users/brbrainerd/dev/_wt/vox-pr-823`. `PR Vouch` and `PR Size` showing `startup_failure` is infrastructure noise, ignore it.
2. After it merges, remove that worktree and branch.
3. Follow-up PR (new branch from main, own worktree): axe 4.14 added a serious rule `label-content-name-mismatch`. Many `<button aria-label=...>` elements (sidebar, status bar, group toggles) have an accessible name that does not contain their visible text. Fix the UI so the visible text is contained in the aria-label (WCAG 2.5.3), then bump `@axe-core/playwright` to `^4.14.1` again. Prove it with `e2e/review/v110-vox-axis-vuv-flywheel.spec.ts` (expects zero serious/critical axe violations). Needs `FULL=1` set directly in the environment for Playwright; run only the spec files you changed plus that one.

### C. The two unreachable tools (proposal only, do not merge)
`vox_skill_remove` and `vox_workspace_mcp_refresh` are each all three Rule-of-Two axes alone and not floored, so `handle_tool_call` always refuses them. 826 now asserts that refusal and tests their handlers below the gate. Open a DRAFT PR that adds both to the human-approval floor (same mechanism as `vox_skill_install`: see `rule_of_two_human_confirmed` in `crates/vox-orchestrator-mcp/src/profiles.rs` and `vox_orchestrator::oversight::floor::name_is_floored`), with tests that prove each parks for approval and that an agent cannot self-approve. Leave it draft. Do not change the classifier.

### D. Other open PRs
- **834** (draft): overlaps 835's screenshot work. Diff it against main. If every change is already on main, close it with a comment naming 835. If something is unique, rebase nothing, merge main in with the script and keep it draft.
- **832, 830** (clean drafts): read each body. If it does not say WIP or blocked, mark ready and `gh pr merge N --auto`. Otherwise leave it and log why.
- **797** (weekly docs-drift bot PR, stale draft, fails in CI setup steps): find out why (`gh run view --log-failed`). If the bot will regenerate it anyway, close it with a comment; if the setup failure is a real repo bug, fix that in its own small PR.
- **695, 694** (dependabot VS Code bumps, conflicting): comment `@dependabot rebase` on each. Do not hand-resolve.

### E. Phase 647 loose end
Mutation proof for the freshness filter was never done: deliberately break `Freshness::Behind` / `binary_inputs` in `crates/vox-cli/src/freshness.rs`, show the test fails, restore it, record the before/after output in the phase folder `.planning/workstreams/voxlang-roman-unification-autotour-v114/phases/647-stale-binary-self-heal-for-vox-and-repo-tools/`. That folder is untracked in the main checkout: do the work in a fresh worktree from main, copy the folder in, commit it there.

### F. Branch and worktree cleanup (no work lost)
- Remove worktrees you finished (A, B). Keep the ones listed as off limits.
- `vox-wt-frontpage` has 1 commit that exists nowhere else (no remote branch). Do NOT touch the worktree; run `git branch --list` to find its branch name and, from a safe place, `git push origin <branch>` so the commit is preserved remotely. Log it.
- Local branch `backup/trial-833` (commit `645ce9218`) holds an unpushed commit. Keep it.
- Remote branches: list with `gh api repos/vox-foundation/vox/branches --paginate -q '.[].name'`. Delete a remote branch only when its PR is merged (`gh pr list --state merged --head <name>`) or it is an ancestor of origin/main. Never delete `main`, `ci-metrics`, or a branch with an open PR. Log each deletion.

### G. Record what was learned
Append a short section to `/Users/brbrainerd/dev/memory/vox-multi-pr-merge-and-push-playbook.md` (shared memory, keep its format; update, do not duplicate) covering the gotchas in section 6.

## 4. Order and parallelism
A and B are independent: poll both, work whichever has a red check. Use waiting time for C, D, E, F. Do not poll CI in a tight loop: use `~/dev/bin/ci-wait <owner/repo> <pr>` (progress-based wait); exit 3 means keep working, 4 means investigate, 5 means cancelled so find the newest run for the head, only 1 is a real failure.

## 5. Recipes

**Merge main into a PR branch (never rebase, never force-push):**
```
cd <worktree>
./target/debug/vox run scripts/ci/merge-main-into-pr.vox          # builds vox, rewrites the tour fingerprint, commits
./target/debug/vox run scripts/ci/merge-main-into-pr.vox --dry-run # preview
```
It resolves generated tour-asset conflicts to main's side and stops with exit 2 on anything else ("NEEDS A HUMAN"): resolve those by hand, keep both sides' intent, commit. The `--no-build` flag skips the rebuild but then fails the freshness check on a stale `vox`: just rerun without it.

**Push (pre-push runs `vox ci gui-tour-parity` with the `vox` found on PATH, which must be fresh):**
```
PATH="$PWD/target/debug:$PATH" git push origin HEAD:<remote-branch>
```
Use the PR's real remote branch name. 826 pushes to `wip/v104-aurora-and-mens-v103`.

**Verify only what you touched (this is the CI-equivalent check; CI clippy is `--all-targets`):**
```
HTTPS_PROXY=http://127.0.0.1:9 HTTP_PROXY=http://127.0.0.1:9 NO_PROXY=127.0.0.1,localhost cargo nextest run -p <crate> -E 'test(<name>)'
cargo clippy <-p list of ALL crates the PR touches> --all-targets -- -D warnings
```
The proxy variables are what CI sets for test steps; leaving them off hides failures. `cargo clippy` with only a subset of crates can flag `mens-hf-hub`-gated helpers as unused (`write_bound_receipt` in `vox-populi`): that is feature unification, not a bug. Use the whole touched set, as CI does.

## 6. Gotchas (all hit in this session)
- `git fetch origin <branch>` overwrites `FETCH_HEAD`. Use `origin/<branch>` refs, not `FETCH_HEAD`, after a second fetch.
- macOS `sed -i` needs `sed -i ''`. zsh does not word-split `$VAR`: use `${=VAR}` when expanding a `-p a -p b` list.
- This machine's global git has `diff.algorithm=histogram`; CI does not. Anything that shells out to `git diff` for committed data must pin `--diff-algorithm`.
- `cargo clippy` cannot select a crate that has a `Cargo.toml` but is not a workspace member (`vox-scientia-jsonschema-codegen`), and some `crates/*` directories are not packages.
- A stray empty `crates/<name>` dir breaks the workspace glob ("failed to load manifest"). The cause was fixed in `vox-drift-check` (`cache.rs`); if one reappears, delete it by literal name.
- The `stdlib-coverage` audit reads `path.<method>` in any `.vox` file as a stdlib call. Name parameters `rel`, not `path`.
- Vox syntax: a line cannot start with `or`; put the whole condition on one line.
- The commit hook regenerates `docs/src/architecture/self-healing-openwiki-and-docs-reality-findings-2026.md`. Commit that diff with your change or it keeps showing as dirty.
- Pre-push can fail on "mirror drift" or a stale `gui_source_blake3`: take main's side for `docs/src/assets/axis/**` and `crates/vox-gui/assets/**`, rebuild `vox`, run `vox ci gui-tour-parity --write-fingerprint`, commit the manifest.
- The merge queue is entered with `gh pr merge N --auto`; read queue state through GraphQL `mergeQueueEntry`, not `gh pr view --json`. "Check, Build, and Test (Rust)" is only a gate over linux/tests/ui: read the failing child job.
- Tests that read `HTTP_PROXY`-style env must clear it themselves (CI sets a dead egress proxy on purpose).

## 7. Shell tool restrictions you may meet
The owner's shell guard blocks: inline interpreters (`python3 -c`, heredoc into `python3`/`ruby`), `git -C <other path>`, `$VAR` as a command word, `awk`/`sed` with output redirection, and `PATH=` overrides in the agent shell. Write scripts to a file with your file tool and run the file, `cd` into the worktree instead of `git -C`, and put a PATH override on a single `git push` line only if the harness allows it. If the harness denies git index commands to you, do everything else, leave a ready-to-run list in `AGY-BLOCKED-2026-12-19.md` (worktree, `git add` paths, commit message) and continue; Claude Code will run the commits. Co-author trailer for commits: `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`.

## 8. Definition of done
826 and 823 merged; C, D, E, F done or logged; follow-up axe PR open; memory updated; every decision in `AGY-DECISIONS-2026-12-19.md`; anything only the owner can do in `AGY-BLOCKED-2026-12-19.md`. Finish with a 10-line summary written to the end of the decisions file.
