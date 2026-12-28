# Phase 734 — 6-Pillar Retroactive UI Review (`/gsd-ui-review`)

**Date:** 2026-12-27
**Milestone:** `v12.9` (`--ws vox-mesh-gui-live-cv-v129`)
**Surfaces Audited:** `mesh` (`/#view=mesh`), `populi` (`/#view=populi`), `settings → Onboarding` (`/#view=settings`)
**Themes & Viewports Inspected:** `arcane` (light) + `void` (dark) across `1440×900`, `1280×800`, `900×600`, `768×1024`
**Screenshots:** `/Users/brbrainerd/.gemini/antigravity/brain/a5014f13-28cb-4a0e-b8f2-ecbe9cdb9b4a/cv-flywheel/` (git-safe, outside repo)

## Overall Score: **23 / 24** (0 Blockers, 1 pre-existing shell warning)

| Pillar | Score | Key Evidence & Justification |
|---|---|---|
| **Copywriting** | **4 / 4** | Zero retired `"Clutch"` labels (uses `"Routing Mode"`), honest canonical `https://voxlang.org/voxup` & `voxup.ps1` URLs, honest `aarch64 Linux prebuilt binaries are pending.`, explicit `Needs Ticket` labels on Tailscale/LAN discovery, zero typos (`compiletion` / stray `]` eliminated). |
| **Visuals** | **4 / 4** | Wide organic 8/12-column SVG `Mesh Topology` with bowed Bezier conduits, dashed orbital guides, animated `<animateMotion>` packet-bit pulses, inline VRAM utilization bars, docked hover HUD, crisp `Connect a Computer` 3-zone banner, and matching `void` dark + `arcane` light parity. |
| **Color** | **4 / 4** | Zero raw hex literals in new/edited components; semantic CSS variables (`bg-bg-surface`, `bg-bg-elevated`, `text-brass`, `text-success`, `text-warning`, `text-danger`) render cleanly in both `arcane` (light) and `void` (dark). Offline/degraded/paused states are unmistakably differentiated (`grey` / `amber` / `green`). |
| **Typography** | **4 / 4** | All new text meets `>= 11px` floor, monospace alignment on telemetry/commands, zero `<pre>` tags, zero emoji/dingbat glyphs (`lucide-react` only). Compact table now uses concise `Host` badge and 2-line stacked cells with zero awkward mid-word wraps (`v2-phaseB-compact-10plus.png`). |
| **Spacing** | **4 / 4** | Huge reduction in dead whitespace vs. baseline (`items-start`, compact 3-zone banner, `grid-cols-2` horizontal metric pills, `Hide` elevates topology immediately above the fold). Compact 3-column table (`Node | Status / Telemetry | Actions`) with icon-only `sr-only` action buttons fits cleanly inside the `4/12` column with **zero horizontal scroll** (`compactOverflow <= 1` asserted in Playwright Phase B3, visually verified in `v2-phaseB-compact-10plus.png`). |
| **Experience Design** | **3 / 4** | Every button verified live in Playwright Phase B1/B2/B3 (`Send Test Bits`, `Broadcast Pulse`, `Mint Token`, `Revoke`, `Copy Command`, `macOS / Linux` ↔ `Windows` tabs, `Refresh` discovery, `Add Node`, 3 OS installers, `Hide`, `Connect` header button, `Don't show again`, `Settings → Onboarding → Restore Mesh connect prompt`, `Pause`, `Drain`, `Detailed`/`Compact`, `GPU only`, search, self-node guard on `local-host`, live Pity-Timer aging). *Minor finding (`WARNING`):* `BreadcrumbBar` tabs clip slightly past `SUB-A` at `1440×900` when 3 gauge pills + `CONNECT` + `REFRESH` + `DOCK` share the top bar (pre-existing shell constraint). |

## Priority Follow-Up Polish (Non-Blocking)

1. **Pre-existing `BreadcrumbBar` tab overflow:** Consider hiding secondary `SOURCE` / `PENDING` pill text at `< 1600px` so `SUB-AGENTS` never clips beside `+ CONNECT`.
2. **Pre-existing `remote::manifest` WIP drift:** Unrelated workspace WIP (`predict` daemon module missing from `REMOTE_ROUTED_DAEMON_MODULES`; `coderabbit`/`mercatus` fixture mismatch) causes 2/8 failures in `remote::manifest::tests` (`mesh` itself is `available: true`).

## Addendum — Streamlined Node Admin UX & Review Fixes (`CR-734-01..15`)

- **Onboarding UX (`MeshConnectComputerCard.tsx`):** Added optional sanitized `Label (e.g. studio-mac)`, `Copy 1-Step Setup` button (fresh single-use token + shell-safe quoting via `formatSafeTicketArg`), and stacked 2-row `Quick Pair` form (`Ed25519` key + optional `IP:port` + `Trust Peer`) verified clean across `void` and `arcane` (`v2-phaseA-void-1440x900.png`, `v2-phaseA-arcane-1440x900.png`).
- **Node Lifecycle & Safety (`MeshNodeStatusQueuePanel.tsx`, `MeshTopologyMatrixCard.tsx`, `MeshPoolFilterBar.tsx`):** Added 2-step inline `Remove` confirmation (`Confirm Remove` / `Cancel`, 4s auto-cancel), `Quarantine`/`Unquarantine`, `Resume` from `draining`/`quarantined`, full labeled buttons + `Self-node guard` tooltip in detailed mode (`compact` remains icon-only 3-column zero-scroll), HUD quick actions (`preferredTargetNodeId`), `degraded`/`quarantined` status filters, and `Pause Remote`/`Resume Remote` batch actions.
- **Settings Token Hygiene (`SettingsView.tsx`):** Replaced remaining raw hexes in `MeshPeersSection` with semantic tokens (`bg-success`, `border-success/40 bg-success/10 text-success`, `border-warning/40 bg-warning/10 text-warning`) and forwarded `listen_addr` into `trust_mesh_node`.
- **Verification:** Re-verified `tsc --noEmit` (`exit 0`), 6-file Mesh Vitest (`29/29`), `SettingsView.test.tsx` (`16/16`), and Playwright `mesh-manager-cv-flywheel.spec.ts` + `axis-remote.spec.ts` (`11/11`, `19.4s`). All 15 `/gsd-code-review` findings fixed in [`734-REVIEW-FIX.md`](734-REVIEW-FIX.md); security gate passed in [`734-SECURITY.md`](734-SECURITY.md) (`threats_open: 0`).
