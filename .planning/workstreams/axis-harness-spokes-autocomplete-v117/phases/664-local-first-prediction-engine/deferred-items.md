# Deferred items (phase 664)

Out-of-scope discoveries; not fixed by the plan that found them.

## From 664-02

- `crates/vox-orchestrator-mcp/tests/autonomous_chat_research_test.rs:11`: test target does not compile (`missing fields cv_max_passes and cv_mode in initializer of ChatMessageParams`). Pre-existing, unrelated to `SelectionIntent`; `cargo check -p vox-orchestrator-mcp --lib` passes.
- `crates/vox-populi/src/mens/gate_policy_tests.rs:135`: `write_bound_receipt` is never used (dead_code warning in the vox-populi lib test target). Pre-existing.
