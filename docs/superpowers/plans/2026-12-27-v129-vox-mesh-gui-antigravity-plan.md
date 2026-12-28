# Milestone `v12.9` — Vox Mesh GUI & 1-Click Node Manager (Antigravity Execution Plan)

**Workstream:** `vox-mesh-gui-live-cv-v129` (Phases `730–734`)
**DDD Audit:** [`.planning/workstreams/vox-mesh-gui-live-cv-v129/DOUBT-AUDIT.md`](../../../.planning/workstreams/vox-mesh-gui-live-cv-v129/DOUBT-AUDIT.md)
**Concept Art:** `/Users/brbrainerd/.gemini/antigravity/brain/a5014f13-28cb-4a0e-b8f2-ecbe9cdb9b4a/.user_uploaded/media_1798378815155_22bfd48d.jpg` (`957cc0af-2559-58a6-a1c6-b761785c6ae4.jpg`)
**Execution Target:** Google Antigravity (`Carbon` planner/verifier + `Neon` / `Helium` parallel workers)
**Plan Rules:** Honors [`antigravity-handoff-and-skill-gaps-2026-06-18.md`](../../src/contributors/antigravity-handoff-and-skill-gaps-2026-06-18.md) and [`gemini-3-5-flash-antigravity-limitations-2026-06-18.md`](../../src/architecture/gemini-3-5-flash-antigravity-limitations-2026-06-18.md).

---

## 1. Model Routing & Safe Parallelism Protocol

| Model Tier | Role in `v12.9` | Waves Owned |
|---|---|---|
| **`Carbon`** | Reality audit, shared contract freeze, adversarial review gates, 3-Phase Playwright CV Flywheel, Before/After visual delta, final `gui-tour-parity` gate | **Wave 0**, **Wave 4B** |
| **`Neon`** | Backend Rust/MCP/contract implementation & atomic generator sync (`vox-populi-types`, `vox-populi`, `vox-orchestrator`, `vox-orchestrator-mcp`, `catalog.v1.yaml`) | **Wave 1A**, **Wave 1B**, **Wave 2**, **Wave 3A** |
| **`Helium`** | Frontend React/TypeScript modular columns, `mesh.rs` host bugfix, `PopuliTopologyView` integration & `.toString()`-safe E2E mocks | **Wave 1C**, **Wave 3B**, **Wave 3C**, **Wave 4A** |

### Safe Simultaneous-Edit Rules (Mandatory for Every Antigravity Turn)
1. **Batch reads first:** Issue all independent `read_file` and `rg` calls for a task in **one parallel turn**.
2. **Batch writes second:** Issue all independent `edit_file` / `write_file` calls for disjoint files in **one parallel turn**. For multiple edits in the same file, use a single `edit_file` call with `Edits: [...]`.
3. **Never two subagents on one file:** Every `[PARALLEL-SAFE]` task below has a verified-disjoint **Files** block. If an edit needs a file outside its block → **STOP** and hand back to `Carbon`.
4. **Build-broker isolation for parallel Rust tasks:** Every parallel Rust subagent MUST set `VOX_ISOLATED_TARGET=1` + unique `VOX_WORKSTREAM=<task-slug>` (e.g., `VOX_WORKSTREAM=v129-w1a`) and ALWAYS pass `--broker-run-timeout 900` (never wrap `cargo` in external wall-clock `timeout`). Never run `cargo test --workspace` or untargeted `vitest run` (`test-scope-hook.mjs` denies it).
5. **Two-strike circuit breaker:** If a task's verification fails **twice**, STOP immediately and report the raw error + hypothesis to `Carbon` — do not grind a third blind attempt.
6. **Hard repo invariants (non-negotiable):**
   - Zero new crate edges on `vox-gui` (`crate-edges.allow.v1.json` is USER-AUTHORIZED-ONLY).
   - Zero direct crypto crate imports (`blake3`, `sha2`, `ed25519-dalek`, etc.) — use `vox-crypto` only.
   - Zero raw hex literals in `.tsx`/`.css` (`vox/ui/theme-contract-drift`); support both **light `arcane`** and **dark `void`** themes.
   - Zero emojis/dingbats (`zeroEmojiAndDingbat.test.ts`), zero raw `<select>`/`<input type="range">` (`noRawNativeControlsGuard.test.ts`), zero `"Clutch"` strings in UI copy (`englishVocabulary.test.ts` — use `"Routing Mode"`).
   - Zero `archive/` or `docs/src/archive/` reads.
   - One terminal command per `run_command` call (no `&&`, `;`, `|` chaining per `GEMINI.md`).

