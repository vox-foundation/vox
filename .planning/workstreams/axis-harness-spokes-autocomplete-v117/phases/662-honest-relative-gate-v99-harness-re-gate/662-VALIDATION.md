---
phase: 662
slug: honest-relative-gate-v99-harness-re-gate
status: draft
nyquist_compliant: false
---

# Phase 662 Validation Strategy

See the "Validation Architecture" section of `662-RESEARCH.md` for the per-requirement test map.

- Local sampling: `cargo check -p <crate>` and `cargo nextest run -p <crate> <filter>`, in the background. Full suites run on hosted CI.
- Every guard (fail-closed resolver, policy linter, staleness) needs a mutation proof: break it, see the test fail, restore.
- Manual only: none; Spike S3 numbers are cross-checked by an independent oracle test.
