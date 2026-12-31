---
name: skill-compiler
description: "Checks Vox source files, and checks and tests a Rust project with cargo."
metadata:
  vox-id: vox.compiler
  vox-version: "0.1.0"
  vox-author: vox-team
  vox-category: compiler
  vox-tools:
    - vox_validate_file
    - vox_run_tests
    - vox_check_workspace
  vox-tags:
    - compile
    - build
    - cargo
    - check
  vox-permissions:
    - read_files
    - shell_exec
---

# Vox Compiler Skill

Checks a Vox source file, and checks and tests a Rust project.

## Tools

- `vox_validate_file` — check a single `.vox` source file; it does not understand other languages
- `vox_run_tests` — run `cargo test` for one crate
- `vox_check_workspace` — run `cargo check` across the entire workspace

`vox_run_tests` and `vox_check_workspace` need a Rust project and `cargo` on the machine.

## Usage

Use `vox_validate_file` for quick checks while editing a `.vox` file.
In a Rust project, use `vox_check_workspace` before submitting any PR to catch compilation errors early, and `vox_run_tests` to verify a specific crate after changes.
