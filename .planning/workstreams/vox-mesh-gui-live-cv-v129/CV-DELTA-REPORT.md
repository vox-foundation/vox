# Milestone `v12.9` — Visual Delta & Verification Report

**Date:** 2026-12-27
**Workstream:** `vox-mesh-gui-live-cv-v129` (Phases `730–734`)
**Concept Art:** `/Users/brbrainerd/.gemini/antigravity/brain/a5014f13-28cb-4a0e-b8f2-ecbe9cdb9b4a/.user_uploaded/media_1798378815155_22bfd48d.jpg`
**UI Review:** [`phases/734-multi-phase-cv-flywheel-and-chaos-gate/734-UI-REVIEW.md`](phases/734-multi-phase-cv-flywheel-and-chaos-gate/734-UI-REVIEW.md) (**23/24**, 0 Blockers)
**DDD + Codex Audit:** [`DOUBT-AUDIT.md`](DOUBT-AUDIT.md) (`CRIT-01..09` + `CODEX-01..04` all reconciled)

## Before vs. After Visual Delta

| Dimension | Wave 0 Baseline (`baseline-*.png`) | Final `v12.9` (`v2-phase*.png`) |
|---|---|---|
| **Primary Layout** | Stacked 4-card grid with orphan 4th card leaving 2/3 dead whitespace | Compact dismissible 3-zone `Connect a Computer` banner + **12-col (`8/4`)** wide organic topology & tight high-density status queue |
| **Mesh Topology** | Narrow bottom ring buried below the fold with static lines | Wide organic Bezier graph with orbital arcs, `LOCAL`/`LAN`/`TAILSCALE`/`CLOUD` lanes, inline VRAM bars, `<animateMotion>` packet-bit pulses, zero-click **hover/focus telemetry HUD**, **`Send Test Bits`**, and **`Broadcast Pulse`** |
| **Telemetry Honesty** | Hardcoded `12ms RTT`, no `VRAM`/`CPU`/`RAM`/`Disk`/`Loss` fields, empty `PityScheduler` stub | Real `Instant::now()` RTT timing in `directory.rs`, `Option<u64>` honest `—` in `placement.rs`, full `NodeRecord` telemetry + live `PityDispatcher` snapshot + 1s UI ticker |
| **Onboarding & Settings** | Zero onboarding UI, broken Base64/`addrs: []` trust writes in `commands/mesh.rs` | Canonical `https://voxlang.org/voxup` / `voxup.ps1`, BLAKE3-hashed revocable enrollment tokens (`vox-crypto`), Tailscale/LAN auto-discovery (`Needs Ticket`), **Hide** (session) + **Don't show again** (persistent) reset inside **`Settings → Onboarding`** |
| **Node Lifecycle & Safety** | No `paused` state, RAM-only mutations, no self-node guard | Distinct `NodeRecord.paused`, persisted `NodeOverrideStore` surviving heartbeats/restarts, `PopuliHttpClient::admin_pause`, self-node guard disabling `Pause`/`Drain`/`Remove` on local host |
| **Themes & Guards** | Unaudited for `arcane`+`void` parity | Zero raw hexes, zero `<pre>` tags, zero emojis/dingbats, zero `"Clutch"` labels, `axeViolations: 0` (critical/serious), `outerOverflowPx <= 1` across `1440×900`, `1280×800`, `900×600`, `768×1024` |

## Screenshot Manifest (`/Users/brbrainerd/.gemini/antigravity/brain/a5014f13-28cb-4a0e-b8f2-ecbe9cdb9b4a/cv-flywheel/`)

- **Baseline:** `baseline-1440x900.png`, `baseline-1280x800.png`, `baseline-900x600.png`
- **Phase A (Dual-Theme):** `v2-phaseA-arcane-1440x900.png`, `v2-phaseA-void-1440x900.png`, `v2-phaseA-void-1280x800.png`, `v2-phaseA-void-768x1024.png` (plus `arcane` equivalents)
- **Phase B (Interactions):** `v2-phaseB-topology-bits.png`, `v2-phaseB-banner-hidden-wide.png`, `v2-phaseB-settings-onboarding.png`, `v2-phaseB-compact-10plus.png`
- **Phase C (Chaos):** `v2-phaseC-chaos-offline-fallback.png`

## Verification Summary (Raw Counts)

