# Phase 677 Context: Ladder Escalation (`2B -> 27B`), Post-SFT RLVR Cleanup & `vLLM` aLoRA Prototype

**Date:** 2026-12-17
**Milestone:** `v11.8` (`mens-hub-spoke-pipeline-v118`)
**Requirements:** `CANARY-05`, `CANARY-06`, `CANARY-07`

## Decisions & Constraints
1. **Gated Escalation (`CANARY-05`):** Only recipes clearing primary `n >= 105` + disjoint sealed confirmation advance along `0.8B -> 2B -> 4B -> 9B -> 27B`; any spoke failing relative improvement holds at base routing.
2. **Scoped Post-SFT RLVR/DAPO (`CANARY-06`):** Invoked strictly after an SFT-passing spoke exhibits residual format or tool-hallucination leakage (`> 0%`), on fresh prompts only.
3. **Late-Prompted `aLoRA` (`CANARY-07`):** Activated in `vLLM >= 0.35.0` (`r >= 16`, `all-linear`, `pre_invocation_adapter_id == None`) once `>= 2` promoted spokes co-reside.
