# Jujutsu (`jj`) Multi-Agent VCS Patterns & `jj-lib 0.48` Engineering Brief

**Milestone:** `v12.4` (`project-tabs-jj-pity-mesh-v124`)  
**Phase:** `701` (Phase 1 — Live Web Research & Architecture Spec)  
**Date:** `2026-12-24`  
**Status:** Verified Against Installed `jj 0.48.0` CLI & `jj-lib 0.48.0` Crate Source

---

## Executive Summary

Vox already ships an in-process Jujutsu engine crate (`crates/vox-vcs`) guarded by two architectural rules in `docs/src/architecture/layers.toml`:
- **`jj-lib-confined`:** All `jj_lib::` imports are confined to `crates/vox-vcs/src/jj_backend.rs`.
- **`raw-jj-exec`:** No crate may spawn `Command::new("jj")` except the temporary CLI tool `crates/vox-cli/src/commands/vcs.rs` (`annotate`, `rebase`).

However, inspecting `crates/vox-vcs` (`jj-lib 0.42.0`) against `jj-lib 0.48.0` (matching the host's installed `jj 0.48.0`) reveals **five critical gaps** that must be closed in Phase 702 before multi-project, multi-agent contention is safe:

1. **Outdated `jj-lib 0.42` pin & MSRV delta:** `jj-lib 0.48.0` requires `rust-version = "1.97.1"` (our `rust-toolchain.toml` is already `1.98.1`, while `Cargo.toml [workspace.package] rust-version` is `"1.96"`).
2. **`OperationId` conflated with `ChangeId`:** `op_hex_to_change_id()` hashes `OperationId` with `std::collections::hash_map::DefaultHasher` (unstable across Rust releases and breaks Change-ID stability across rebases!).
3. **Single hardcoded `WorkspaceName::DEFAULT`:** `JjBackend` cannot add, address, forget, or recover named agent workspaces (`ws-<project>-<repo>-<slot>`).
4. **Unsafe `SnapshotOptions`:** `base_ignores: GitIgnoreFile::empty()` and `max_new_file_size: u64::MAX` will snapshot multi-GB `target/` and `node_modules/` artifacts on real repos.
5. **Missing read-only (`--ignore-working-copy`), colocated raw-Git drift reconciliation (`import_head`/`import_refs`), algebraic conflict resolution (`resolve`), and non-interactive curation (`rebase`/`split`/`squash`/`absorb`/`abandon`).**

---

## 1. Verified `jj-lib 0.48.0` Upgrade & Workspace Surface

Inspected directly from `~/.cargo/registry/src/*/jj-lib-0.48.0/Cargo.toml` and `src/{lib,workspace,rewrite,absorb,git}.rs`:

- **Version & MSRV:** `jj-lib = "0.48.0"`, `edition = "2024"`, `rust-version = "1.97.1"`, `license = "Apache-2.0"`.
- **Feature Flags:**
  - `default = ["git"]` (`dep:gix`, `jj-simple-stores/git`, `dep:jj-git-backend`).
  - `gix = "0.90.0"` with `default-features = false` and `features = ["attributes", "auto-chain-error", "blob-diff", "index", "max-performance", "sha1", "sha256"]` (note: **verify** in Phase 702 whether `gix` still pulls `reqwest 0.13` / `aws-lc-rs`; do NOT edit `contracts/crypto/transport-providers.v1.json` without explicit user authorization).
  - `watchman = ["jj-local-working-copy/watchman"]` (optional opt-in acceleration for very large repos; evaluate behind a non-default feature flag so clean clones retain zero external daemon requirements).
- **Dependabot Tracking (`.github/dependabot.yml`):** Dedicated `jujutsu` Cargo group covering `jj-lib*` and `jj-*` across `major`, `minor`, and `patch` (since pre-1.0 minor bumps like `0.42 -> 0.48` are treated as "major" by Cargo semver and were previously excluded from the `rust-deps` group).
- **`!Send` Actor Isolation:** Retain `JjActor` (`crates/vox-vcs/src/jj_actor.rs`) running a dedicated current-thread Tokio runtime per workspace/repo handle behind `Send + Sync` `mpsc` + `oneshot` channels with `std::panic::catch_unwind` and `OP_TIMEOUT`.

---

## 2. Core Multi-Agent VCS Patterns

### 2.1 Dual-Identity Fix: True Change ID vs. Commit ID vs. Operation ID
Never hash `OperationId` into `ChangeId`:
- **`JjChangeId`:** Stable logical identity across rebases, amends, splits, and conflict resolution (`commit.change_id().reverse_hex()` — canonical `jj` `z..k` reversed hex encoding).
- **`JjCommitId`:** Immutable content-addressed snapshot identity (`commit.id().hex()`).
- **`JjOperationId`:** Immutable repo-view transaction identity (`repo.op_id().hex()`), used strictly for `op log` / `op restore` rollback checkpoints.

### 2.2 Multi-Workspace Lifecycle (`add` / `forget` / `check_stale` / `update-stale`)
Key every agent workspace deterministically by `(project_id, repo_id, agent_slot)` → workspace name `ws-<project_slug>-<repo_slug>-<slot>`:
- **Add (`jj workspace add`):** `Workspace::init_workspace_with_existing_repo(ws_root, repo_path, &repo, wc_factory, ws_name, op_ws_name)` (`jj-lib-0.48.0/src/workspace.rs:420`). Each workspace owns its own working-copy commit (`@`) on disk while sharing the underlying repo object store.
- **Forget (`jj workspace forget`):** `tx.repo_mut().remove_workspace(&ws_name).await?` (`repo.rs:1271`) + remove entry from `WorkspaceStore`, leaving cleanup of the directory controlled by the harness.
- **Stale Detection (`WorkingCopyFreshness::check_stale`):** Before any mutating turn or rebase landing, compare `locked_wc.old_operation_id()` against `repo.op_id()` (`workspace.rs:723`). Returns:
  - `Fresh` → safe to proceed.
  - `Updated(op)` → reload `ReadonlyRepo` at `op`.
  - `WorkingCopyStale` / `SiblingOperation` → checkout updated `wc_commit` (`workspace.check_out(...)`) or run `create_and_check_out_recovery_commit(...)` (`workspace.rs:786`) — never silently overwrite dirty agent files!

### 2.3 Colocated Git (`--colocate`) & Out-of-Band Raw-Git Reconciliation
- Initialize via `Workspace::init_colocated_git(&settings, root)` (`workspace.rs:275`) when no `.jj/` exists (graceful fallback if user repo is non-Git or read-only).
- **Important `jj 0.48` safety fix:** `jj 0.48` tightened colocated `HEAD` export so read-only / `--ignore-working-copy` / `--at-op` flows never export unintended changes back to Git `HEAD`.
- **Drift Detection & Reconciliation (`jj git import`):** Before snapshotting or rebasing, invoke `jj_lib::git::import_head` (`git.rs:1234`) and `jj_lib::git::import_refs` (`git.rs:636`) inside a `Transaction` to absorb any out-of-band raw `git commit`, `git checkout`, or `git fetch` executed by external IDEs/tools.

### 2.4 Anonymous Working-Copy Revisions & Bookmark Firewall
- Agents **never** attach named Git branches during iterative work. Every agent edits an anonymous working-copy commit (`@` of its `ws-*` workspace) tracked by `JjChangeId`.
- **Bookmark Firewall Policy:** Named Git-facing bookmarks (`main`, `proj/<slug>/integration`) live exclusively behind a gate requiring:
  1. Zero unresolved `MergedTree` conflicts in the target stack.
  2. Passing build/test/lint/DDD verification receipt for that exact `JjCommitId`.
  3. Monotonic lease / fencing check confirming no stale worker is promoting an outdated stack.
- Only then does the Orchestrator call `tx.repo_mut().set_local_bookmark_target(...)` + `jj_lib::git::export_refs` / `jj_lib::git::push_refs`.

### 2.5 First-Class Algebraic Conflicts & Auto-Rebase
- When Project Tab A lands a revision onto the integration base, the Orchestrator rebases Project Tab B's in-flight revision stack using `jj_lib::rewrite::move_commits` / `rebase_commit` (`rewrite.rs:125, 545`).
- Unlike Git, **conflicts never abort the rebase**; `jj` writes a valid `MergedTree` containing the algebraic conflict directly into the revision graph.
- Unrelated descendants continue building/inspecting without deadlock.
- Inspect conflicts via `tree.has_conflict()` + `tree.conflicts()` + `materialize_tree_value` → `MaterializedTreeValue::FileConflict`. Materialized conflicts automatically enqueue a high-priority **`ConflictResolutionTask`** carrying both Project Tabs' intent descriptions, base/left/right sides, and Change IDs.

### 2.6 Non-Interactive Code Curation (`split`, `squash`, `absorb`, `abandon`)
Every curation primitive **must** be strictly non-interactive (no `$EDITOR` subprocess hangs):
- **`squash` / `split`:** Use `jj_lib::rewrite::squash_commits` (`rewrite.rs:1266`) and path-scoped `Matcher` / `FilesetExpression` trees to split incidental shared-file edits from feature commits.
- **`absorb`:** Use `jj_lib::absorb::{AbsorbSource, split_hunks_to_trees, absorb_hunks}` (`absorb.rs:63, 108, 308`) to automatically route fixup hunks from `@` into their originating ancestor revisions without interactive prompts.
- **`abandon`:** Use `CommitRewriter::abandon(self)` (`rewrite.rs:220`) / `record_to_abandon` (`rewrite.rs:523`) to discard failed agent attempts while auto-rebasing valid child commits.
- **`op log` / `op restore`:** Walk ancestors via `op_walk::walk_ancestors` and record `JjOperationId` checkpoints prior to every risky cross-repo stack operation; rollback restores repo view AND checks out workspace trees atomically.

### 2.7 Concurrent Read Safety (`--ignore-working-copy`) & Large-Repo Snapshot Bounds
- **Read-Only Probes:** Telemetry polls, DAG graph queries, OpenWiki/KB indexers, and UI refresh loops call `workspace.repo_loader().load_at_head(Some(ws_name))` (`workspace.rs:494`) **without** acquiring `start_working_copy_mutation()` or calling `snapshot()`. This mirrors `jj --ignore-working-copy` with zero write contention and zero `.git/HEAD` side effects.
- **Bounded `SnapshotOptions`:** Replace `GitIgnoreFile::empty()` and `max_new_file_size: u64::MAX` with repo `.gitignore` + `.voxignore` chains and a configurable byte ceiling (default e.g. `16 MiB` per newly tracked file) so `target/`, `node_modules/`, and model weights are never accidentally snapshotted.
- **Watchman Acceleration (Optional):** Behind Cargo feature `watchman`, `jj-local-working-copy/watchman` enables instant fsmonitor dirty-file enumeration on massive monorepos while falling back cleanly to stat-cache scanning when Watchman is absent.

---

## 3. CLI Migration Target (`crates/vox-cli/src/commands/vcs.rs`)
Phase 702 also covers migrating `vox vcs annotate` and `vox vcs merge`/`rebase` off `Command::new("jj")` onto `vox-vcs` (`jj_lib::annotate`, `jj_lib::rewrite`), shrinking or retiring the `raw-jj-exec` exemption in `docs/src/architecture/layers.toml`.

---

## Sources
- Installed host binary: `jj 0.48.0`
- Registry source inspected: `jj-lib 0.48.0` (`Cargo.toml`, `src/lib.rs`, `src/workspace.rs`, `src/rewrite.rs`, `src/absorb.rs`, `src/git.rs`)
- Existing Vox crate: `crates/vox-vcs/src/{lib,backend,jj_actor,jj_backend,types}.rs`
- Official Jujutsu docs & 2025–2026 multi-agent workspace reports (https://docs.jj-vcs.dev/, https://github.com/jj-vcs/jj, https://colonydev.com, https://repowise.dev, https://zagran.dev)
