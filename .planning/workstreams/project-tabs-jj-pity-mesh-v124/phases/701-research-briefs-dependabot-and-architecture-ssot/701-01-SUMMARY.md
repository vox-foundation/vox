# Phase 701 Plan 01 Summary — Research Briefs, Pitfall Matrix, Dependabot & Architecture SSOT

**Milestone:** `v12.4` (`--ws project-tabs-jj-pity-mesh-v124`)  
**Phase:** `701` (`RES-01..04`)  
**Completed:** `2026-12-24`

## Deliverables

1. **Dependabot Monitoring (`.github/dependabot.yml`):** Added a dedicated `jujutsu` Cargo update group covering `jj-lib*` and `jj-*` across `major`, `minor`, and `patch` (excluded from `rust-deps`), and raised `open-pull-requests-limit` from `10` to `15` so pre-1.0 `jj-lib` bumps (`0.4x -> 0.4y`) are never buried or starved.
2. **Research Briefs (mirrored in `.planning/research/` and `.planning/workstreams/project-tabs-jj-pity-mesh-v124/research/`):**
   - `ANTHROPIC_PROJECTS_AND_HARNESS_UX.md` (`RES-01`)
   - `JJ_MULTI_AGENT_VCS_PATTERNS.md` (`RES-02`) — grounded against installed `jj 0.48.0`, downloaded `jj-lib 0.48.0` source, and `crates/vox-vcs`.
   - `MULTI_AGENT_MULTIREPO_PITFALLS.md` (`RES-03`) — 12 pitfalls (`P1..P12`) mapped 1:1 to architectural invariants and automated DDD contention tests.
3. **Formal Architecture SSOT (`RES-04`):** `docs/src/architecture/multi-repo-project-tabs-jj-pity-scheduler-ssot-2026.md` with compliant KB facets, `vox-diagram` architecture/sequence graphs, crate-layer placement (`layers.toml`), core structs, and the pity-timer + VRAM-affinity scoring equation.

## Key Discoveries Feeding Phase 702

- **Existing crate:** `crates/vox-vcs` already wraps `jj-lib = "0.42"` behind `JjActorHandle` (`!Send` isolation) and `layers.toml` `jj-lib-confined`.
- **MSRV note:** `jj-lib 0.48.0` requires `rust-version = "1.97.1"`. `rust-toolchain.toml` is already `1.98.1`, while `Cargo.toml [workspace.package] rust-version` is `"1.96"` — bump to `"1.97.1"` (or `"1.98"`) in Phase 702.
- **Transport crypto guardrail:** `jj-lib 0.48.0` uses `gix = "0.90.0"` (`default-features = false`). Verify whether `reqwest 0.13` / `aws-lc-rs` changes in Phase 702 without touching `contracts/crypto/transport-providers.v1.json` (USER-AUTHORIZED-ONLY).
- **Five concrete `vox-vcs` defects to fix in Phase 702:** `op_hex_to_change_id` conflation, single hardcoded `WorkspaceName::DEFAULT`, `GitIgnoreFile::empty()` + `max_new_file_size: u64::MAX`, missing `--ignore-working-copy` read path, and missing multi-workspace/curation/raw-Git import APIs.
