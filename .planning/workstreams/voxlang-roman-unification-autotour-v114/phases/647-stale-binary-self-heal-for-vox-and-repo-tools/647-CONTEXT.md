# Phase 647 — Stale-binary self-heal for vox and repo tools

## Problem (observed 2026-12-18)
`pnpm --dir docs-astro encode:axis-tour` (the frontpage/tutorial updater) died at its last step:
`installed vox is stale: built at commit 7301 (75c266ec3), but the working tree is at commit 7352`.
`crates/vox-cli/src/freshness.rs` compares only `git rev-list --count`, so **any** commit (docs, webp,
planning, other crates) marks every installed `vox` stale. All `vox ci *` guards and every script that shells
to them then hard-fail. Agents either set `VOX_SKIP_FRESHNESS_CHECK=1` (losing the protection) or start a
multi-minute `cargo install` (memory: never block the foreground on cargo).

History: the count-based check was introduced to stop confidently-wrong guard verdicts from same-version
stale binaries (doc comment, `freshness.rs`). That goal stays. The over-reporting is the defect.

## Decision
Keep the count as a fast pre-filter. When it says stale, prove relevance:
- `git diff --name-only <embedded hash> HEAD`
- the binary's inputs are computed at runtime from the manifests, not hardcoded:
  - the crate plus its transitive non-dev workspace path deps (including `[target.*]` and build-deps)
  - files those crates embed with `include_str!`/`include_bytes!` (relative or `CARGO_MANIFEST_DIR` form)
  - `rerun-if-changed` paths in their build scripts
  - workspace build files: `Cargo.toml`, `Cargo.lock`, toolchain, `.cargo/config.toml`
- Stale only if a changed path hits an input. A new state, `Behind`, means the binary is older but nothing it
  depends on changed, and it passes.
- It fails closed: an unknown hash (shallow clone), unreadable manifests or git failure keep the old `Stale` verdict.

Not overfitted: nothing names `docs/`, webp or the tour. It is the definition of "would rebuilding change this
binary". `binary_inputs(repo_root, crate_dir)` takes any crate dir, so other repo binaries (`vox-arch-check`,
`gui-visual-review`, the cargo shim) can reuse it.

## Proof (before/after)
- `freshness::tests::binary_inputs_follow_deps_embeds_and_skip_dev_deps`: a fixture workspace.
  - A docs-only change: old rule stale, new rule not.
  - Changes to an embedded contract, a dependency crate, `Cargo.lock` or a target-specific dependency still
    block.
  - A change to a dev-dependency does not block.
- `real_vox_cli_inputs_include_embedded_contracts`: the real workspace's input set includes `contracts/`
  and excludes `docs/src/assets`.
- Live replay: `git diff --name-only 75c266ec3 HEAD` for the 51-commit incident, classified with the new input set
  (recorded in 647-SUMMARY.md).

## Deferred
- Auto-rebuild on `Stale` (`vox doctor --fix` running `cargo install` in the background). Add it if `Stale`
  still blocks often after this lands. Measure with `vox doctor` rows.
