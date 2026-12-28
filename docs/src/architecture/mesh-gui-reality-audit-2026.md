---
title: "Vox Mesh GUI Reality-vs.-Paper-UI Audit (2026)"
description: "Ground-truth architectural audit of Vox Axis Mesh and Populi UI panels, Tauri host commands, MCP tools, Pity-Timer scheduler wiring, onboarding URLs, and lifecycle gaps."
category: "Architecture SSOTs"
topic: "populi-mesh"
domain: "mesh"
status: "research"
authorship: "llm-generated"
authorship_model: "Gemini"
training_eligible: true
training_rationale: "Ground-truth audit of the Vox Axis Mesh GUI before v12.9 3-column live wiring."
---

# Vox Mesh GUI Reality-vs.-Paper-UI Audit (2026)

<!-- kb:summary -->
This document records the 2026-12-27 ground-truth audit of the Vox Axis Mesh and Populi GUI (`MeshView.tsx`, `PopuliTopologyView.tsx`, `usePopuliTopologyData.ts`), its host Tauri command module (`crates/vox-gui/src/commands/mesh.rs`), and backing MCP/transport endpoints (`vox-orchestrator-mcp`, `vox-populi`, `vox-mesh-transport`). It separates live verified transport primitives from synthetic UI fallbacks, hardcoded latencies, empty scheduler stubs, split-brain trust-store bugs, and missing onboarding scripts. It establishes the conflict-free architecture for milestone `v12.9` without adding unauthorized crate edges to `vox-gui` or regressing Remote Axis availability.
<!-- /kb:summary -->

## Target Live Mesh GUI Architecture

```vox-diagram
graph {
    node AxisUI: "Vox Axis 3-Column Mesh Manager"
    node Transport: "voxTransport (Local IPC / Remote TLS)"
    node McpLayer: "vox-orchestrator-mcp (daemon-class tools)"
    node Populi: "vox-populi (Overrides, Tokens, Heartbeats)"
    node Orch: "Orchestrator (PityDispatcher Queue)"
    node IrohDir: "vox-mesh-transport (Timed QUIC Probes)"
    node HostTrust: "commands/mesh.rs (host, settings-only)"
    AxisUI -> Transport
    Transport -> McpLayer
    McpLayer -> Populi
    McpLayer -> Orch
    McpLayer -> IrohDir
    Transport -> HostTrust
}
```

## Live vs. Mock Matrix

| Subsystem | Classification | Primary Finding |
|---|---|---|
| `MeshView.tsx` / `PopuliTopologyView.tsx` | `WIRED_BUT_FRAGILE` | Shared stacked view; lacks 3-column onboarding, filters, and compact mode. |
| `usePopuliTopologyData.ts` | `MOCK_OR_SYNTHETIC` | Uses `synthesizeFallbackComputeNodes` and local `trustOverrides`. |
| `placement.rs` RTT & TFLOPS | `MOCK_OR_SYNTHETIC` | Hardcodes `rtt_ms = 0 / 12 / 18`; no TFLOPS/disk/loss fields exist. |
| `vox_mesh_nodes` / `directory.rs` | `WIRED_BUT_FRAGILE` | Drops `gpu_vram_total_mb`, `accelerator_free_mb`, `engines`, `inference`, and RTT timing. |
| `vox_scheduler_queue_status` | `MOCK_OR_SYNTHETIC` | Returns hardcoded `items: Vec::new()`; `PityDispatcher` has no runtime owner. |
| Node lifecycle (`Pause`/`Drain`/`Remove`) | `MISSING` | No `paused` state, no disk override persistence, no `admin_pause` client method. |
| `commands/mesh.rs` & `SettingsView.tsx` | `WIRED_BUT_FRAGILE` | Base64 key written into `endpoint_id`, empty `addrs: []`, `VOX_HOME` ignored by `TrustedNodeRegistry`. |
| Onboarding (`vox.network/mesh/install.sh`) | `MISSING` | Dead domain; canonical `https://voxlang.org/voxup` ignores `--token` and omits `vox-ml-cli --features populi`. |
| `vox-mesh-transport` & PR #933 | `VERIFIED_LIVE` | Fixed port `41920`, `mesh exec`, bidirectional Mac ↔ Windows QUIC verified live. |

See [`.planning/mesh-gui/MESH_GUI_REALITY_AUDIT.md`](../../../.planning/mesh-gui/MESH_GUI_REALITY_AUDIT.md) for the full line-level matrix.