- **Wave 1A (`Neon`):** `vox-mesh-transport --lib directory` **`6/6`**, `vox-populi-types` **`5/5`**, `vox-populi --features transport --lib` **`79/79`**
- **Wave 1B (`Neon`):** `vox-orchestrator --lib pity_dispatcher` **`5/5`**, `orchestrator_pity_scheduler_snapshot` **`1/1`**
- **Wave 1C (`Helium` + closure):** `SettingsView.tsx` related Vitest **`5/5` files (`72/72`)**, `vox-gui --bin vox-gui commands::mesh` **`6/6` passed (`0 failed`)**; `vox-gui --bin vox-gui remote::manifest` **`6/8` passed** (`mesh` surface `available: true`; 2 unrelated pre-existing WIP failures: `predict` missing from `REMOTE_ROUTED_DAEMON_MODULES` and `coderabbit`/`mercatus` fixture mismatch)
- **Wave 2 (`Neon`):** `populi_tools` **`6/6`**, `project_jj_scheduler_tools` **`6/6`**, `input_schemas` **`15/15`**, `operations-sync` & `capability-sync` **`exit 0`**
- **Waves 3 + 4A + U1/U2/U3 + Compact zero-scroll polish:** `pnpm --dir crates/vox-gui/ui typecheck` **`exit 0`**, **11-file Mesh GUI Vitest suite `11/11` files (`49/49` tests)** (`MeshNodeStatusQueuePanel.test.tsx` re-verified **`4/4`**, `122ms` after 3-column compact table fix)
- **Wave 4B Playwright & CI Gates:**
  - `e2e/mesh-manager-cv-flywheel.spec.ts` (Phases A, B1, B2, B3, C): **`5/5` passed** (`B2` re-verified `3.9s`; `B3` re-verified **`1/1` (`4.8s`)** with `compactOverflow <= 1` assertion and updated `v2-phaseB-compact-10plus.png`)
  - `e2e/axis-remote.spec.ts`: **`6/6` passed** (`11.4s`)
  - `e2e/review/live-controls-v74.spec.ts -g PopuliMeshBentoView`: **`1/1` passed** (`6.3s`)
  - `vox ci secret-env-guard`: **`OK`**
  - `vox ci crate-edges`: **`OK (677 live in-tree edges within baseline)`**
  - `vox ci gui-cli-claims`: **0 findings in `Populi/` or `Mesh/`** (1 pre-existing finding in `RepositoryProbeGrid.tsx:100`)
  - Static UI guards (`ipcBoundaries`, `noRawNativeControlsGuard`, `toastBodyGuard`, `zeroEmojiAndDingbat`): **0 findings in any `Populi/`, `Mesh/`, or `Onboarding/` file**
- **Known prebuilt `vox` binary lags:** `capability-index --write` and `gui-tour-parity --write-fingerprint` exited `1` because `/Users/brbrainerd/.cargo/bin/vox` (`fc663c7b3`) precedes schema updates in `two-way-parity-ratchet.v1.json` and `tour-manifest.v1.json`. Refresh `vox` from source before running those two CI generators.

## Post-Review Update — Streamlined Admin UX & Security Hardening (`CR-734-01..15`)

- Re-verified `v2-phaseA-void-1440x900.png`, `v2-phaseA-arcane-1440x900.png`, and `v2-phaseB-compact-10plus.png` after adding optional peer label, `Copy 1-Step Setup`, stacked `Quick Pair`, `Quarantine`/`Unquarantine`, 2-step `Remove` confirm, HUD quick actions, and `Pause Remote`/`Resume Remote` batch actions — zero clipping, crisp light/dark parity.
- **Post-fix automated gates:** `vox-crypto` `random_bytes_32` **`1/1`**, `vox-populi --features transport --lib` **`82/82`**, `vox-populi --features transport --test openapi_paths` **`6/6`**, `vox-identity --lib` **`45/45`**, `vox-orchestrator-mcp --lib populi_tools` **`7/7`**, `tsc --noEmit` **`exit 0`**, 6-file Mesh Vitest **`29/29`**, `SettingsView.test.tsx` **`16/16`**, Playwright (`mesh-manager-cv-flywheel.spec.ts` + `axis-remote.spec.ts`) **`11/11`**, `secret-env-guard OK`, `crate-edges OK (677 live in-tree edges within baseline)`.
- **Artifacts:** [`734-REVIEW.md`](phases/734-multi-phase-cv-flywheel-and-chaos-gate/734-REVIEW.md), [`734-REVIEW-FIX.md`](phases/734-multi-phase-cv-flywheel-and-chaos-gate/734-REVIEW-FIX.md), and [`734-SECURITY.md`](phases/734-multi-phase-cv-flywheel-and-chaos-gate/734-SECURITY.md) (`threats_open: 0`).