---

## 2. Wave Execution Graph

```text
Wave 0 [SEQUENTIAL]  Carbon  ── Audit + Baseline 3-VP Captures + Shared TS/Rust Contract Freeze
         │
         ├── Wave 1A [PARALLEL-SAFE] Neon   (vox-mesh-transport + vox-populi-types + vox-populi)
         ├── Wave 1B [PARALLEL-SAFE] Neon   (vox-orchestrator PityDispatcher runtime wiring)
         └── Wave 1C [PARALLEL-SAFE] Helium (vox-gui/src/commands/mesh.rs host bugfixes ONLY)
         │
Wave 2 [SEQUENTIAL]  Neon    ── vox-orchestrator-mcp + catalog.v1.yaml + operations-sync + meshManagerRpc.ts
         │
         ├── Wave 3A [PARALLEL-SAFE] Neon   (Column 1: MeshTopologyMatrixCard.tsx + MeshTopKpiStrip.tsx)
         ├── Wave 3B [PARALLEL-SAFE] Helium (Column 2: MeshConnectComputerCard.tsx)
         └── Wave 3C [PARALLEL-SAFE] Helium (Column 3: MeshNodeStatusQueuePanel.tsx + MeshPoolFilterBar.tsx)
         │
Wave 4A [SEQUENTIAL] Helium  ── PopuliTopologyView.tsx + usePopuliTopologyData.ts + tauriMock* + Unit Tests
         │
Wave 4B [SEQUENTIAL] Carbon  ── 3-Phase Playwright CV Flywheel + Chaos Gate + gui-tour-parity + Docs Sync
```

---

## Wave 0 — Audit, Baseline Captures & Contract Freeze (`Carbon`, `[SEQUENTIAL]`)

### Task 0.1 — Ground-Truth Reality Audit & Baseline CV Captures
- **Owner:** `Carbon` · **Tag:** `[SEQUENTIAL]` · **Phase:** `730`
- **Files (create only):**
  - `.planning/mesh-gui/MESH_GUI_REALITY_AUDIT.md`
  - `docs/src/architecture/mesh-gui-reality-audit-2026.md` (YAML frontmatter + 40–120 word `<!-- kb:summary -->`, `vox-diagram` fence only)
  - Scratch screenshots in `<Artifact Directory Path>/cv-flywheel/baseline-{1440,1280,900}.png` (never commit under `cv-all-pages/`)
- **DDD Hypothesis:** Existing `PopuliTopologyView` shows synthetic nodes, hardcoded `0/12/18ms` latency, empty `PitySchedulerTelemetryStrip`, and empty-`addrs` trust writes — baseline captures must document this honestly before any UI edits.
- **Verify-Before-Use:**
  - Read `crates/vox-gui/ui/src/components/surfaces/Populi/PopuliTopologyView.tsx` and `usePopuliTopologyData.ts`.
  - Capture baseline screenshots via Playwright on Vite dev server (`http://localhost:1420` with existing mock chain) at `1440x900`, `1280x800`, and `900x600`.
- **Gate:**
  - `vox --json diagram check <extracted-diagram.vxdg>` returns `valid: true`, `0` diagnostics.
  - All 3 baseline PNGs inspected and saved under `<Artifact Directory Path>/cv-flywheel/`.

