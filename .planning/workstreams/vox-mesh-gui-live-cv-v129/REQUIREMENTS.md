# Requirements — Milestone `v12.9` (DDD-Reconciled)

**Milestone:** Vox Mesh GUI: End-to-End Live Node Management, Multi-Phase CV Flywheel & 1-Click Computer Addition
**Workstream:** `vox-mesh-gui-live-cv-v129`
**Concept Art Reference:** `/Users/brbrainerd/.gemini/antigravity/brain/a5014f13-28cb-4a0e-b8f2-ecbe9cdb9b4a/.user_uploaded/media_1798378815155_22bfd48d.jpg` (`957cc0af-2559-58a6-a1c6-b761785c6ae4.jpg`)
**DDD Audit:** [`DOUBT-AUDIT.md`](DOUBT-AUDIT.md)

## 1. Ground-Truth Reality Audit (`AUDIT-01..03`)

- **`AUDIT-01`:** Produce `.planning/mesh-gui/MESH_GUI_REALITY_AUDIT.md` and `docs/src/architecture/mesh-gui-reality-audit-2026.md` (YAML frontmatter + `kb:summary` + `vox-diagram` validated via `vox --json diagram check`) classifying every Mesh/Populi UI panel, Tauri command, MCP tool, and transport handler.
- **`AUDIT-02`:** Record all mock/fallback/hardcoded paths (`synthesizeFallbackComputeNodes`, local `trustOverrides`, `placement.rs` `0/12/18ms`, empty `vox_scheduler_queue_status`, Base64/`addrs: []` bug in `commands/mesh.rs`, non-existent `vox.network/mesh/install.sh`).
- **`AUDIT-03`:** Capture baseline Playwright screenshots at `1440×900`, `1280×800`, and `900×600` (without modifying `e2e/review/states.ts`) into `<Artifact Directory Path>/cv-flywheel/`.

## 2. Low-Friction Onboarding & Auto-Discovery (`ONBOARD-01..04`)

- **`ONBOARD-01`:** Mint/revoke time-bounded, single-use `vox_msh_*` enrollment token metadata in `vox-populi` stored strictly as **BLAKE3 digests** (`vox_crypto::secure_hash`), paired with `EndpointTicket`s (`vox mesh join`) without breaking `PROTO = 3`.
- **`ONBOARD-02`:** Render copyable 2-step bootstrap commands using canonical **`https://voxlang.org/voxup`** / **`https://voxlang.org/voxup.ps1`** (+ explicit `vox-ml-cli --features populi` note and CI-validated `vox mesh join <ticket> --yes --label <host>`), with OS package buttons honestly noting `aarch64 Linux` pending prebuilt release (zero `<pre>` tags, zero invented `--token` flags).
- **`ONBOARD-03`:** Probe Tailscale/LAN peers in `vox-orchestrator-mcp` (`daemon`-class tool) with `1.5s` `tokio::time::timeout`, `quiet_tokio_command`, and `// vox-arch-check: allow abs-path` on macOS/Windows paths, surfacing untrusted tailnet hits honestly as `Needs Ticket`.
- **`ONBOARD-04`:** Fix `crates/vox-gui/src/commands/mesh.rs` (`class: host, surfaces: [settings]`) to reject Base64 keys, preserve `addrs`, and use `dot_vox_user_dir()` (`VOX_HOME`-safe), keeping Remote Axis `mesh` surface `available: true`.

## 3. Vox Axis 3-Column UI & Concept Art Alignment (`UI-01..05`)

- **`UI-01`:** Refactor `PopuliTopologyView.tsx` into a `@container/surface` 3-column workbench (`1 col` → `2 col` → `3 col @5xl/surface`): Column 1 curved SVG `MeshTopologyMatrixCard` (`data-cv-chart="true"`, `<rect fill="var(--color-bg-surface)">`, never `<canvas>`), Column 2 `MeshConnectComputerCard`, Column 3 `MeshNodeStatusQueuePanel` + `PitySchedulerTelemetryStrip`. Preserve all existing tested headings (`'Agent Mesh'` / `'Compute Nodes & Mesh'`), `data-testid`s, lock matrix, gossip cadence slider, and dispatch controls.
- **`UI-02`:** Render compact `MeshTopKpiStrip` (`VRAM Free / Total`, `Nodes Online`, `Avg Latency`, `Routing Mode`, `Jobs Active`) backed exclusively by live telemetry (`—` when unavailable; never fabricated TFLOPS or `"Clutch"` terminology).
- **`UI-03`:** Strictly enforce Vox Axis CSS tokens across **light `arcane`** and **dark `void`** themes (zero raw hexes, `vox/ui/theme-contract-drift`, zero emojis/dingbats, `<VoxSelect>`/`<Slider>`, `>= 11px` fonts, `.vox-marble-tablet`, no `data-roman-*` bloat).
- **`UI-04`:** Progressive disclosure via non-nested portal `WhatWhyTooltip` triggers (`axe` `nested-interactive` clean), zero text clipping, `outerOverflowPx: 0`, `headerChromeHeightPx <= 56`.
- **`UI-05`:** Clean modular components with `pnpm --dir crates/vox-gui/ui typecheck` and targeted `vitest related` green (including repo-wide UI guards).

