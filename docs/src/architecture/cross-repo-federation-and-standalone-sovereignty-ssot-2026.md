---
title: "Cross-Repo Federation and Standalone Sovereignty SSOT"
description: "Architecture and verification contracts for repository federation across vox and optional private vox-ops while ensuring offline standalone sovereignty."
category: "Architecture SSOTs"
status: "current"
topic: "version-control"
domain: "platform"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
---

# Cross-Repo Federation and Standalone Sovereignty SSOT

<!-- kb:summary -->
This document defines the single source of truth for repository federation and standalone sovereignty across the Vox ecosystem. The public `vox` monorepo houses the core compiler, runtime, MCP, MENS, Axis desktop GUI (`crates/vox-gui`), and docs site (`docs-astro`). Optional private operations (`vox-ops`) connects through an explicit `.vox/repositories.yaml` contract spine covering `contracts/telemetry/`, verified with BLAKE3 parity and missing-file drift checks while absent optional checkouts are gracefully skipped. The former `vox-axis` and `voxlang.org` mirrors are archived into `vox`, and `vox.education` remains standalone. The public `vox` tree maintains strict standalone sovereignty with zero private runtime dependencies and offline-first defaults.
<!-- /kb:summary -->

## Overview

Vox coordinates development across the public monorepo and its optional private operations sibling while strictly preserving standalone sovereignty of the open-source repository.

The topology comprises:
1. **`vox` (Core Monorepo):** Public compiler, actor runtime, standard library, CLI, Axis desktop GUI (`crates/vox-gui`), documentation site (`docs-astro`), and contract schemas at `.`. Role: `core`.
2. **`vox-ops` (Private Operations):** Infrastructure, private telemetry receiver, and cloud deployment stack at `../vox-ops`. Role: `private-ops`, marked `optional: true`.
3. **`vox.education` (Standalone):** Separate product repository, intentionally unfederated.

The former mirror repositories `vox-axis` and `voxlang.org` have been archived and consolidated permanently into `vox`.

```vox-diagram
graph {
    direction: down

    container workspace: "Local Workspace" {
        node vox: "vox (Public Monorepo)"
        node ops: "vox-ops (Private Ops - Optional)"
    }

    container monorepo: "vox In-Tree Surfaces" {
        node gui: "Axis GUI (crates/vox-gui)"
        node docs: "Docs Site (docs-astro)"
    }

    workspace.vox -> workspace.ops: "shared contracts/telemetry/"
    workspace.vox -> monorepo.gui: "in-tree crate & UI"
    workspace.vox -> monorepo.docs: "in-tree Astro portal"
}
```

## Contract Spine: `.vox/repositories.yaml`

The explicit multi-repository catalog manifest is stored at `.vox/repositories.yaml`. It replaces ambient directory crawling with an auditable topology specification:

```yaml
schema_version: 1
primary_repository_id: vox
repositories:
  - repository_id: vox
    display_name: vox
    root_path: .
    access_mode: local
    role: core
    optional: false
    capabilities: [read_file, list_files, text_search, history_search]
    shared_contracts:
      - contracts/telemetry/
  - repository_id: vox-ops
    display_name: vox-ops
    root_path: ../vox-ops
    access_mode: local
    role: private-ops
    optional: true
    capabilities: [read_file, list_files, text_search, history_search]
    shared_contracts:
      - contracts/telemetry/
    cargo_patch_crates:
      - vox-ops
```

### Optional Repository Grace Period

Repositories marked `optional: true` (such as `../vox-ops`) may be absent on standard developer machines, public forks, or CI runners. When absent:
- Catalog resolution reports status `skipped_absent_optional`.
- Cross-repository contract parity checks gracefully skip the checkout without failing the build.
- Query routines (`repo_query_text`, `repo_query_file`) list the repository in their `skipped` audit trace without emitting fatal errors.

## Cross-Repo Contract Parity Verification

The contract parity verification routine (`verify_cross_repo_contract_parity`) computes cryptographic BLAKE3 digests of shared telemetry contracts across all present repositories:
- Any file under a `shared_contracts` prefix present in one repository is checked across every other present repository declaring that prefix.
- If a file is missing from another present repository or has a different hash, a `ContractDrift` record identifies the conflicting repositories and digests (recording `"MISSING"` for absent files).
- If all hashes match, the federation is in complete parity (`in_parity: true`).

## Standalone Sovereignty Invariants

Standalone sovereignty (`verify_standalone_sovereignty`) ensures that the core `vox` repository remains fully functional, compilable, and auditable in isolation:
1. **Zero Private Dependency:** Root `Cargo.toml` has zero dependency on `vox-ops` or `vox_ops`.
2. **Lean Default Compilation:** Root `Cargo.toml` sets `default-members = ["crates/vox-cli"]`, ensuring heavy GUI surfaces (`vox-gui`) do not bloat standard terminal builds.
3. **Offline-Safe Posture:** Telemetry defaults to zero-surprise opt-in; local operations function without network access or cloud credentials (`VOX_OFFLINE=1` and `VOX_TELEMETRY=off` compliant).
4. **Self-Contained Subsurface Manifests:** `crates/vox-gui` and `docs-astro` maintain valid, independent package manifests.

## Local Cargo Patch Linking

For synchronized development across sibling repositories, `render_local_cargo_patch_block(workspace_root, enable)` generates the `[patch.crates-io]` manifest block:
- When enabled, it maps federated crates to their sibling checkout paths.
- When disabled, it comments out patch directives, preserving lockfile reproducibility.