---

## Wave 1 — Parallel Rust Leaf-Crate Foundations (`Neon` & `Helium`, `[PARALLEL-SAFE]`)

> Dispatch `1A`, `1B`, and `1C` simultaneously with **distinct** `VOX_WORKSTREAM` target dirs so `vox-cargo-shim` does not serialize them. Zero file overlap across all three tasks.

### Task 1A — Transport RTT Timing, `NodeRecord.paused`, Persistent Overrides & Enrollment Token Store
- **Owner:** `Neon` · **Tag:** `[PARALLEL-SAFE]` · **Phase:** `731` / `733`
- **Env:** `VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=v129-w1a`
- **Files:**
  - `crates/vox-mesh-transport/src/directory.rs` (add `rtt_ms: Option<u64>`, `engines: Vec<String>`, `inference: Option<MeshInferenceInventory>` to `PeerEntry`; time `ask_one(Probe)` with `Instant::now()`)
  - `crates/vox-populi-types/src/node_record.rs` (add `#[serde(default)] pub paused: Option<bool>`, `#[serde(default)] pub disk_free_mb: Option<u64>`, `#[serde(default)] pub packet_loss_pct: Option<f32>` — **reuse existing `pool_id`**, do NOT add duplicate `pool`!; add `pub fn is_paused(&self) -> bool` + `node_paused_or_maintenance_blocks_new_work` test)
  - `crates/vox-populi/src/lib.rs` (update `NodeRecord` struct literal at line ~265 for the 3 new `Option` fields)
  - `crates/vox-populi/src/transport/mod.rs` (add persistent `NodeOverrideStore` JSON write-through + `EnrollmentTokenStore` storing **BLAKE3 digests** via `vox_crypto::secure_hash` with TTL expiry, single-use consumption, and revocation — never raw plaintext tokens)
  - `crates/vox-populi/src/transport/handlers/nodes.rs` (explicitly handle `disk_free_mb`, `packet_loss_pct`, and `paused` in `merge_node_fields` line ~168 so `leave_node` / `paused` / `maintenance` are NOT overwritten or re-added on next heartbeat; persist overrides to disk honoring `VOX_HOME`)
  - `crates/vox-populi/src/transport/handlers/a2a.rs` (add `admin_pause` / resume distinct from `admin_maintenance` / `admin_quarantine`)
  - `crates/vox-populi/src/transport/router.rs` (mount `/v1/populi/admin/pause`)
  - `crates/vox-populi/src/transport/handlers/dispatch.rs` (skip `is_paused()` in `select_best_node`)
  - `crates/vox-populi/src/http_client.rs` (add `admin_pause(&self, node_id: &str, paused: bool)` matching existing `admin_maintenance` / `admin_quarantine` client methods at line ~588)
- **DDD Hypothesis:** *"Without persisted overrides and heartbeat merge guards, pausing/draining/removing a node vanishes on the next worker heartbeat or daemon restart."*
- **Verify-Before-Use:** `rg -n "admin_maintenance|leave_node|struct PeerEntry|struct NodeRecord" crates/vox-mesh-transport/src crates/vox-populi-types/src crates/vox-populi/src`
- **TDD Red → Green:** Write failing tests first for:
  1. `directory_records_nonzero_or_real_rtt_and_inference_fields` (`vox-mesh-transport`)
  2. `paused_node_distinct_from_maintenance_and_quarantined` (`vox-populi-types`)
  3. `enrollment_token_ttl_expiry_single_use_and_blake3_only_storage` (`vox-populi`)
  4. `heartbeat_does_not_overwrite_paused_or_readd_removed_node` (`vox-populi`)
- **Verification:**
  - `cargo test --broker-run-timeout 900 -p vox-mesh-transport --lib directory`
  - `cargo test --broker-run-timeout 900 -p vox-populi-types`
  - `cargo test --broker-run-timeout 900 -p vox-populi --features transport --lib`
  - `rustfmt --edition 2024 <each edited .rs file>`

