---
phase: 662
slug: honest-relative-gate-v99-harness-re-gate
status: approved
authorship: written inline by the orchestrator (single-badge scope; UI agents not run)
---

# Phase 662 UI contract

Scope: a gate-state warning on an adapter in the existing Axis `mens` view. No new surface, no ladder rewrite (Phase 663).

- One text badge per flagged adapter: `Gate: FAIL`, `Gate: INCONCLUSIVE` or `Gate: needs re-gate`. PASS shows no warning badge.
- Meaning is carried by the text, not colour alone; reuse the existing warning/error badge styles and theme tokens.
- Tooltip / accessible description names the reason (failing suite, or which bound input changed).
- Empty or unreadable gate data renders `Gate: unknown`, never nothing and never PASS.
- Playwright stepper spec with mock IPC covers all four states and captures screenshots into `review-bundle/latest/` (not committed).
