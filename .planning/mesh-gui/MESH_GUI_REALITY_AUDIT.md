# Vox Mesh GUI Reality vs. Paper-UI Audit

**Audit Date:** 2026-12-27
**Milestone:** `v12.9` (`--ws vox-mesh-gui-live-cv-v129`, Phase 730 / Wave 0)
**Concept Art Reference:** `/Users/brbrainerd/.gemini/antigravity/brain/a5014f13-28cb-4a0e-b8f2-ecbe9cdb9b4a/.user_uploaded/media_1798378815155_22bfd48d.jpg` (`957cc0af-2559-58a6-a1c6-b761785c6ae4.jpg`)
**Canonical Docs Mirror:** [`docs/src/architecture/mesh-gui-reality-audit-2026.md`](../../docs/src/architecture/mesh-gui-reality-audit-2026.md)

## Classification Matrix

| Layer / Surface | Component | Classification | Ground-Truth Evidence |
|---|---|---|---|
| **UI Layout** | `MeshView.tsx` / `PopuliTopologyView.tsx` | `WIRED_BUT_FRAGILE` | Both `mesh` and `populi` share `PopuliTopologyView.tsx` in a stacked layout (not the 3-column concept layout). |
| **UI Data** | `usePopuliTopologyData.ts` (`synthesizeFallbackComputeNodes`) | `MOCK_OR_SYNTHETIC` | Fabricates fallback compute cards when `concilium_placement` returns `null`; keeps local-only `trustOverrides`. |
| **Latency & Capacity** | `placement.rs:193,225,244` (`rtt_ms`) & TFLOPS | `MOCK_OR_SYNTHETIC` | Hardcodes `rtt_ms = 0 / 12 / 18`; zero TFLOPS/disk/loss fields exist in `NodeRecord` or `JobResponse::Probed`. |
| **Probe RPC** | `directory.rs:51-67` & `populi_tools.rs:124` | `WIRED_BUT_FRAGILE` | `directory()` discards `engines`/`inference` and never times `ask_one(Probe)`; `vox_mesh_nodes` drops GPU/VRAM fields and ignores `_args`. |
| **Pity Queue** | `project_jj_scheduler_tools.rs:156-164` | `MOCK_OR_SYNTHETIC` | `vox_scheduler_queue_status` returns hardcoded `items: Vec::new()`; `PityDispatcher` has 0 runtime owners. |
| **Lifecycle** | `NodeRecord` / `nodes.rs` / `a2a.rs` / `http_client.rs` | `MISSING` | Has `maintenance` + `quarantined` only (no `paused`), RAM-only (no disk override persistence), `leave_node` re-added on heartbeat, no `admin_pause` HTTP client method. |
| **Host Trust Store** | `crates/vox-gui/src/commands/mesh.rs` & `SettingsView.tsx` | `WIRED_BUT_FRAGILE` | `SettingsView.tsx:239` passes Base64 `ed25519_pub_key_b64` into `pubkey_hex`; `sync_mesh_trust_add` writes raw Base64 with empty `addrs: []`; `TrustedNodeRegistry::new()` ignores `VOX_HOME`. |
| **Onboarding** | `https://vox.network/mesh/install.sh` & `--token` | `MISSING` | Domain `vox.network` does not exist; canonical installer is `https://voxlang.org/voxup` (ignores `--token`, installs `default` tier without `vox-ml-cli --features populi`). |
| **Discovery** | `iroh-mdns` & `tailscale status --json` | `WIRED_BUT_FRAGILE` | mDNS does not announce on macOS/Windows; `tailscale status --json` has no timeout, fails macOS GUI `PATH`, and returns tailnet IPs without `EndpointId`. |
| **Dual Transport** | `command-backends.v1.yaml` (`mesh: host, [settings]`) | `VERIFIED_LIVE` | Keeps `mesh` surface `available: true` in Remote Axis (`axis-remote.spec.ts`, `remote-gate-mesh-console.json`). |
| **Live Transport** | `vox-mesh-transport` + `vox-ml-cli` (PR #933) | `VERIFIED_LIVE` | Fixed port `41920`, `mesh exec`, bidirectional `verify-live`, dead-peer drop `1 → 0`, live Mac → Windows `mesh-exec-ok`. |

## Baseline Findings Summary

- **Required live RPC contracts (`vox-orchestrator-mcp`):** `vox_mesh_nodes` (enriched telemetry + `node_id` filter), `vox_mesh_mint_token` / `vox_mesh_revoke_token` (BLAKE3 digests via `vox-crypto`), `vox_mesh_discover_peers` (1.5s bounded Tailscale probe), `vox_mesh_node_lifecycle` (`pause`/`resume`/`drain`/`remove` with self-node guard), and live `vox_scheduler_queue_status`.
- **Zero new crate edges on `vox-gui`:** All new mesh capabilities route through `daemon`-class MCP tools so `crate-edges.allow.v1.json` and Remote Axis `mesh` availability remain intact.