### Task 1B — Wire Live `PityDispatcher` Snapshot into `Orchestrator`
- **Owner:** `Neon` · **Tag:** `[PARALLEL-SAFE]` · **Phase:** `733`
- **Env:** `VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=v129-w1b`
- **Files:**
  - `crates/vox-orchestrator/src/pity_dispatcher.rs` (add `snapshot_queue_status(&self, now_ms: u64) -> PityQueueSnapshot` returning real `policy`, `pending_count`, `items` with `agent_source`, `foreground_share_pct`, `active_local_model` — no fabricated placeholders)
  - `crates/vox-orchestrator/src/orchestrator/core/mod.rs` (own `parking_lot::RwLock<PityDispatcher>` on `Orchestrator` + `pub fn pity_scheduler_snapshot(&self, now_ms: u64)` projecting BOTH explicitly enqueued `PityDispatcher` entries AND any live queued `AgentTask`s across `AgentQueue`s via `PitySchedulePolicy` so real submitted tasks never read empty!)
- **DDD Hypothesis:** *"`vox_scheduler_queue_status` currently returns hardcoded `Vec::new()` because `PityDispatcher` has 0 runtime owners — live UI would permanently read 'idle' even under load."*
- **Verify-Before-Use:** `rg -n "struct PityDispatcher|struct Orchestrator\b" crates/vox-orchestrator/src/`
- **TDD Red → Green:** Write failing test `orchestrator_pity_scheduler_snapshot_reflects_enqueued_task_aging` proving `wait_ms` and `pity_bonus` advance monotonically between `t=0` and `t=15_000`.
- **Verification:**
  - `cargo test --broker-run-timeout 900 -p vox-orchestrator --lib pity_dispatcher`
  - `rustfmt --edition 2024 <each edited .rs file>`

### Task 1C — Fix `vox-gui` Host Trust-Store Keyspace, Base64, `addrs` & `VOX_HOME` Bugs
- **Owner:** `Helium` · **Tag:** `[PARALLEL-SAFE]` · **Phase:** `731`
- **Env:** `VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=v129-w1c`
- **Files:**
  - `crates/vox-gui/src/commands/mesh.rs` ONLY (keep `class: host, surfaces: [settings]` untouched — do NOT add any crate deps to `vox-gui/Cargo.toml` and do NOT touch `command-backends.v1.yaml`!)
  - `crates/vox-gui/ui/src/components/surfaces/Settings/SettingsView.tsx` (lines 235-250 ONLY: pass lowercase hex key instead of raw Base64 `ed25519_pub_key_b64` when available, else honest error/warning)
- **DDD Hypothesis:** *"Settings → Mesh & Peers currently writes raw Base64 into `endpoint_id` with empty `addrs: []`, silently breaking `vox-mesh-transport::directory()` (`parse::<EndpointId>()` fails and empty `addrs` are skipped)."*
- **Verify-Before-Use:** Read `crates/vox-gui/src/commands/mesh.rs` (lines 30-191) and `SettingsView.tsx` (lines 210-260).
- **TDD Red → Green:** Add unit tests in `mesh.rs`:
  1. `sync_mesh_trust_add_rejects_base64_and_preserves_hex_and_addrs`
  2. `sync_mesh_trust_uses_dot_vox_user_dir_respecting_vox_home`
- **Verification:**
  - `cargo test --broker-run-timeout 900 -p vox-gui --lib commands::mesh`
  - `rustfmt --edition 2024 crates/vox-gui/src/commands/mesh.rs`

---

## Wave 2 — Sequential MCP Bridge, Catalog Sync & RPC Client (`Neon`, `[SEQUENTIAL]`)

