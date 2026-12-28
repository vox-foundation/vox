---
title: "Tutorial: first .vox app (checkpoints)"
description: "Checkpoints for a minimal compile/run path"
category: "Tutorials"
status: "current"
sort_order: 3
schema_type: "HowTo"
code_anchors:
  - "examples/golden/hello.vox"
  - "crates/vox-ml-cli/src/lib.rs"
  - "contracts/cli/command-registry.yaml"
---

# First `.vox` app — checkpoints

Use this checklist beside [Building a Collaborative Task List](tut-first-app.md) and [golden examples](../../../examples/golden/hello.vox).

## Checkpoint A — parse

- [ ] Create `app.vox` with a top-level `fn` or use `examples/golden/hello.vox`.
- [ ] `vox check app.vox` exits **0** (or fix parse diagnostics).

## Checkpoint B — typecheck + HIR

- [ ] `vox check app.vox` shows no type errors.
- [ ] Optional JSON: `vox check app.vox --json` and confirm diagnostics carry `error_code` and `severity` when emitted from the shared pipeline.

## Checkpoint C — build / run (when applicable)

- [ ] `vox build app.vox` or your project’s documented build entry.
- [ ] `vox run …` for script mode (see [CLI reference](../reference/cli.md)).

## Checkpoint D — mens (optional)

- [ ] With **`populi`** feature: `vox populi serve` local smoke (requires `vox-ml-cli` installed with the `populi` feature; see [Beyond the CLI](../reference/installation.md#beyond-the-cli) and [Populi SSOT](../reference/populi.md)).

When stuck, capture **full** diagnostic output and cross-check [parser inventory](../reference/parser-ambiguity-inventory.md) and the [CLI reference](../reference/cli.md).

## Live Reference (Auto-Synced)

<!-- openwiki:auto:start id="crate-overview:vox-compiler" -->
- **Crate:** `vox-compiler` · **Layer:** `L3` · **Kind:** `library` · **Manifest:** [`crates/vox-compiler/Cargo.toml`](../../../crates/vox-compiler/Cargo.toml) · **API:** [`vox-compiler`](../api/vox-compiler.generated.md)
- **Description:** Unified Vox compiler crate containing lexer, parser, AST, HIR, typechecker, and codegen.
<!-- openwiki:auto:end -->


