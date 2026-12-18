# Phase 672 Context: 4-Tier Execution Triage, RTK Pruning, Calibrated Tier-1 Router & SchemaShield-Lite

**Date:** 2026-12-17
**Milestone:** `v11.8` (`mens-hub-spoke-pipeline-v118`)
**Requirements:** `TRIAGE-01`, `TRIAGE-02`, `TRIAGE-03`, `TRIAGE-04`, `TRIAGE-05`, `TRIAGE-06`

## Decisions & Constraints
1. **Tier-0 CLI Output Pruning (`TRIAGE-01`):** Prune noisy shell command stdout in `<25 ms` (60%–90% reduction) while persisting raw unmodified logs to `.vox/cache/tee/<hash>.log`; never token-drop `.vox` or `.rs` source files.
2. **Compiler Diagnostic Repair Cards (`TRIAGE-02`):** Ensure all `31/31`+ HIR validation points in `validate_module` emit non-empty `correction_hint` payloads + `HirRepairCard` / SchemaShield error cards.
3. **Calibrated Tier-1 Routing (`TRIAGE-03`):** Fit Platt calibration (`ECE < 0.06`) over `SelectionIntent` / OOS abstention (`>= 97%` turn-away) with zero GPU KV contention.
4. **KV-Cache-Safe Tool Shortlisting (`TRIAGE-04`):** Pin `<= 6` immutable spoke core tools at index 0 and append `<= 4` overflow tools monotonically at the tail.
5. **SchemaShield-Lite (`TRIAGE-05`):** Pre-call validation + strict 1-shot constrained repair (`repair_attempt == 0`) ahead of MCP dispatch.
6. **Edge Backbones (`TRIAGE-06`):** Route 128K long-log triage on `<= 16 GB` hosts to `LFM3-1.7B` (`Q4_0`) and offload macOS prose formatting to `SystemLanguageModel` (`0 MiB` VRAM).
