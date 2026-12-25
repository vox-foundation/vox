# Phase 718: Human-Attested Golden Drift Benchmark Verification & Gate Unlock - Context

**Gathered:** 2026-12-25
**Status:** Ready for planning
**Mode:** Autonomous with explicit `BENCH-02` human sign-off gate
**Worktree:** `/Users/brbrainerd/dev/vox-wt-openwiki-v127` (`feat/openwiki-autonomous-docs-v127`)

<domain>
## Phase Boundary

Deliver `BENCH-01`, `BENCH-02`, `BENCH-03`, and `BENCH-04`:
- Deterministic audit command (`vox audit docs --audit-golden-set`) checking all `89` git-mined cases in `contracts/reports/docs-freshness/golden-drift-eval-set.v2.json` against `HEAD` file existence, retired-symbol contracts, CLI registries, and AST anchors, flagging stale/mislabeled/ambiguous cases.
- Auditable human-review packet (`718-HUMAN-REVIEW-PACKET.md`) with `case_sha256` digest over `(doc_path, stale_line, fixed_line, label)` so edits invalidate stamps and fail closed.
- Keep `MIN_HUMAN_REVIEWED_CASES = 50`, `precision >= 80%`, and `false_positive_rate <= 10%` completely unweakened; **NEVER** forge `human:*` stamps.
- Mutation regression unit tests proving `run_self_heal_bot_check` re-locks immediately if `human < 50`, `precision < 80%`, or `fpr > 10%`.
</domain>

<decisions>
## Implementation Decisions

- Agents audit and prepare `718-HUMAN-REVIEW-PACKET.md` only; `reviewed_by: "human:<handle>-<YYYY-MM-DD>"` is written ONLY after explicit user confirmation in chat.
- Add optional `#[serde(default)] pub case_sha256: Option<String>` on golden-set cases so existing JSON remains backwards-compatible while stamped cases are tamper-evident.
</decisions>