## 4. Real-Time Telemetry & Lifecycle Control Plane (`LIVE-01..05`)

- **`LIVE-01`:** Time real `ask_one(Probe)` RTT via `Instant::now()` in `vox-mesh-transport::directory` (retaining `engines` & `inference`), remove hardcoded `0/12/18ms` in `placement.rs`, and refresh live state on `listenAgentEvents`/`listenOrchStatus` + explicit refresh (zero blind 5s polls; honest Remote Axis handling).
- **`LIVE-02`:** Serialize full `gpu_model_name`, `gpu_vram_total_mb`, `accelerator_free_mb`, `cpu_usage_pct`, `memory_free_bytes`, `loaded_llm_models`, `paused`, `maintenance`, `quarantined`, `pool`, and `rtt_ms` in `vox_mesh_nodes`, respecting `node_id` filtering.
- **`LIVE-03`:** Instantiate/own `PityDispatcher` inside `Orchestrator`, wire `vox_scheduler_queue_status` to live snapshots (`agent_source`, `foreground_share_pct`, `active_local_model`), and run a `1s` wall-clock elapsed ticker in UI only when queued entries are non-empty.
- **`LIVE-04`:** Add distinct `NodeRecord.paused: Option<bool>` + disk write-through override persistence (surviving heartbeats and restarts, honoring `VOX_HOME`), wire `mesh_node_lifecycle` (`pause`/`resume`/`drain`/`remove`) via `vox-orchestrator-mcp` + `catalog.v1.yaml` atomic generator sync, with **self-node guard** blocking mutations on the local Orchestrator host.
- **`LIVE-05`:** Remove `synthesizeFallbackComputeNodes` fabrication and local-only `trustOverrides`; render explicit `Offline` / `Unprobed` / `—` states.

## 5. Scalable Ergonomics & Pre-Flight Health (`SCALE-01..03`)

- **`SCALE-01`:** `MeshPoolFilterBar` with search + `<VoxSelect>` filters by pool (`All`, `Local`, `LAN`, `Tailscale`, `Cloud`), GPU availability, and status (`Active`, `Paused`, `Draining`, `Offline`).
- **`SCALE-02`:** Toggle between Detailed Telemetry Cards and Compact Cluster Overview for `10+` machines.
- **`SCALE-03`:** Surface pre-flight health warning flags for version skew, stale heartbeats, elevated RTT, and disk/loss when actually probed (`—` when unprobed).

## 6. Multi-Phase CV Flywheel & Chaos Gate (`CV-01..04`)

- **`CV-01` (Phase A):** `crates/vox-gui/ui/e2e/mesh-manager-cv-flywheel.spec.ts` across `1440×900`, `1280×800`, `900×600`, `768×1024` in both `arcane` (light) and `void` (dark) with `axeViolations: 0`, `outerOverflowPx: 0`, `clippedInteractiveCount: 0`, `<pre>` count `=== 0`.
- **`CV-02` (Phase B):** Dynamic captures for token mint/copy, auto-discovered peer toast + `[+ Add Node]`, active vs paused vs draining cards, and live Pity-Timer aging.
- **`CV-03` (Phase C):** Simulated node disconnect, RTT spike (`>250ms`), and Cloud/OpenRouter burst fallback showing honest degraded/re-routing states with zero fake green badges.
- **`CV-04` (Evidence & Parity Gate):** Save scratch screenshots under `<Artifact Directory Path>/cv-flywheel/` (never commit PNGs under `cv-all-pages/`), regenerate `tour-manifest.v1.json` via `vox ci gui-tour-parity --write-fingerprint`, and pass `axis-remote.spec.ts`, `live-controls-v74.spec.ts`, `gui-surface-coverage --check`, `gui-cli-claims`, `secret-env-guard`, and `crate-edges`.
