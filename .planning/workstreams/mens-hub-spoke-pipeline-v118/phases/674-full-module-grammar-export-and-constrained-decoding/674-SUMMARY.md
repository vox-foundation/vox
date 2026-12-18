# Phase 674 Summary

**Status:** Complete (2026-12-17). Requirements: `GRAM-01`, `GRAM-02`, `GRAM-03`, `GRAM-04`, `GRAM-05`.

## Delivered
- `GRAM-01` & `GRAM-05` (`crates/vox-grammar-export/src/{gbnf.rs, lib.rs, lark.rs}`): Replaced the expression-only GBNF stub with full-module + `RunMode::Script` rules covering VUV v2 components (`scroll_area`, `app_shell`, `bento_grid`, etc.); gated GBNF export on `allow_patched_gbnf_llama_cpp && validate_cve_safe_grammar_engine(...)` while preserving default `CVE-2026-2069` failure; extended `emit_lark()` with bare-keyword declarations and script statements.
- `GRAM-02` (`crates/vox-grammar-export/src/x_grammar_2.rs`): Added `ConstrainedBackendChoice` and `select_constrained_grammar_backend` routing recursive `$ref` / `minItems` / `maxItems` schemas to `llguidance` Lark fallback.
- `GRAM-03` & `GRAM-05` (`crates/vox-constrained-gen/src/{think_fence.rs, lib.rs}`): Implemented `ThinkAwareConstrainedSampler<S>` (unconstrained `<think>...</think>`, grammar activated post-`</think>`) and `OllamaDgpuGrammarPolicy::should_disable_cpu_grammar`.
- `GRAM-04` (`crates/vox-grammar-export/src/json_schema.rs`): Placed `"kind"`/`"type"` at position 0 and added `canonicalize_discriminator_first_schema` preserving `": "` BPE token alignment.
- Updated `crates/vox-grammar-export/tests/export_test.rs::test_gbnf_export` for `root ::= module`.
