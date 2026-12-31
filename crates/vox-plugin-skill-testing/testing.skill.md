---
name: skill-testing
description: "Runs the tests of a Rust project with cargo and shows their coverage."
metadata:
  vox-id: vox.testing
  vox-version: "0.1.0"
  vox-author: vox-team
  vox-category: testing
  vox-tools:
    - vox_run_tests
    - vox_test_all
    - vox_coverage_report
  vox-tags:
    - test
    - coverage
    - ci
    - validation
  vox-permissions:
    - read_files
    - shell_exec
---

# Vox Testing Skill

Runs the tests of a Rust project. All of these tools need `cargo` on the machine.

## Tools

- `vox_run_tests` — run `cargo test` for one crate (`crate_name`), only matching tests with `test_filter`
- `vox_test_all` — run the full test suite across all crates
- `vox_coverage_report` — show how much of the code the tests reach, of one crate with `crate_name`; it also needs `cargo-llvm-cov`

## Usage

Use `vox_run_tests` with a crate name to quickly validate a single component.
Run `vox_test_all` before merging a branch, unless the project's own rules leave the full suite to its CI.
Always run tests after modifying schema migrations or public APIs.
