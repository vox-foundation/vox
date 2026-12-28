---
title: "How-To: Test Your Logic"
description: "Write automated test cases using Vox."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
code_anchors:
  - "contracts/cli/command-registry.yaml"
  - "crates/vox-compiler/src/lib.rs"
  - "examples/golden/mobile_test.vox"
---
# How-To: Test Your Logic

Learn how to write and run automated tests for your Vox application using the built-in test runner.

## 1. Writing Unit Tests

Use the `@test` decorator to mark functions as test cases. These functions can be run with the `vox test` command.

```vox
@test 
fn test_addition() to Unit {
    assert(1 + 1 is 2)
}
```

## 2. Hand-Rolled Setup Helpers (Fixtures)

Rather than language-level magic, Vox encourages simple, plain functions for setup logic that can be reused across test cases.

```vox
type TestFixture {
    seed_value: int
}

fn setup_mock_db() to TestFixture {
    return { seed_value: 1 }
}

@test
fn test_query() to Unit {
    let db_ctx = setup_mock_db()
    assert(db_ctx.seed_value is 1)
}
```

> [!WARNING]
> Historical decorators `@fixture` and `@mock` are considered aspirational. Use standard helper functions for state-setup instead.

## 3. Property Writing with `@forall`

Vox supports property-based testing. The test runner will generate random inputs for your function to find edge cases where your assertions fail.

```vox
@forall
fn test_addition_commutative(a: int, b: int) to Unit {
    assert(a + b is b + a)
}
```

## 4. Fuzzing with `@fuzz`

For deeper security and stability testing, the `@fuzz` decorator uses the project's native LLVM-based fuzzer to explore illegal execution paths.

```vox
@fuzz
fn fuzz_parser(input: str) to Unit {
    let _result = std.json.parse(input) // Fuzzer tries to crash this
}
```

## 5. Running Tests and Output Format

Use the `vox test` command to execute your suite.

```bash
vox test src/
```

**Output Example**:
```text
[PASS] tests::test_addition (1.2ms)
[PASS] tests::test_addition_commutative (100 iterations)
[FAIL] tests::fuzz_parser
       > Reason: Panic at core.vox:120 (division by zero)
       > Input: "{"a": 0}"
```

## Summary
- Use `@test` for standard unit tests.
- Use `@forall` for property-based data validation.
- Use `@fuzz` for security and crash-resilience testing.
- Write standard functions that serve as setups, fixtures, and mocks explicitly.
- Run `vox test <path>` to execute blocks tagged with `@test`.

## Related
- [CLI Reference](../reference/cli.md) — `vox test` flags and configuration.
- [Durable Workflows](../tutorials/tut-workflow-durability.md) — Understanding testable workflows.

## Live Reference (Auto-Synced)

<!-- openwiki:auto:start id="cli-subcommand:test" -->
| Command | Status | Product Lane | Feature Gate |
|---|---|---|---|
| `vox test` | `active` | `app` | — |
<!-- openwiki:auto:end -->
