# Roadmap: `v12.1` — Domain-Aligned Spoke Evals, Oratio Lane & Orchestrator Integration

## Overview

Continuing cleanly after `v12.0` (`678–683`), milestone `v12.1` spans **Phases `684–688`**.

## Phases

- [ ] **Phase 684: Domain-Specific Canary Curve and Multi-Rung Relative Gate** (`GATE-MR-01`, `CURVE-DOM-01`)
- [ ] **Phase 685: Oratio Speech-to-Code Corpus, Powered Eval Suites and Relative Gate** (`ORATIO-01`, `ORATIO-02`)
- [ ] **Phase 686: Vox-Arch and Harness High-Signal Corpora and Diff-Focus Spans** (`CORP-SIG-01`)
- [ ] **Phase 687: Full Harness and Orchestrator Spoke Routing and Before-After Proof** (`ROUTE-INT-01`)
- [ ] **Phase 688: Sequential Canary Verification and Multi-Size Ladder Escalation** (`CANARY-SEQ-01`)

### Phase 684: Domain-Specific Canary Curve and Multi-Rung Relative Gate
**Goal:** Replace math-only `G5` curve halting with paired domain `SuiteReport` progression and support multi-rung `allowed_base_pins` / `min_usable_floor_by_pin` in `RelativeGatePolicy`.
**Depends on:** Nothing
**Plans:** TBD

### Phase 685: Oratio Speech-to-Code Corpus, Powered Eval Suites and Relative Gate
**Goal:** Materialize `oratio_powered_105` (108) and `oratio_sealed_confirm` (36), add `eval-spoke` Oratio scoring, and wire `eval-gates-oratio.yaml` + multi-rung policies.
**Depends on:** Phase 684
**Plans:** TBD

### Phase 686: Vox-Arch and Harness High-Signal Corpora and Diff-Focus Spans
**Goal:** Eliminate `rust_source.jsonl` dilution, guarantee `diff_focus_rows > 0` (`diff_focus_weight: 2.5`) on `vox-arch`/`harness`, wire `oratio` and `harness` sources/refills, and verify `500/1500/5000` datasets before GPU runs.
**Depends on:** Phase 685
**Plans:** TBD

### Phase 687: Full Harness and Orchestrator Spoke Routing and Before-After Proof
**Goal:** Align `DomainRouter`, `MensCatalog`, `ModelRegistry`, fast-apply, and `oratio_tools` with spoke-scoped routing and prove before/after behavior with targeted tests.
**Depends on:** Phase 686
**Plans:** TBD

### Phase 688: Sequential Canary Verification and Multi-Size Ladder Escalation
**Goal:** Execute sequential Metal GPU canaries (`vox-lang` -> `oratio` -> `vox-arch` -> `harness`) using domain-specific curves and escalate passing recipes up the ladder.
**Depends on:** Phase 687
**Plans:** TBD
