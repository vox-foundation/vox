# Phase 674 Context: Full-Module Grammar Export, Unconstrained `<think>` & Discriminator-First Schemas

**Date:** 2026-12-17
**Milestone:** `v11.8` (`mens-hub-spoke-pipeline-v118`)
**Requirements:** `GRAM-01`, `GRAM-02`, `GRAM-03`, `GRAM-04`, `GRAM-05`

## Decisions & Constraints
1. **Full Module + Script GBNF (`GRAM-01`):** Replace the 33-line expression stub in `gbnf.rs` with full-module & `RunMode::Script` top-level rules covering `@table`/`table`, VUV v2 components, queries/mutations/workflows/actors/state_machines.
2. **XGrammar-2 & `llguidance` Fallback (`GRAM-02`):** Update `lark.rs` and route recursive `$ref` or `minItems`/`maxItems` > 0 schemas in `x_grammar_2.rs` safely to `llguidance` Lark fallback.
3. **Unconstrained `<think>` (`GRAM-03`):** `ThinkAwareConstrainedSampler` passes `<think>...</think>` scratchpad logits through unconstrained and engages inner grammar masking strictly after `</think>` (and/or code fence).
4. **Discriminator-First Schemas (`GRAM-04`):** Place `"kind"`/`"type"` first and `"reasoning"`/`"thought"` before conclusion fields in `json_schema.rs`, serialized with `": "` spacing for BPE token alignment.
5. **CVE-Safe Grammar Gating (`GRAM-05`):** Default GBNF remains blocked (`CVE-2026-2069`) unless explicitly opted in with verified `llama.cpp > 55abc39` or `vllm >= 0.35.0`, and disable CPU grammar masking on discrete-GPU Ollama.
