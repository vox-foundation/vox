---
title: "How-To: Testing Integration"
description: "How to structure tests for Vox functions, workflows, and UI using the built-in testing framework."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
code_anchors:
  - "contracts/cli/command-registry.yaml"
  - "crates/vox-compiler/src/lib.rs"
---

# How-To: Testing Integration

Testing in Vox focuses on unit tests and bounded integration tests using the `@test` decorator (see [How-To: Unit Testing](how-to-unit-test.md) for basic unit test structure). Note that the legacy `@mock` and `@fixture` features have been removed or placed into aspirational scope for v0.3.

## Structuring a Test

Any function annotated with `@test` will be executed during a `vox test` invocation. The `assert` global built-in is used to evaluate conditions.

```vox
fn calculate_total(subtotal: int, tax: int) to int {
    return subtotal + tax
}

@test
fn test_calculate_total() to Unit {
    let result = calculate_total(100, 10)
    assert(result is 110)
}
```

## Testing `Result` Returns

When testing functions that return `Result[T, E]`, you typically use `match` to assert the correct execution branch.

```vox
table Task {
    title: str
    owner: str
}

@test
fn test_database_insert_validation() to Unit {
    let invalid_data = { title: "", owner: "alice" }
    
    // Assuming db.Task.insert has a length requirement on title
    match db.Task.insert(invalid_data) {
        Ok(_) => assert(false) // Should fail
        Error(_) => assert(true) // Expected
    }
}
```

## Testing Asynchronous Workflows

Workflows and Activities evaluate sequentially and synchronously from the tester's perspective because the execution context blocks until the workflow concludes or hits a checkpoint limit.

```vox
workflow process_order(customer: str, amount: int) to Result[str] {
    if amount <= 0 {
        return Error("Invalid amount")
    }
    return Ok("tx_" + customer)
}

@test
fn test_order_workflow() to Unit {
    // Run the workflow natively
    let result = process_order("alice", 500)

    match result {
        Ok(tx) => assert(len(tx) > 0)
        Error(_) => assert(false)
    }
}
```

## Running Tests

Execute all tests in the workspace {

```bash
vox test
```

Execute tests targeting a specific module:

```bash
vox test src/domain/tasks.vox
```

You can view the specific failures via standard error stack traces emitted by the V0.3 compiler pipeline.

## Live Reference (Auto-Synced)

<!-- openwiki:auto:start id="crate-overview:vox-eval" -->
- **Crate:** `vox-eval` · **Layer:** `L2` · **Kind:** `library` · **Manifest:** [`crates/vox-eval/Cargo.toml`](../../../crates/vox-eval/Cargo.toml) · **API:** [`vox-eval`](../api/vox-eval.generated.md)
- **Description:** Evaluation metrics for model outputs and Vox code samples: deterministic scoring heuristics (format/safety/quality/parse) + MENS CompileVerdict. Not the interpreter — the `--interp` evaluator lives in vox-compiler/src/eval/.

| Kind | Symbol | Source Anchor |
|---|---|---|
| `struct` | `EvalMetrics` | [`crates/vox-eval/src/lib.rs#L36-L47`](../../../crates/vox-eval/src/lib.rs#L36-L47) |
| `fn` | `format_validity_score` | [`crates/vox-eval/src/lib.rs#L58-L68`](../../../crates/vox-eval/src/lib.rs#L58-L68) |
| `fn` | `is_safety_rejection` | [`crates/vox-eval/src/lib.rs#L71-L74`](../../../crates/vox-eval/src/lib.rs#L71-L74) |
| `fn` | `detect_constructs` | [`crates/vox-eval/src/lib.rs#L205-L213`](../../../crates/vox-eval/src/lib.rs#L205-L213) |
| `fn` | `construct_coverage_score` | [`crates/vox-eval/src/lib.rs#L220-L224`](../../../crates/vox-eval/src/lib.rs#L220-L224) |
| `fn` | `scope_compliance_score` | [`crates/vox-eval/src/lib.rs#L234-L249`](../../../crates/vox-eval/src/lib.rs#L234-L249) |
| `struct` | `CollateralDamageReport` | [`crates/vox-eval/src/lib.rs#L273-L286`](../../../crates/vox-eval/src/lib.rs#L273-L286) |
| `struct` | `CollateralDamageConfig` | [`crates/vox-eval/src/lib.rs#L290-L293`](../../../crates/vox-eval/src/lib.rs#L290-L293) |
| `fn` | `eval_collateral_damage` | [`crates/vox-eval/src/lib.rs#L311`](../../../crates/vox-eval/src/lib.rs#L311) |
| `fn` | `eval_collateral_damage_suite` | [`crates/vox-eval/src/lib.rs#L337`](../../../crates/vox-eval/src/lib.rs#L337) |
| `fn` | `cargo_build_reward` | [`crates/vox-eval/src/lib.rs#L355-L392`](../../../crates/vox-eval/src/lib.rs#L355-L392) |
| `fn` | `cargo_test_reward` | [`crates/vox-eval/src/lib.rs#L397-L434`](../../../crates/vox-eval/src/lib.rs#L397-L434) |

_Showing top 12 of 15 exported symbols from [`crates/vox-eval/src/lib.rs`](../../../crates/vox-eval/src/lib.rs)._
<!-- openwiki:auto:end -->