### Task 2.1 — Wire Real MCP Tools, Honest `placement.rs` RTT, Tailscale Discovery & `meshManagerRpc.ts`
- **Owner:** `Neon` · **Tag:** `[SEQUENTIAL]` · **Phase:** `731` / `733`
- **Files:**
  - `crates/vox-orchestrator-mcp/src/populi_tools.rs` (serialize `gpu_model_name`, `gpu_vram_total_mb`, `accelerator_free_mb`, `cpu_usage_pct`, `memory_free_bytes`, `disk_free_mb`, `packet_loss_pct`, `paused`, `maintenance`, `quarantined`, `loaded_llm_models`, `pool`, `rtt_ms` in `vox_mesh_nodes`; make `node_id` filter actually respected; add `mesh_mint_enrollment_token`, `mesh_revoke_enrollment_token`, `mesh_discover_peers` with **1.5s `tokio::time::timeout`** + `quiet_tokio_command` + `// vox-arch-check: allow abs-path` on macOS/Windows Tailscale paths + `needs_ticket: true` flag, and `mesh_node_lifecycle` supporting `pause`/`resume`/`drain`/`remove` with **self-node guard** rejecting mutating the local orchestrator host!)
  - `crates/vox-orchestrator-mcp/src/http_gateway/concilium_api/placement.rs` (replace hardcoded `rtt_ms = 12` / `18` with real `Option<u64>` from node record / `directory()`; never fabricate RTT or TFLOPS!)
  - `crates/vox-orchestrator-mcp/src/project_jj_scheduler_tools.rs` (replace empty `Vec::new()` stub in `scheduler_queue_status` with live `state.orchestrator.pity_scheduler_snapshot(now_ms)` returning `active_local_model`, `foreground_share_pct`, `agent_source`)
  - `crates/vox-orchestrator-mcp/src/dispatch.rs` (register literal match arms for new MCP tools)
  - `crates/vox-orchestrator-mcp/src/input_schemas.rs` (register JSON schemas for new MCP tools)
  - `contracts/operations/catalog.v1.yaml` (single targeted sorted-position edit adding `side_effect_class`, `mcp.exposure`, `mcp.requires`, `owner_crate` for each new tool — NEVER rewrite/re-sort the file!)
  - `contracts/mcp/http-read-role-governance.yaml` (if any new tool sets `http_read_role_eligible: true`)
  - Regenerate derived artifacts by running: `vox ci operations-sync --target all --write`, `vox ci capability-sync --write`, `vox ci capability-index --write`
  - `crates/vox-gui/ui/src/transport/meshManagerRpc.ts` (new typed RPC module `<= 250` lines, zero silent `catch` blocks, zero direct `@tauri-apps/api/*` imports — calls `voxTransport.invokeMcpTool(...)` only!)
- **DDD Hypothesis:** *"Calling `pause`/`drain`/`remove` on the local Orchestrator host bricks local execution; un-timed `tailscale status --json` hangs the daemon for 30s; omitting any generator leaves `ssot-drift` red."*
- **TDD Red → Green:** Test self-node lifecycle rejection, 1.5s Tailscale timeout graceful fallback (`needs_ticket: true`), non-hardcoded `rtt_ms: None` in `placement.rs`, and live `scheduler_queue_status` snapshot.
- **Verification:**
  - `cargo test --broker-run-timeout 900 -p vox-orchestrator-mcp --lib populi_tools`
  - `cargo test --broker-run-timeout 900 -p vox-orchestrator-mcp --lib scheduler_queue_status`
  - `pnpm --dir crates/vox-gui/ui typecheck`
  - `rustfmt --edition 2024 <each edited .rs file>`
  - `git diff --numstat -- contracts/` (confirm tens of lines, not thousands)

---

## Wave 3 — Parallel Modular 3-Column React Components (`Neon` & `Helium`, `[PARALLEL-SAFE]`)

