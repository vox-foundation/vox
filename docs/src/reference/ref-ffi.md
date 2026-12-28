---
title: "Reference: FFI and interop"
description: "Rust crate imports, extern declarations, and frontend bridge boundaries."
category: "Language Reference"
status: "current"
training_eligible: true
training_rationale: "Single entrypoint for native and JS interop docs."
schema_type: "TechArticle"
code_anchors:
  - "crates/vox-compiler/src/lib.rs"
  - "crates/vox-codegen/src/lib.rs"
---

# Reference: FFI and interop

## Rust crates (`import rust:`)

- Vox sources may import Rust crates using `import rust:<crate>` (see [syntax](./ref-syntax.md)).
- Lockfile and dependency roles are described in [CLI reference](./cli.md) and [package manager](./ref-package-manager.md).

## `extern fn`

- `extern` is a lexer keyword for foreign-call surfaces; detailed semantics follow codegen and capability rules — track [`gui-native-roadmap-status-2026.md`](../architecture/gui-native-roadmap-status-2026.md) and frontend interop plans.

## JavaScript / TypeScript emit

- Component and route surfaces emit to the React baseline per [`external-frontend-interop-plan-2026.md`](../architecture/external-frontend-interop-plan-2026.md).

## See also

- [`where-things-live.md`](../architecture/where-things-live.md) — crate map (`vox-compiler`, `vox-codegen`, …)

## Live Reference (Auto-Synced)

<!-- openwiki:auto:start id="crate-overview:vox-codegen" -->
- **Crate:** `vox-codegen` · **Layer:** `L3` · **Kind:** `library` · **Manifest:** [`crates/vox-codegen/Cargo.toml`](../../../crates/vox-codegen/Cargo.toml) · **API:** [`vox-codegen`](../api/vox-codegen.generated.md)
- **Description:** Codegen + WebIR + hir_export extracted from vox-compiler. Consumes analysis types from vox-compiler.
<!-- openwiki:auto:end -->