> All 3 tasks create **brand-new disjoint files** under `crates/vox-gui/ui/src/components/surfaces/Populi/` — zero overlap with `PopuliTopologyView.tsx` or each other!
> Every component MUST: use CSS variables only (zero raw hexes), `lucide-react` icons only (zero emojis/dingbats), `>= 11px` font sizes, `.vox-marble-tablet` (no `data-roman-*` attributes), `"Routing Mode"` (never `"Clutch"`), `<VoxSelect>`/`<Slider>` (no raw native controls), portal `WhatWhyTooltip` (never nested inside `<button>`/`<g role="button">`), and `<div className="overflow-x-auto"><code>` with `break-all` (never `<pre>` so `PopuliMeshBentoView.test.tsx`'s `<pre>` count `=== 0` holds!).

### Task 3A — Top KPI Strip & Column 1: Curved SVG Live Matrix
- **Owner:** `Neon` · **Tag:** `[PARALLEL-SAFE]` · **Phase:** `732`
- **Files (create only):**
  - `crates/vox-gui/ui/src/components/surfaces/Populi/MeshTopKpiStrip.tsx` (+ `.test.tsx`)
  - `crates/vox-gui/ui/src/components/surfaces/Populi/MeshTopologyMatrixCard.tsx` (+ `.test.tsx`)
- **Contract:**
  - `MeshTopKpiStrip`: compact single-row KPIs (`VRAM Free / Total`, `Nodes Online`, `Avg Latency` showing `—` when `null`, `Routing Mode`, `Jobs Active`). Height compact to keep header chrome `<= 56px`.
  - `MeshTopologyMatrixCard`: **SVG** (never `<canvas>`) with `data-testid="populi-quic-topology-svg"`, `data-cv-chart="true"`, `data-testid="populi-topology-stage"`, first `<rect fill="var(--color-bg-surface)">`, curved Bezier routing paths (`Orchestrator` → local/LAN/Tailscale/Cloud nodes), live RTT & VRAM badges, active pulse animation respecting `prefers-reduced-motion`, clickable nodes preserving `data-testid="populi-topology-node-*"`, and sibling (non-nested) `WhatWhyTooltip`.
- **Verification:** `pnpm --dir crates/vox-gui/ui exec vitest run src/components/surfaces/Populi/MeshTopKpiStrip.test.tsx src/components/surfaces/Populi/MeshTopologyMatrixCard.test.tsx`

### Task 3B — Column 2: Connect New Computer & Auto-Discovery
- **Owner:** `Helium` · **Tag:** `[PARALLEL-SAFE]` · **Phase:** `732`
- **Files (create only):**
  - `crates/vox-gui/ui/src/components/surfaces/Populi/MeshConnectComputerCard.tsx` (+ `.test.tsx`)
- **Contract:**
  - 1-click enrollment token generator (`Mint Token` / `Revoke`) showing real expiry countdown and `vox_msh_*` badge.
  - Copyable 2-step bootstrap commands using **canonical** `https://voxlang.org/voxup` (macOS/Linux) and `https://voxlang.org/voxup.ps1` (Windows) + explicit `vox-ml-cli` (`--features populi`) note + real `vox mesh join <ticket> --yes --label <host>` (NO fake `vox.network` URL, NO invented `--token` flag that fails `gui-cli-claims`, NO `<pre>` tag!).
  - `Local Auto-Discovery` list displaying LAN/Tailscale peers with `Needs Ticket` vs `Ready` badge, 1-click `[+ Add Node]` authorization button, and toast trigger callback.
  - OS installer package buttons (`macOS (Apple Silicon)`, `Linux (x86_64)`, `Windows (x64)`) honestly noting `aarch64 Linux` pending prebuilt release (no stray bracket typos!).
- **Verification:** `pnpm --dir crates/vox-gui/ui exec vitest run src/components/surfaces/Populi/MeshConnectComputerCard.test.tsx`

### Task 3C — Column 3: Node Status, Lifecycle Controls, Pity-Timer Queue & Filters
- **Owner:** `Helium` · **Tag:** `[PARALLEL-SAFE]` · **Phase:** `732` / `733`
- **Files (create only):**
  - `crates/vox-gui/ui/src/components/surfaces/Populi/MeshPoolFilterBar.tsx` (+ `.test.tsx`)
  - `crates/vox-gui/ui/src/components/surfaces/Populi/MeshNodeStatusQueuePanel.tsx` (+ `.test.tsx`)
- **Contract:**
  - `MeshPoolFilterBar`: search box, `<VoxSelect>` pool/status/GPU filters (`All`, `Local`, `LAN`, `Tailscale`, `Cloud`; `Active`, `Paused`, `Draining`, `Offline`), and `Detailed` / `Compact (10+ nodes)` view toggle.
  - `MeshNodeStatusQueuePanel`: real CPU/RAM/VRAM/resident-model cards (showing `—` / `Unprobed` when absent), pre-flight health warning pills (version skew, stale heartbeat, low disk when reported), lifecycle controls (`Active`/`Resume`, `Pause`, `Drain`, `Remove`) **disabled with tooltip on the local Orchestrator host** (`self-node guard`), and embedded `<PitySchedulerTelemetryStrip />` with a `1s` wall-clock elapsed ticker active **only** when `entries.length > 0`.
- **Verification:** `pnpm --dir crates/vox-gui/ui exec vitest run src/components/surfaces/Populi/MeshPoolFilterBar.test.tsx src/components/surfaces/Populi/MeshNodeStatusQueuePanel.test.tsx`

---

## Wave 4A — Sequential Workbench Integration & E2E Mocks (`Helium`, `[SEQUENTIAL]`)

### Task 4A.1 — Wire 3-Column `PopuliTopologyView`, Delete Fake Fallbacks & Update Mocks
- **Owner:** `Helium` · **Tag:** `[SEQUENTIAL]` · **Phase:** `732` / `733`
- **Files:**
  - `crates/vox-gui/ui/src/components/surfaces/Populi/PopuliTopologyView.tsx`
  - `crates/vox-gui/ui/src/components/surfaces/Populi/usePopuliTopologyData.ts` (remove `synthesizeFallbackComputeNodes` fallback fabrication and local-only `trustOverrides` illusion; consume `meshManagerRpc.ts` + `fetchPitySchedulerStatus`; keep `listenAgentEvents`/`listenOrchStatus` refresh + honest empty/offline states)
  - `crates/vox-gui/ui/e2e/lib/tauriMock.ts` (wire `mesh_*`, `vox_scheduler_queue_status`, `list_trusted_nodes`, `trust_mesh_node`, `untrust_mesh_node`, `concilium_placement` inside `.toString()`-safe body — zero module-scope imports; catalog-valid model families only!)
  - `crates/vox-gui/ui/e2e/lib/tauriMockRich.ts`
  - `crates/vox-gui/ui/e2e/lib/tauriMockVariants.ts` (add new list/detail/error RPCs to `LIST_CMDS` / `DETAIL_CMDS` / `ERROR_CMDS`)
- **Contract Preservation Checklist (Must Pass Untouched):**
  - Headings: `'Agent Mesh'` (`entrySurface="mesh"`) / `'Compute Nodes & Mesh'` (`entrySurface="populi"`)
  - Test IDs: `populi-mesh-bento-view`, `data-peer-filter`, `populi-hybrid-compute-grid`, `populi-lock-matrix`, `populi-quic-topology-svg`, `populi-peer-inspector`, `populi-run-probe-btn`, `populi-snapshot-summary`, `populi-peer-row-*`, `populi-topology-node-*`, `populi-compute-node-*`, `docked-worker-pill-*`, `migrate-worker-btn-*`, `lock-contention-shield-*`
  - Accessible controls: `combobox` `'Target node (optional)'`, `textbox` `'Task kind (optional)'`, `role="slider"` `'Populi gossip heartbeat cadence'`, `<th scope="col">` table headers, `aria-label="Mesh nodes"` (`aria-live="polite"`), `<pre>` count `=== 0`
  - Responsive grid: `@container/surface` collapsing `1 col (<768)` → `2 col` → `3 col (@5xl/surface)` (never raw `lg:grid-cols-3`!)
- **Verification:**
  - `pnpm --dir crates/vox-gui/ui typecheck`
  - `pnpm --dir crates/vox-gui/ui exec vitest related src/components/surfaces/Populi/PopuliTopologyView.tsx src/components/surfaces/Mesh/MeshView.tsx src/components/surfaces/Populi/PopuliMeshBentoView.test.tsx src/components/surfaces/Populi/PopuliTopologyView.test.tsx src/components/surfaces/Mesh/MeshView.test.tsx e2e/lib/tauriMock.families.test.ts e2e/lib/tauriMockRich.test.ts src/__tests__/zeroEmojiAndDingbat.test.ts src/__tests__/noRawNativeControlsGuard.test.ts src/__tests__/ipcBoundaries.test.ts src/__tests__/noPaperFallbackGuard.test.ts src/__tests__/toastBodyGuard.test.ts --run`

---

## Wave 4B — 3-Phase CV Flywheel, Chaos Gate & Final Parity (`Carbon`, `[SEQUENTIAL]`)

### Task 4B.1 — Playwright Multi-Phase CV Flywheel & Chaos Fault Audit
- **Owner:** `Carbon` · **Tag:** `[SEQUENTIAL]` · **Phase:** `734`
- **Files (create/edit):**
  - `crates/vox-gui/ui/e2e/mesh-manager-cv-flywheel.spec.ts` (do **NOT** modify `e2e/review/states.ts`!)
  - `docs-astro/src/data/tour-manifest.v1.json` (generated by `vox ci gui-tour-parity --write-fingerprint` — NEVER hand-edit!)
  - `.planning/workstreams/vox-mesh-gui-live-cv-v129/CV-DELTA-REPORT.md`
  - Screenshots saved under `<Artifact Directory Path>/cv-flywheel/` (never commit PNGs outside `contracts/ci/evidence-asset-allowlist.v1.yaml`!)
- **3-Phase Audit Matrix:**
  - **Phase A (Layout & Multi-Theme):** `1440x900`, `1280x800`, `900x600`, `768x1024` across **`arcane` (light)** and **`void` (dark)** — assert `axeViolations: 0`, `outerOverflowPx: 0`, `clippedInteractiveCount: 0`, `headerChromeHeightPx <= 56`, `<pre>` count `=== 0`.
  - **Phase B (Dynamic Interactions):** Capture (1) mint & copy enrollment token toast, (2) auto-discovered Tailscale peer toast + `[+ Add Node]` approval, (3) heavy active node vs paused vs draining node, (4) live Pity-Timer wait aging advancing across ticks.
  - **Phase C (Chaos & Fault Invariants):** Inject node disconnect, RTT spike (`>250ms`), and Cloud/OpenRouter burst fallback — verify honest `Offline` / `Degraded` / `Cloud Burst` re-routing state, zero stuck spinners, zero fake green badges.
- **Final Gate Commands (sequential, one per call):**
  1. `timeout 300s pnpm --dir crates/vox-gui/ui exec playwright test e2e/mesh-manager-cv-flywheel.spec.ts`
  2. `timeout 300s pnpm --dir crates/vox-gui/ui exec playwright test e2e/axis-remote.spec.ts`
  3. `timeout 300s pnpm --dir crates/vox-gui/ui exec playwright test e2e/review/live-controls-v74.spec.ts`
  4. `vox ci gui-tour-parity --write-fingerprint`
  5. `vox ci gui-surface-coverage --check`
  6. `vox ci gui-cli-claims`
  7. `vox ci secret-env-guard`
  8. `vox ci crate-edges`
  9. `cargo test --broker-run-timeout 900 -p vox-gui --lib remote::manifest`
  10. `cargo test --broker-run-timeout 900 -p vox-gui --lib commands::mesh`
