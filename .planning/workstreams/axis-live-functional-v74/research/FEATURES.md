# Feature Landscape & Codebase Inventory — Milestone v7.4

**Domain:** Native Multi-Agent IDE & Orchestration Control Plane (`vox-gui` / Vox Axis — Tauri 2 + React 19.2.8 + Tailwind CSS v4.3.3)
**Researched:** 2026-11-13
**Confidence:** HIGH (grounded in exhaustive line-by-line inspection of `crates/vox-gui/ui/src/`, `crates/vox-gui/src/main.rs`, `crates/vox-gui/ui/e2e/review/`, and live `pnpm view` verification)

---

## Executive Summary

Vox Axis v7.3 achieved structural visual unification across its Romanesque Carrara-marble / gilded-brass design language (`RomanSurfaceHeader`, `DiegeticFxStage`, `cvFlywheel.ts`), yet live inspection of `crates/vox-gui/ui/src/` reveals **four concrete gaps** separating v7.3's visual shell from a genuinely functional, high-craft desktop control plane:

1. **Paper-Code Controls, Passive Gauges, Type-Cast RPC Bugs & Demo Fallbacks:**
   - **~65 `<RomanBrassGauge>` `<button>` elements** (`components/ui/RomanTooltip.tsx:324-331`) render across 25+ surfaces with zero `onClick` handlers, and **7 surfaces pass hardcoded magic ratios/strings** (`ModelsView.tsx:129-131`, `DiscoverySurface.tsx:68-72`, `SubAgentsView.tsx:116`, `CommandCardsView.tsx:120-124`, `Mercatus.tsx:80`, `MeshView.tsx:186`, `HarnessHealthView.tsx:94,121`).
   - **`HarnessRiverPanel.tsx`** contains **7 client-only/fake controls**: an unread `timeWindow` `<select>` (`:67,:374`), local-only `Verification Gate` (`:68,:395`), local-only `Sluice Gates I–IV` & `Flush Sluice Gate` (`:69-74,:437-495`), a hardcoded `'Compacted Context Reservoir (64% → 38% occupancy)'` fake receipt (`:507-516`), an infinite `+250 XP` local counter (`:517-527`), a broken `handleJump('operations')` route (`:245`), and hardcoded `<LudusSandbox energy={80} maxEnergy={100} />` (`:547`).
   - **`ImperiumInspector.tsx`** has **two broken RPC argument casts** on `vcsCheckpointCapture` (`:805-811`) and `vcsCheckpointRestore` (`:851-854`), a local-only `Approve` button in `PRAETORIVM` (`:679-688`), and an unhydrated `modelSlider` (`:67,:427`).
   - **`LudusSandbox.tsx`** has a client-only `Pin Context` (`:2767-2789`) that never calls `set_session_context_pins` and an infinite local `+50 XP · +8 Denarii` `Yield` counter (`:2832-2841`).
   - **`HudPanels.tsx`** dispatches **3 non-existent `viewKey`s** (`'vox-cost-analytics'` at `:98,:179`; `'vox-Ludus-view'` at `:116`; `'vox-operations-hub'` at `:214`).
   - **`ContextWindowMeter.tsx:62-66`** fabricates token slice splits (`0.18`, `0.32`, `0.28`) and fake KV cache hit percentages (`92% / 74% / 86%`).
   - **`SessionInteropModal.tsx:29-32,108` & `t3Wave3Rpc.ts`** retain hardcoded demo session IDs (`'claude-session-1'`, `'gsub_demo_1'`) and silent `catch {}` blocks that return fabricated Rust diffs, fake git OIDs, and `500 BU` battery balances even when `backendAvailable() === true`.

2. **50+ Files Still Rendering Raw Emojis & Unicode Dingbats:**
   - Playwright's `audits.ts:269-281` missed these because `coreEmojiRe` skipped `U+1F512` (`🔒`), explicitly exempted `[data-testid="urbs-imperium-inspector"]` (`:277`), scanned only `button, h1, h2, h3`, and ignored `U+2600..U+27BF` / `U+25A0..U+25FF` / `U+2190..U+21FF` plus `<canvas>` `fillText` calls (`worldRenderer.ts`, `hydraulicNetwork.ts`).

3. **28 Raw Native `<select>` Dropdowns & 5 Raw `<input type="range">` Sliders:**
   - Native OS dropdown chrome and browser range tracks clash visually with Carrara marble tablets and lack tactile feedback, keyboard search, and precision detents.

4. **High-Whitespace / Generic CRUD Layouts Across Secondary Surfaces:**
   - `populi` and `oratio` share a generic 2-card `<pre>` stdout dump (`CommandCardsView.tsx:168-249`) with hardcoded static banner strings; `Catalog` (`CommandCatalogForm.tsx:140-240`) uses a fixed `w-72` non-searchable list and a single `max-w-md` column leaving >50% dead right-hand whitespace; 8+ master-detail views lack `react-resizable-panels` splitters.

---

## Feature Landscape

### Table Stakes (Users Expect These)

Features users assume work in any production desktop IDE / agent control plane. Missing or faking these breaks operator trust immediately.

| Feature | Why Expected | Complexity | Existing Vox Axis Seam / Notes |
|---------|--------------|------------|-------------------------------|
| **100% Live Control-to-Backend Wiring (Zero Paper Code)** | Clicking "Compact Context", "Approve", "Pin Context", "Capture Checkpoint", or changing a time-window filter must mutate/query real Rust state and reflect actual results. | MEDIUM | Rust Tauri commands ALREADY exist in `crates/vox-gui/src/main.rs:190-445` (`set_session_context_pins`, `set_context_budget_strategy`, `vox_resolve_approval`, `record_gui_event`, `vcsCheckpointCapture`, `get_models_snapshot`). Most work is wiring UI handlers + fixing mismatched TypeScript args. |
| **Honest Backend Error Propagation (`t3Wave3Rpc.ts`)** | When Tauri/daemon is live (`backendAvailable() === true`) and an RPC fails, returning fake git OIDs (`a1b2c3d4...`) or `pub fn verified_by_1()` corrupts developer judgment. | LOW | Gate in-memory/synthetic stubs strictly behind `!backendAvailable()` (headless Playwright/Vitest preview mode); surface sanitized errors via `sanitizeErrorForToast` in real desktop sessions. |
| **Valid Surface Navigation Targets Everywhere** | Clicking any HUD gauge or "Jump to..." action must open a valid `SURFACE_REGISTRY` `viewKey`, never silently no-op on dead keys like `'vox-cost-analytics'` or `'operations'`. | LOW | Fix `HudPanels.tsx:98,116,179,214` and `HarnessRiverPanel.tsx:245`; enforce `SurfaceViewKey` union typing on `onNavigate`. |
| **Zero Raw Emojis & Zero Unicode Dingbat Substitutes** | Platform-dependent emoji glyphs (`🔒`, `⚡`, `🌿`, `⛵`, `⚱`, `⚠️`) and font-fallback dingbats (`⚒`, `✎`, `✂`, `⏸`, `★`, `☐`, `☼`, `▸`, `▾`, `✕`, `◆`) look amateurish and render inconsistently across macOS, Windows, and Linux WebViews. | MEDIUM | Replace across all 50 identified files + 2 `<canvas>` renderers using bespoke Romanesque SVGs in `components/ui/Icons.tsx` and `lucide-react@^1.39.0` (already installed in `package.json:41`). Close the `audits.ts:269-281` regex exemption. |
| **Accessible, Styled Primitives Replacing Raw `<select>` & `<input type="range">`** | Native OS `<select>` menus ignore theme tokens, clip monospace model IDs, and break immersion; raw `<input type="range">` has inconsistent WebKit/Blink thumb styling. | MEDIUM | Install unified `radix-ui@1.8.1` (`Select`, `Slider`, `Switch`, `Popover`, `Tabs`, `DropdownMenu`) wrapped in shadcn/ui Tailwind v4 components (`RomanSelect`, `RomanSlider`, `RomanSwitch`) styled for Carrara travertine & antique brass (`#C59B27`). |
| **Empirical Telemetry in Header Gauges & Context Meters** | Every `RomanBrassGauge` and `ContextWindowMeter` bar must compute its ratio and label from live query data (or show an explicit `—` / `UNPROBED` state), never `ratio: 0.78` or `kvCacheHitPct = 86`. | MEDIUM | Hydrate `ModelsView`, `DiscoverySurface`, `SubAgentsView`, `Mercatus`, `MeshView`, `HarnessHealthView`, `CommandCardsView`, and `ContextWindowMeter` from their already-fetched snapshot DTOs. |
| **Dense, Daylight-Legible Bento Layouts (WCAG AA >= 4.5:1)** | Desktop operators on 1440p–4K monitors expect multi-column information density without 50% empty right-hand gutters or pale `#F3E5AB` text floating on `#FAF6EE` parchment. | MEDIUM | Eliminate pale-gold text on light backgrounds (e.g., `CommandCatalogForm.tsx:158,199`, `FunGauge.tsx:16` dark-zinc island, `ImperiumInspector.tsx:427` `bg-zinc-900` islands) and compact vertical stacks into `@container` 12-column Bento grids. |

---

### Differentiators (Competitive Advantage)

Features that elevate Vox Axis beyond generic Electron/Tauri chat wrappers (Cursor, Windsurf, Claude Desktop) into a tactile, architectural engineering instrument.

| Feature | Value Proposition | Complexity | Implementation Notes |
|---------|-------------------|------------|----------------------|
| **`RomanRotaryKnob` — Tactile SVG Brass Chronometer Detent Knobs** | Replaces mundane sliders for bounded continuous/detented parameters (LLM temperature, routing exploration weight, Imperium `modelSlider`, Oratio VAD sensitivity, Loquela speech rate, graph TTL) with an engraved brass rotary dial supporting vertical pointer drag, wheel fine-step, double-click reset, tick-mark ring, and full `role="slider"` ARIA keyboard semantics. | MEDIUM | Build `components/ui/RomanRotaryKnob.tsx` (~180 LoC, zero external runtime bloat) using Pointer Capture API + SVG arc ticks + Radix `Tooltip` live readout. Wire directly to `set_llm_config`, `set_routing_priority`, `set_stt_config`, and `vox_search_set_ttl`. |
| **Clickable Interactive `RomanBrassGauge` Chronometers** | Turns all ~65 passive semicircular header gauges into one-click diagnostic filters or drawer triggers (e.g., clicking `Failures` filters `HarnessHealthView` to failed runs; clicking `Free Tiers` toggles `freeOnly` in `Mercatus`/`Models`; clicking `DOCKS` opens the Chat panel preset popover; clicking `Speed` in `HudPanels` cycles `0x → 1x → 3x`). | LOW–MEDIUM | `RomanBrassGauge` (`RomanTooltip.tsx:324`) is *already* a `<button>`! Adding `active?: boolean` brass-ring highlight + wiring `onClick` across headers yields instant tactile responsiveness across 25+ surfaces. |
| **Interactive Recharts Telemetry (`<Brush>`, Click-to-Filter, Live Axes)** | Upgrades `AreaChartWidget`, `BarChartWidget`, `LineChartWidget`, `MensTrainingView` loss curves, and `Mercatus` cost charts from passive sparklines (`XAxis hide`, `YAxis hide` in `AreaChartWidget.tsx:30-31`) into interactive analytical instruments with formatted axes, hover crosshairs, `<ReferenceLine>` budget thresholds, `<Brush>` time-window scrubbing, and bar/point click drill-down into `RunsView` / `ActivitySurface`. | MEDIUM | Already on `recharts@^3.8.1` (`package.json:42`). Add shared `InteractiveRomanChartFrame` with compact brass axis ticks, time-window pills (`15m | 1h | 24h | 7d`), and Recharts `<Brush>` on series > 24 points. |
| **Resizable Master-Detail Split Panes (`react-resizable-panels@4.22.1`)** | Replaces rigid pixel widths (`w-72` in `CommandCatalogForm.tsx:140`, `width: 300` in `PoliciesView.tsx:142`) and stacked full-width tables (`RunsView`, `TasksView`, `ApprovalsView`, `MemoryView`, `PublicationsView`, `GsdStudioView`) with persistent brass-grooved drag splitters (`<Group>` / `<Panel>` / `<Separator>`) and collapsible inspector drawers. | MEDIUM | Install `react-resizable-panels@4.22.1` (native React 19 peer range). Persist split percentages via `localStorage` / `set_gui_preference` keyed by `viewKey`. |
| **`cmdk@1.1.1` + Radix Dialog Omnibar Upgrade** | Upgrades `Omnibar.tsx` (currently manual keyboard index math across 784 LoC) with `cmdk@1.1.1` headless command-menu grouping, instant fuzzy filtering, prefix-mode pills (`>`, `#`, `@`, `/`), inline parameter quick-fill for 1-arg commands, and SVG keycap hints (replacing raw `'↵ runs'` Unicode strings). | MEDIUM | Wrap `Omnibar.tsx` internals in `cmdk` while preserving `omnibarFacets.ts`, `vox_search_structural` graph neighbor discovery, and capability ranking (`capabilityRank.ts`). |
| **Dedicated Live Bento Consoles for `Oratio` & `Populi` (Retiring Generic 2-Card Dump)** | Upgrades `oratio` (Voice / ASR) and `populi` (QUIC Mesh) from generic 2-card CLI stdout `<pre>` dumps (`CommandCardsView.tsx` in `decoratorRegistry.ts:39-77`) into purpose-built Bento consoles: live mic level meter + VAD sensitivity `RomanRotaryKnob` + push-to-talk test pad (`oratio_transcribe`) for `Oratio`; peer topology Bento + gossip heartbeat chart + live `execute_command(['populi', ...])` probe controls for `Populi`. | MEDIUM–HIGH | Uses existing Tauri commands `oratio_transcribe`, `get_stt_config`, `set_stt_config`, `start_mic_capture` (`commands/mic.rs`), and `execute_command` (`['populi', 'status']`) without inventing new daemon protocols. |
| **Concept-Art + Playwright + VLM CV Flywheel (`cvFlywheel.ts`)** | Every refactored surface is benchmarked against bespoke Romanesque Bento concept art (generated via Gemini image tool / Nano Banana aesthetic anchors) and gated by deterministic Playwright geometry + contrast + zero-emoji + dead-whitespace ratio checks in `e2e/review/cv-flywheel.spec.ts`. | MEDIUM | Extend `cvFlywheel.ts` and `audits.ts` with `emptyViewportRatio` (bounding-box union coverage >= 72% on desktop `1440×900`), strict Unicode dingbat rejection, and zero unwired `data-roman-gauge` / `button` audit. |

---

### Anti-Features (Commonly Requested, Often Problematic)

Features and patterns to explicitly **refuse** in Milestone v7.4 so scope stays sharp and architectural honesty remains intact.

| Anti-Feature | Why Requested | Why Problematic | Alternative |
|--------------|---------------|-----------------|-------------|
| **Synthetic "Demo" Telemetry When Backend Is Idle** | Empty charts or `0 tok/s` gauges look quiet on a fresh workspace before any agent task runs. | Directly violates Vox's Zero-Deception Mandate (`honestyScan.ts`). Fake curves or hardcoded `ratio: 0.78` lie to the operator and mask broken daemons. | Show honest zero/idle baselines (`0 tok/s · Idle`) paired with a **1-click live action trigger** inside the Bento card (e.g., `"Run Smoke Probe"`, `"Scan Workspace"`, `"Open Loquela Composer"`). |
| **3D WebGL / Three.js Skeuomorphic Knobs or Heavy Physics Shaders** | Tempting when building "tactile Romanesque brass knobs and sluices." | Bloats bundle size by >600 KB, competes with `LudusSandbox` 2D canvas and `DiegeticFxStage` GPU compositing, and hurts accessibility/keyboard control. | Crisp, layered **2D SVG + CSS conic/linear metallic gradients + PointerEvents** (`RomanRotaryKnob`) — <4 KB, 60 fps, crisp at any DPI, native ARIA `role="slider"`. |
| **Rotary Knobs for Unbounded Text/High-Cardinality Numeric Inputs** | Applying rotary knobs everywhere once `RomanRotaryKnob` exists. | Dragging a rotary dial across `1..3650` days or token limits `1024..200000` is imprecise and frustrating. | Use `RomanRotaryKnob` strictly for **bounded ratios, percentages, temperatures, weights, and 3–7 position detents** (`0.0–2.0`, `0–100%`, `0x/1x/3x`). Pair any wide-range dial (like Graph TTL) with a direct numeric input badge. |
| **Unicode Typographic Hacks (`▸`, `▾`, `✕`, `●`, `◆`, `✎`, `⚙`) Instead of `<Icon.*>`** | Fast to type inline inside JSX strings (`<span>Lens & Layout ▾</span>`). | Renders with uneven baseline metrics across Segoe UI / SF Pro / Noto Sans, fails screen-reader semantics unless manually `aria-hidden`, and blurs the zero-emoji enforcement boundary. | Enforce **100% `<Icon.*>` / `lucide-react` SVG components** for every directional chevron, close cross, status dot, and action glyph across JSX and `<canvas>` `Path2D` helpers. |
| **Second Competing Tiling Window Manager Inside Non-Chat Surfaces** | `ChatSurface` already uses `dockview@6.6.1`, tempting full freeform docking on every CRUD page. | Nested `dockview` grids inside `AppShell` create tab-bar inception, confusing persistence bugs, and excessive chrome overhead on 2-pane surfaces. | Keep `dockview` where multi-document tabs make sense (`ChatSurface`) and use lightweight **`react-resizable-panels` (`<Group>` / `<Panel>` / `<Separator>`) + `@container` Bento grids** on the remaining 32 surfaces. |

---

## Complete Codebase Inventory (v7.4 Audit)

### Inventory 1: Unwired, Paper-Code, Demo, Broken-Route & Passive Controls/Gauges/Charts

#### 1A. Broken Navigation Targets & Broken RPC Calls (P0 Bugs)

| File & Lines | Control / Element | Current Broken Behavior | Target Fix (Exact `viewKey` / Rust Command) |
|--------------|-------------------|-------------------------|---------------------------------------------|
| [HudPanels.tsx](crates/vox-gui/ui/src/components/gamify/HudPanels.tsx#L98) & [L179](crates/vox-gui/ui/src/components/gamify/HudPanels.tsx#L179) | `Budget` `RomanBrassGauge` (embedded & full) | Calls `onNavigate?.('vox-cost-analytics')` — unregistered `viewKey`, silently drops navigation. | Navigate to `'mercatus'` (or `'settings'` cost anchor). Type `onNavigate` with `SurfaceViewKey`. |
| [HudPanels.tsx](crates/vox-gui/ui/src/components/gamify/HudPanels.tsx#L116) | Embedded `Energy` badge button | Calls `onNavigate?.('vox-Ludus-view')` — unregistered `viewKey`. | Navigate to `'gamify'`. |
| [HudPanels.tsx](crates/vox-gui/ui/src/components/gamify/HudPanels.tsx#L214) | Full `Energy` `RomanBrassGauge` | Calls `onNavigate?.('vox-operations-hub')` — unregistered `viewKey`. | Navigate to `'dashboard'`. |
| [HarnessRiverPanel.tsx](crates/vox-gui/ui/src/components/surfaces/Harness/HarnessRiverPanel.tsx#L245) | `Operations ↗` header button | Dispatches `vox-surface-navigate` with `'operations'` — unregistered `viewKey`. | Dispatch `'dashboard'` or `'runs'`. |
| [ImperiumInspector.tsx](crates/vox-gui/ui/src/components/gamify/urbs/ImperiumInspector.tsx#L805-L811) | `PORTA GIT` — `Seal Stone Milestone Checkpoint` button | Casts `vcsCheckpointCapture as (...args: unknown[])` and passes `('default', 'milestone', { note })` where [t3Wave3Rpc.ts](crates/vox-gui/ui/src/transport/t3Wave3Rpc.ts#L273-L277) expects `(threadId: string, turnCount?: number, restoreLabel?: string)`. `'milestone'` fails `turn_count: Option<u32>` deserialization. | Remove `unknown[]` cast; call `vcsCheckpointCapture(activeThreadId, currentTurnCount, checkpointNote.trim() \|\| 'Milestone')`. |
| [ImperiumInspector.tsx](crates/vox-gui/ui/src/components/gamify/urbs/ImperiumInspector.tsx#L851-L854) | `PORTA GIT` — Checkpoint `Restore` button | Casts `vcsCheckpointRestore` to `(...args: unknown[])` and passes `ckpt.id` (`string`) for `targetTurn: number`. | Pass numeric `ckpt.turnIndex` (or extend `VcsCheckpointDto` to preserve `turn_index: number`) and remove `unknown[]` cast. |

#### 1B. Client-Only Paper-Code Buttons, Toggles & Fake Receipts (P0 Live Wiring)

| File & Lines | Control / Element | Current Fake / Local-Only Behavior | Target Live Backend Wiring |
|--------------|-------------------|------------------------------------|----------------------------|
| [HarnessRiverPanel.tsx](crates/vox-gui/ui/src/components/surfaces/Harness/HarnessRiverPanel.tsx#L67) & [L374-L386](crates/vox-gui/ui/src/components/surfaces/Harness/HarnessRiverPanel.tsx#L374-L386) | `timeWindow` `<select>` (`15m`, `1h`, `24h`, `Session`) | Mutates `timeWindow` React state, which is **never read anywhere** in the component or `deriveRiverSnapshot`. | Replace `<select>` with `RomanSelect` / segmented pills and filter `activity_query` / `deriveRiverSnapshot` event window by cutoff timestamp (`Date.now() - windowMs`). |
| [HarnessRiverPanel.tsx](crates/vox-gui/ui/src/components/surfaces/Harness/HarnessRiverPanel.tsx#L68) & [L395-L402](crates/vox-gui/ui/src/components/surfaces/Harness/HarnessRiverPanel.tsx#L395-L402) | `Verification Gate` (`Armed` / `Bypassed`) button | Only toggles `interceptorArmed` to boost `<DiegeticFxStage>` animation intensity. | Wire to `set_orchestrator_config` / `force_orchestrator_verify` (`commands/control_plane.rs:482`) and reflect actual orchestrator verification policy state. |
| [HarnessRiverPanel.tsx](crates/vox-gui/ui/src/components/surfaces/Harness/HarnessRiverPanel.tsx#L69-L74) & [L437-L495](crates/vox-gui/ui/src/components/surfaces/Harness/HarnessRiverPanel.tsx#L437-L495) | `Sluice Gates I–IV` (`AST Parse`, `Typecheck`, `TOESTUB`, `Test Suite`) + `Flush Sluice Gate` | Toggles local `sluiceGates` booleans and prints a local string banner; zero effect on orchestrator task policy or canvas flow. | Bind to `get_task_policy_overrides` / `set_task_policy_override` (`commands/orchestrator.rs:660,693`); wire `Flush Sluice Gate` to `clear_session_tool_results` (`commands/context_budget.rs:259`) or `force_orchestrator_verify`. |
| [HarnessRiverPanel.tsx](crates/vox-gui/ui/src/components/surfaces/Harness/HarnessRiverPanel.tsx#L507-L516) | `Compact Context` button | Prints hardcoded fake receipt `'Compacted Context Reservoir (64% → 38% occupancy)'` with zero RPC call. | Invoke `compactChatUpTo` (`t3Wave3Rpc.ts:695`) + `get_context_budget` (`commands/context_budget.rs:211`), then display actual before/after token counts from `CompactionAuditDto`. |
| [HarnessRiverPanel.tsx](crates/vox-gui/ui/src/components/surfaces/Harness/HarnessRiverPanel.tsx#L517-L527) | `Claim Yield` button | Infinitely adds `+250` to local `aqueductYieldXp` state on every click. | Invoke `gamify_due_actions` / `record_gui_event('aqueduct_yield_claimed', ...)` (`commands/gamify.rs:285,320`), disable once claimed for current verified run batch, and refresh `get_ludus_profile`. |
| [HarnessRiverPanel.tsx](crates/vox-gui/ui/src/components/surfaces/Harness/HarnessRiverPanel.tsx#L547) | Embedded `<LudusSandbox energy={80} maxEnergy={100} />` | Passes hardcoded `energy={80} maxEnergy={100}`. | Bind `energy` and `maxEnergy` to `useLudusStore` / `get_ludus_profile` live energy state. |
| [ImperiumInspector.tsx](crates/vox-gui/ui/src/components/gamify/urbs/ImperiumInspector.tsx#L679-L688) | `PRAETORIVM` — Pending Tribunal Gate `Approve` button | Only filters `attentionItems` in local React state (`setAttentionItems(prev => prev.filter(...))`). | Invoke `voxTransport.invokeMcpTool('vox_resolve_approval', { approval_id: item.id, outcome: 'approved' })` (matching `ApprovalsView.tsx:173`) or `approve_orchestrator_task_plan`, then refresh inbox. |
| [ImperiumInspector.tsx](crates/vox-gui/ui/src/components/gamify/urbs/ImperiumInspector.tsx#L67) & [L426-L438](crates/vox-gui/ui/src/components/gamify/urbs/ImperiumInspector.tsx#L426-L438) | `FORVM` — `modelSlider` (`useState(65)`) | Starts at hardcoded `65` on every mount instead of hydrating from backend routing policy; styled as dark `bg-zinc-900` native range input. | Hydrate initial value from `get_selection_policy` (`commands/models.rs:220`) and replace `<input type="range">` with `RomanRotaryKnob` writing through to `set_routing_priority` / `set_selection_policy`. |
| [LudusSandbox.tsx](crates/vox-gui/ui/src/components/gamify/LudusSandbox.tsx#L2767-L2789) | Developer Dock — `Pin Context` button | Mutates only local `pinnedCrates` `Set<string>` inside `LudusSandbox`. | Hydrate from `get_session_context_pins` (`commands/context_budget.rs:231`) and write changes via `set_session_context_pins` (`:240`) so pinned crates actually enter the active chat context window! |
| [LudusSandbox.tsx](crates/vox-gui/ui/src/components/gamify/LudusSandbox.tsx#L2832-L2841) | Developer Dock — `Yield` button | Infinitely increments local `claimedYieldXp` (`+50 XP · +8 Denarii`) on every click. | Wire to `record_gui_event` / `ack_ludus_notification` (`commands/gamify.rs:277,285`), gated on unacknowledged due rewards from `gamify_due_actions`. |
| [SessionInteropModal.tsx](crates/vox-gui/ui/src/components/surfaces/Chat/SessionInteropModal.tsx#L29-L32) & [L108](crates/vox-gui/ui/src/components/surfaces/Chat/SessionInteropModal.tsx#L108) | Session Interop Import & Guest Review controls | Initializes `importSessionId = 'claude-session-1'`, synthetic JSONL payload, and hardcoded `{ submissionId: 'gsub_demo_1', approve: true }`. | Default `importSessionId` and `rawJsonl` to `''` with placeholder hints + file picker; list real pending guest submissions from session state instead of `'gsub_demo_1'`. |
| [t3Wave3Rpc.ts](crates/vox-gui/ui/src/transport/t3Wave3Rpc.ts#L196-L211), [L260-L270](crates/vox-gui/ui/src/transport/t3Wave3Rpc.ts#L260-L270), [L466-L488](crates/vox-gui/ui/src/transport/t3Wave3Rpc.ts#L466-L488), [L929](crates/vox-gui/ui/src/transport/t3Wave3Rpc.ts#L929), [L995](crates/vox-gui/ui/src/transport/t3Wave3Rpc.ts#L995), [L1059-L1070](crates/vox-gui/ui/src/transport/t3Wave3Rpc.ts#L1059-L1070) | Silent `catch {}` fallback stubs in `chatConsensusRun`, `vcsCheckpointList`, `fetchFileDiffAndDiagnostics`, `guestShareMint`, `guestShareSubmit`, `batteryStatus` | Swallows real Tauri errors and returns synthetic diffs, `a1b2c3d4e5f60718293a4b5c` OIDs, `vox_share_..._demo` tokens, and `500 BU` balances even when `backendAvailable()` is `true`. | If `backendAvailable()` is `true`, **rethrow** sanitized backend errors instead of fabricating demo payloads; restrict in-memory mock state strictly to `!backendAvailable()` browser-only preview. |

#### 1C. Hardcoded Constants & Passive Dials/Meters/Charts (P1 Live Telemetry & Interactivity)

| File & Lines | Gauge / Meter / Chart | Current Static / Passive Issue | Live Computation & Interactive Upgrade |
|--------------|-----------------------|-------------------------------|----------------------------------------|
| [ContextWindowMeter.tsx](crates/vox-gui/ui/src/components/surfaces/Chat/ContextWindowMeter.tsx#L62-L66) | Context slice breakdown & KV Cache badge | Hardcodes `sysSliceTokens = usedTokens * 0.18`, `kbSliceTokens = usedTokens * 0.32`, `astSliceTokens = usedTokens * 0.28`, and `kvCacheHitPct = 92 \| 74 \| 86`. | Read real token category counts (`system_tokens`, `knowledge_tokens`, `repo_map_tokens`, `tool_tokens`, `cache_hit_ratio`) from `get_context_budget` (`ContextBudgetDto`); omit slice breakdown when backend omits per-slice telemetry. |
| [ModelsView.tsx](crates/vox-gui/ui/src/components/surfaces/Models/ModelsView.tsx#L128-L132) | 3 Header `RomanBrassGauge` dials (`Active Tier`, `Local MENS`, `Routing`) | Hardcoded `'Hybrid'` (`0.78`), `'Ready'` (`1`), `'Calibrated'` (`0.9`). | Derive from `ModelsSnapshot`: `Hosted vs Local` active ratio (`hosted.length / models.length`), `providerStatuses` local MENS probe health, and `summary.exploration_spent_usd / summary.exploration_budget_usd`. Wire `onClick` to scroll/filter `#routing-panel`, local grid, or free-only toggle. |
| [DiscoverySurface.tsx](crates/vox-gui/ui/src/components/surfaces/Scientia/DiscoverySurface.tsx#L68-L72) | Header gauges (`Active`, `Provenance`) | Hardcoded `ratio: 0.85` and hardcoded `valueText: 'VERIFIED', ratio: 0.95`. | Compute ratios from `scientia_dashboard_snapshot` / `list_discovery_inbox` verified vs pending counts; click filters review queue. |
| [SubAgentsView.tsx](crates/vox-gui/ui/src/components/surfaces/SubAgents/SubAgentsView.tsx#L114-L117) | Header gauge (`Fate Guard`) | Hardcoded `valueText: '85% WARN', ratio: 0.85`. | Bind to `get_context_budget` / `useAttentionBudget` real threshold ratio; click navigates to `'policies'` or opens budget drawer. |
| [HarnessHealthView.tsx](crates/vox-gui/ui/src/components/surfaces/HarnessHealth/HarnessHealthView.tsx#L92-L95) & [L119-L122](crates/vox-gui/ui/src/components/surfaces/HarnessHealth/HarnessHealthView.tsx#L119-L122) | Header gauge (`Spokes: '5'`) | Hardcoded `'5'` even when `category_breakdown` contains N distinct evaluation categories/spokes; `Failures` gauge click does nothing. | Compute distinct categories from `runs[0]?.category_breakdown.length`; wire `Failures` gauge `onClick` to toggle failed-only run filter. |
| [CommandCardsView.tsx](crates/vox-gui/ui/src/components/surfaces/CommandCardsView.tsx#L120-L124) & [L168-L179](crates/vox-gui/ui/src/components/surfaces/CommandCardsView.tsx#L168-L179) | `Seam` gauge (`ratio: 0.9`) + 3 FX banner stat pills | Hardcoded `ratio: 0.9` and static strings (`'16 kHz · PCM16'`, `'22 ms Silero'`, `'250 ms Heartbeat'`). | Replace `CommandCardsView` on `oratio` and `populi` with live Bento consoles reading `get_stt_config` and mesh status JSON. |
| [Mercatus.tsx](crates/vox-gui/ui/src/components/surfaces/Mercatus/Mercatus.tsx#L80) | `Floor Cost` gauge | Hardcoded `ratio: 0.85`. | Compute ratio relative to median watchlist `target_usd`; wire `Free Tiers` gauge `onClick` to filter table to free models. |
| [MeshView.tsx](crates/vox-gui/ui/src/components/surfaces/Mesh/MeshView.tsx#L186) | `Source` gauge | Hardcoded `ratio: 0.9`. | Compute ratio of online/healthy nodes (`healthyNodes / Math.max(1, nodes.length)`). |
| [HudPanels.tsx](crates/vox-gui/ui/src/components/gamify/HudPanels.tsx#L242-L248) | `Speed` `RomanBrassGauge` | Passive display (`0x / 1x / 3x`) while adjacent small buttons handle speed. | Wire `onClick` on the `Speed` gauge itself to cycle `0 -> 1 -> 3 -> 0` via `onChangeSpeed`. |
| [ChatSurface.tsx](crates/vox-gui/ui/src/components/surfaces/Chat/ChatSurface.tsx#L1658-L1664) | `DOCKS` `RomanBrassGauge` | Passive count `${openPanelIds.size} OPEN`. | Wire `onClick` to toggle the Panels / Layout Presets menu (`panelsMenu`). |
| [WaveformTierStrip.tsx](crates/vox-gui/ui/src/components/surfaces/Harness/WaveformTierStrip.tsx#L61-L83) | `THROUGHPUT`, `BLAKE3 CACHE`, `THRIFT` gauges | Passive `<button>` gauges (`onClick` omitted). | Wire `THROUGHPUT` click to toggle live/historical chart drawer, `BLAKE3 CACHE` to inspect cache telemetry, `THRIFT` to navigate to `'mercatus'`. |
| [AreaChartWidget.tsx](crates/vox-gui/ui/src/components/dashboard/widgets/AreaChartWidget.tsx#L27-L43), `BarChartWidget.tsx`, `LineChartWidget.tsx` | Dashboard Recharts widgets (`Budget Burn`, `Queue Depth`) | `XAxis hide`, `YAxis hide`, no `<Brush>`, no time-window selector, no click-to-drill. | Show formatted compact axes, add `<ReferenceLine>` budget cap, add `<Brush>` for >24 points, and wire click to navigate to `'mercatus'` (Budget Burn) or `'tasks'` (Queue Depth). |
| [FunGauge.tsx](crates/vox-gui/ui/src/components/gamify/FunGauge.tsx#L10-L75) | Legacy dark-zinc `FunGauge` bars | Uses `bg-zinc-950/80 border-zinc-800` dark-mode island and arbitrary `/ 10` quest cap. | Restyle onto Carrara marble + `RomanBrassGauge` trio and compute quest ratio against `totalQuests` from `list_gamify_quests`. |

#### 1D. All 28 Native `<select>` & 5 Native `<input type="range">` Controls to Upgrade

- **Replace with `RomanRotaryKnob` (Tactile SVG Brass Dial) or `RomanSlider` (`radix-ui` Slider):**
  1. [ImperiumInspector.tsx](crates/vox-gui/ui/src/components/gamify/urbs/ImperiumInspector.tsx#L427) — `modelSlider` (Local MENS vs Cloud Frontier balance `0..100` -> `RomanRotaryKnob`)
  2. [PriorityChainEditor.tsx](crates/vox-gui/ui/src/components/surfaces/Settings/PriorityChainEditor.tsx#L319) & [L415](crates/vox-gui/ui/src/components/surfaces/Settings/PriorityChainEditor.tsx#L415) — Routing temperature & exploration weight (`0..2` / `0..1` -> `RomanRotaryKnob` pair)
  3. [SettingsView.tsx](crates/vox-gui/ui/src/components/surfaces/Settings/SettingsView.tsx#L128) — Numeric range setting (`RomanRotaryKnob` for bounded ratios, `RomanSlider` for wide ranges)
  4. [Loquela.tsx](crates/vox-gui/ui/src/components/surfaces/Loquela/Loquela.tsx#L1851) — Voice / speech cadence parameter (`RomanRotaryKnob`)
  5. Plus new `RomanRotaryKnob` controls on `Oratio` (VAD threshold) and `VoxGraphStatusPanel.tsx:128` (TTL quick-detents `7d / 14d / 30d / 90d / 365d` paired with numeric input).

- **Replace with `RomanSelect` (`radix-ui` Select with keyboard typeahead & brass chevron):**
  - `CommandCatalogForm.tsx:217`, `LudusSandbox.tsx:2015,2035`, `Console.tsx:374`, `InputEditor.tsx:239`, `SendToAgent.tsx:38`, `PriorityChainEditor.tsx:301,311,334,361,382,389,407` (7 selects), `TaskPolicySection.tsx:90,103,133` (3 selects), `SettingsView.tsx:1736`, `MeshView.tsx:356`, `SandboxReplModal.tsx:80`, `ResearchView.tsx:218`, `MemoryView.tsx:790`, `ExplorerRail.tsx:65`, `ModelsView.tsx:200,211` (2 selects), `LiveSourceProber.tsx:112`, `ActivitySurface.tsx:324,343` (2 selects), `IsolationPanel.tsx:65`, `TasksView.tsx:194`, `Loquela.tsx:1810,1874` (2 selects), `CodeAtlasCanvas.tsx:225,237` (2 selects), `HarnessIssuesPanel.tsx:110,120` (2 selects), `HarnessRiverPanel.tsx:374`, `IntentPanel.tsx:36`, `BrowserView.tsx:1058`.

---

### Inventory 2: Exhaustive Emoji & Unicode Dingbat Replacement Ledger

#### Why `e2e/review/audits.ts` Failed to Catch These
In [audits.ts](crates/vox-gui/ui/e2e/review/audits.ts#L269-L281):
1. `coreEmojiRe` omitted `\u{1F500}-\u{1F5FF}` (missing `🔒` `U+1F512`), `\u{2600}-\u{26FF}` (`⚡`, `⚙`, `⚔`, `⚒`, `⛵`, `⚱`, `⚠`, `☼`, `☐`), `\u{2700}-\u{27BF}` (`✎`, `✂`, `✓`, `✗`, `✕`, `✦`), `\u{2300}-\u{23FF}` (`⏸`, `⏻`), `\u{25A0}-\u{25FF}` (`▸`, `▾`, `▶`, `▼`, `◆`, `◇`, `●`, `○`, `◐`, `◑`), and `\u{2190}-\u{21FF}` (`↗`, `↺`, `↻`, `⇄`, `⇢`).
2. Line 277 hardcoded `if (el.closest('[data-testid="urbs-imperium-inspector"]')) continue;` — completely exempting the largest emoji offender!
3. Line 275 queried only `button, h1, h2, h3`, ignoring `<span>`, `<div>`, `<td>`, `<summary>`, and `<canvas>` `ctx.fillText(...)`.

#### Tier 1: Pictographic Emojis & Alchemical/Dingbat Icons (Highest Visual Clash — Replace with Bespoke `<Icon.*>` / Generated Romanesque Medallions)

| File | Exact Lines & Raw Glyphs | Replacement Asset (`Icons.tsx` / `lucide-react`) |
|------|--------------------------|--------------------------------------------------|
| [ImperiumInspector.tsx](crates/vox-gui/ui/src/components/gamify/urbs/ImperiumInspector.tsx) | `:199,337` `🔒`; `:257` `⬆`; `:275` `⚡`; `:309` `⚙`; `:317` `✓`; `:346` `⚔`; `:361` `⇄`; `:378` `🌿`; `:468` `⚒`/`✎`; `:498` `←`; `:550` `↵`; `:603` `⛵`; `:764` `●`/`○`; `:823` `⚱`; `:865` `↺`; `:903` `✕`; `:929` `⚠`; `:962` `⚒` | `Icon.lockKeyhole`, `Icon.arrowUp`, `Icon.bolt`, `Icon.settings`, `Icon.check`, `Icon.gladiusShield`, `Icon.arrowLeftRight`, `Icon.laurelWreath`, `Icon.anvilForge`, `Icon.penQuill`, `Icon.arrowLeft`, `Icon.cornerDownLeft`, `Icon.triremeShip` (new SVG), `Icon.amphoraUrn` (new SVG), `Icon.rotateCcw`, `Icon.close`, `Icon.alert` |
| [SpeculumLoupePopover.tsx](crates/vox-gui/ui/src/components/gamify/urbs/SpeculumLoupePopover.tsx) | `:291` `✓`; `:311` `↺`; `:333` `⚒` | `Icon.check`, `Icon.rotateCcw`, `Icon.anvilForge` |
| [MultiWaveProgressTimeline.tsx](crates/vox-gui/ui/src/components/surfaces/Gsd/MultiWaveProgressTimeline.tsx) | `:125-128` `●`/`✓`/`⊘`/`○`; `:136` `⚠️` | `Icon.circleDot`, `Icon.check`, `Icon.ban`, `Icon.circle`, `Icon.alert` |
| [LudusHud.tsx](crates/vox-gui/ui/src/components/gamify/LudusHud.tsx) | `:64` `◆` (Crystals); `:76` `☼` (Solar Energy) | `Icon.crystalGem` (new SVG), `Icon.solInvictus` (new Roman sun-burst SVG) |
| [DiscoveryReview.tsx](crates/vox-gui/ui/src/components/surfaces/Scientia/DiscoveryReview.tsx) | `:467` `★`; `:544,592` `✓`; `:552` `✗`; `:560` `⏸`; `:568` `✦`; `:601` `⬆` | `Icon.star`, `Icon.check`, `Icon.close`, `Icon.pause`, `Icon.spark`, `Icon.arrowUp` |
| [PoliciesView.tsx](crates/vox-gui/ui/src/components/surfaces/Policies/PoliciesView.tsx) | `:20` `●`/`▲`/`✓`; `:168` `◆`; `:182` `⚠`; `:248` `✎`; `:255` `⏻`; `:322` `↗` | CSS/SVG status indicators, `Icon.waxSeal`, `Icon.alert`, `Icon.penQuill`, `Icon.power`, `Icon.externalLink` |
| [ChatTranscript.tsx](crates/vox-gui/ui/src/components/surfaces/Chat/ChatTranscript.tsx) | `:121` `▸`; `:171,234` `↻`; `:223` `✎`; `:245` `✂`; `:256,578,596` `⑂`; `:267` `↺`; `:588` `⊕`; `:747` `↓` | `Icon.chevR`, `Icon.refreshCw`, `Icon.penQuill`, `Icon.scissors`, `Icon.gitBranch`, `Icon.rotateCcw`, `Icon.plusCircle`, `Icon.arrowDown` |
| [PlanPanel.tsx](crates/vox-gui/ui/src/components/surfaces/Chat/PlanPanel.tsx) | `:35-42` `○`/`◔`/`◑`/`●`/`✕`/`»`/`⏸`; `:137` `✎` | Dedicated `<PlanStepGlyph state={...} />` SVG arc component + `Icon.penQuill` |
| [ChatExecutionRail.tsx](crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx) | `:695,758` `✓`/`◑`/`○`; `:767,1045` `✎`; `:1111` `⇄` | `<PlanStepGlyph />`, `Icon.penQuill`, `Icon.arrowLeftRight` |
| [ArchivePanel.tsx](crates/vox-gui/ui/src/components/surfaces/Scientia/ArchivePanel.tsx) | `:188` `☐` | `Icon.square` / Radix Checkbox |
| [NoveltyEvidencePanel.tsx](crates/vox-gui/ui/src/components/surfaces/Scientia/NoveltyEvidencePanel.tsx) | `:55` `⚠` | `Icon.alert` |
| [FeedbackCard.tsx](crates/vox-gui/ui/src/components/surfaces/Chat/FeedbackCard.tsx) & [ShoppingDecisionCard.tsx](crates/vox-gui/ui/src/components/surfaces/Chat/ShoppingDecisionCard.tsx) | `FeedbackCard:95` `✎`; `ShoppingDecisionCard:62,105` `★` | `Icon.penQuill`, `Icon.star` |
| [CodeGenVerificationCard.tsx](crates/vox-gui/ui/src/components/surfaces/Chat/CodeGenVerificationCard.tsx) | `:39` `✓` / `⚠` | `Icon.check`, `Icon.alert` |
| [ResearchView.tsx](crates/vox-gui/ui/src/components/surfaces/Research/ResearchView.tsx) & [ResearchEngineDrawer.tsx](crates/vox-gui/ui/src/components/surfaces/Research/ResearchEngineDrawer.tsx) | `ResearchView:197,528,539,549,810,859` (`✕`,`✓`,`◆`,`↺`,`★`); `Drawer:267,277,338,449,450,505` (`✕`,`✓`,`↗`,`✗`) | `Icon.close`, `Icon.check`, `Icon.waxSeal`, `Icon.rotateCcw`, `Icon.star`, `Icon.externalLink` |
| [MensTrainingView.tsx](crates/vox-gui/ui/src/components/surfaces/MensTrainingView.tsx) | `:1652` `◉`; `:1764` `▸`/`▾`; `:1788,1792,2546` `⇢`; `:1862` `⚠`; `:1875,2602` `●`; `:2004,2024` `✕` | `Icon.target`, `Icon.chevR`/`Icon.chevronDown`, `Icon.arrowRight`, `Icon.alert`, CSS status dot, `Icon.close` |
| [LudusSandbox.tsx](crates/vox-gui/ui/src/components/gamify/LudusSandbox.tsx) & [CitizenSprite.tsx](crates/vox-gui/ui/src/components/gamify/CitizenSprite.tsx) | `LudusSandbox:1633,1801,1948` `↗`; `:2000,2125,2645` `▾`; `:2160` `✕`; `:2742-2840` `✓`,`✦`,`◆`,`◇`,`▪`,`▫`,`▸`; `:2889` `⌂`; `CitizenSprite:16-20,81` `✦`,`◇`,`▪`,`◆`,`○` | `Icon.externalLink`, `Icon.chevronDown`, `Icon.close`, `Icon.check`, `Icon.spark`, `Icon.crystalGem`, `Icon.homeVilla` (new SVG), `<RoleRankEmblem />` SVG |
| **Canvas 2D Renderers:** [worldRenderer.ts](crates/vox-gui/ui/src/components/gamify/urbs/worldRenderer.ts#L3099-L3677) & [hydraulicNetwork.ts](crates/vox-gui/ui/src/components/surfaces/Harness/hydraulicNetwork.ts#L1043-L1046) | Canvas `fillText` drawing `'◆'`, `'▲'`, `'⬆'`, `'✓'`, `'❯'`, `'◉'` | Replace `fillText` symbol hacks with deterministic `Path2D` vector primitives (`drawDiamondPath`, `drawChevronPath`, `drawCheckPath`, `drawShieldCrestPath`). |

#### Tier 2: Shared UI Primitives & Chrome Chevrons/Symbols (High Fan-Out — Fixing 6 Shared Components Cleans 20+ Surfaces)

| Shared Primitive / Surface File | Exact Lines & Glyphs | Replacement |
|---------------------------------|----------------------|-------------|
| [DataTable.tsx](crates/vox-gui/ui/src/components/ui/DataTable.tsx#L149) | `:149` `▶` / `▼` row expander | `<Icon.chevR className={expanded ? 'rotate-90 transition-transform' : ''} />` |
| [Kpi.tsx](crates/vox-gui/ui/src/components/ui/Kpi.tsx#L110) & [HudPanels.tsx](crates/vox-gui/ui/src/components/gamify/HudPanels.tsx#L194-L231) | `▲` / `▼` / `■` delta indicators | `<Icon.trendUp />`, `<Icon.trendDown />`, `<Icon.minus />` |
| [StatusPill.tsx](crates/vox-gui/ui/src/components/ui/StatusPill.tsx#L14-L28) & [CapabilityBadge.tsx](crates/vox-gui/ui/src/components/ui/CapabilityBadge.tsx#L19-L34) | `✓`, `◆`, `≡`, `◇` | Inline 10px `<Icon.check />`, `<Icon.waxSeal />`, `<Icon.list />` |
| [DashboardGrid.tsx](crates/vox-gui/ui/src/components/dashboard/DashboardGrid.tsx#L165), [PriorityChainEditor.tsx](crates/vox-gui/ui/src/components/surfaces/Settings/PriorityChainEditor.tsx#L66-L233), [HudTilesEditor.tsx](crates/vox-gui/ui/src/components/surfaces/Settings/HudTilesEditor.tsx#L57-L67) | `⋮⋮`, `⠿` drag handles; `↑`, `↓`, `✕`, `○`, `▲`, `◆`, `⟲` | `<Icon.gripVertical />`, `<Icon.arrowUp />`, `<Icon.arrowDown />`, `<Icon.close />`, `<Icon.rotateCcw />` |
| Remaining UI Chrome Chevrons/Crosses | `Omnibar.tsx:58-60` (`↵`), `CommandCatalogForm.tsx:163` (`▸`), `TasksView.tsx:237,251,259` (`▲`,`→`,`⚠`), `Mercatus.tsx:151,153,178,179` (`●`,`○`), `HarnessHealthView.tsx:59` (`✓`), `WaveformTierStrip.tsx:187` (`▸`), `VerificationFunnelFooter.tsx:200` (`◆`), `HarnessRiverPanel.tsx:248,262,526` (`↗`,`◆`), `Toasts.tsx:58` (`✕`), `SecretaryToast.tsx:72` (`✕`), `WidgetPickerDrawer.tsx:52` (`✕`), `DocPublishModal.tsx:186,316,320` (`✕`,`✓`), `ExplorerView.tsx:621` (`✕`), `GamifyView.tsx:277,618,624` (`▸`,`▾`), `StatusBarCluster.tsx:162` (`▸`/`▾`), `NotificationCenter.tsx:114` (`↗`), `ViaTemporisScrubber.tsx:211` (`↺`), `AttentionBudgetMeter.tsx:76` (`▾`/`▸`), `ContextWindowMeter.tsx:171` (`▾`), `SettingsView.tsx:710,735,1604` (`▾`,`↻`), `BottomStatusBar.tsx:348` (`«`/`»`), `ResearchTracePanel.tsx:46-48,117` (`●`,`✓`,`✕`,`▾`,`▸`), `ResearchClaimAccordion.tsx:71` (`▾`), `TurnTrace.tsx:59` (`▸`), `PhaseChip.tsx:51,79` (`✓`,`✕`), `CodeRabbitView.tsx:164` (`▸`), `ChatSurface.tsx:1496,1850` (`✕`,`↓`), `VersionMismatchBanner.tsx:25` (`✕`), `SandboxReplModal.tsx:71` (`✕`), `SkillsPluginsView.tsx:384` (`↗`), `NeedsYouSurface.tsx:459,611` (`↗`), `CodeAtlasCanvas.tsx:332` (`✕`), `LeaderboardArenaPanel.tsx:545` (`✕`), `DiscoveryRail.tsx:121,167` (`▾`), `PublicationsView.tsx:332` (`↗`) | Replace 1:1 with `<Icon.chevR />`, `<Icon.chevronDown />`, `<Icon.close />`, `<Icon.externalLink />`, `<Icon.check />`, `<Icon.crystalGem />`, `<Icon.chevronsLeft />` / `<Icon.chevronsRight />`. *(Note: Keyboard shortcut legends inside semantic `<kbd>` tags such as `BreadcrumbBar.tsx:110` should either use `<KeycapIcon />` SVGs or an explicit `<kbd>`-only allowlist rule in `audits.ts`.)* |

---

### Inventory 3: Surface-by-Surface Whitespace, Bento Compaction & Concept-Art CV Flywheel Audit

Across all **28 `SURFACE_REGISTRY` surfaces + 5 embedded/shell workspaces (33 total)**, surfaces fall into three structural tiers for v7.4 layout & CV Flywheel work:

#### Tier A: High-Whitespace / Generic CRUD Surfaces Requiring Structural Bento Re-Architecture (Priority 1)

| Surface (`viewKey`) | Primary Component | Current Layout Defect (File & Line) | v7.4 Bento + Concept-Art Upgrade |
|---------------------|-------------------|-------------------------------------|----------------------------------|
| **`oratio`** (Voice & ASR) | [CommandCardsView.tsx](crates/vox-gui/ui/src/components/surfaces/CommandCardsView.tsx#L137-L249) via `decoratorRegistry.ts:62` | Renders only 2 read-only CLI `<pre>` stdout boxes (`vox oratio status`, `vox speech status`) beneath hardcoded static strings (`16 kHz · PCM16`). >55% empty viewport below fold. | Replace with dedicated **`OratioStudioView`** 12-col Bento: (1) Live Mic Waveform + Push-to-Talk Transcription Pad (`oratio_transcribe`), (2) Acoustic Config Card with `RomanRotaryKnob` for VAD sensitivity & engine `RomanSelect` (`get_stt_config`/`set_stt_config`), (3) Recent Transcript & Latency Receipt Ledger. |
| **`populi`** (Overlay Mesh) | [CommandCardsView.tsx](crates/vox-gui/ui/src/components/surfaces/CommandCardsView.tsx#L137-L249) via `decoratorRegistry.ts:39` | Renders only 2 read-only CLI `<pre>` stdout boxes (`vox populi status`, `vox populi env`). Huge dead space on 1440p. | Replace with dedicated **`PopuliMeshBentoView`**: (1) QUIC Peer Topology & Ed25519 Attestation Bento card (with bespoke Romanesque road-network concept art plate), (2) Structured Env & Port Matrix parsed from `vox populi env`, (3) Interactive Mesh Probe & Gossip Cadence Telemetry card. |
| **`catalog`** (Command Catalog) | [CommandCatalogForm.tsx](crates/vox-gui/ui/src/components/CommandCatalogForm.tsx#L140-L240) | Fixed `w-72` non-searchable sidebar (`:140`), pale `#F3E5AB` text (`:158,:199`), single-column `max-w-md` form (`:194,:199`) leaving >50% right-hand dead space. | Upgrade to **3-pane `react-resizable-panels` Bento**: Left searchable/faceted CLI tree (`RomanSelect` tier filter), Center 2-column compact flag grid (`RomanSwitch` for booleans, `RomanSelect` for enums), Right docked live stdout/stderr receipt drawer + CLI copy pill. |
| **`harness-health`** | [HarnessHealthView.tsx](crates/vox-gui/ui/src/components/surfaces/HarnessHealth/HarnessHealthView.tsx#L82-L220) | Single flat HTML `<table>` (`:175`) with dark-mode `bg-red-950`/`bg-emerald-950` badges (`:206-207`) or centered `max-w-4xl` empty state (`:25`). | Add top **Bento Telemetry Row** (Pass-rate Recharts trend + Spoke Radar breakdown + 1-click `"Run Smoke Eval"` trigger via `execute_command(['harness', 'eval'])`) above a resizable master-detail Run Table + Regression Diff Inspector. |
| **`approvals`** | [ApprovalsView.tsx](crates/vox-gui/ui/src/components/surfaces/Approvals/ApprovalsView.tsx#L205-L418) | Full-width permission bar + single queue table; when 0 approvals are pending, bottom 70% of viewport is an empty box. | Compact into **Tribunal Bento Split**: Top 4-posture tactile brass selector cards (`Ask`, `Accept Edits`, `Accept All`, `Plan`) with active wax-seal state; Left Pending Queue; Right Active Allowlist & Recent Audit Receipt Ledger (`activity_query`) so the surface is rich and informative even when queue = 0. |
| **`gsd`** (GSD Studio) | [GsdStudioView.tsx](crates/vox-gui/ui/src/components/surfaces/Gsd/GsdStudioView.tsx#L215-L367) | Vertically stacked Milestone bar, Phase cards, Requirements list, and Documents pane requiring heavy scrolling while horizontal space goes unused. | Refactor into **Resizable 2-Column Bento Studio**: Left 7-col Milestone Progress + Interactive Wave/Phase Execution Matrix (`MultiWaveProgressTimeline` with zero emojis); Right 5-col tabbed `GsdDocumentsPane` (`ROADMAP.md`, `PROJECT.md`, `FEATURES.md`) + Requirements checklist. |
| **`mercatus`** | [Mercatus.tsx](crates/vox-gui/ui/src/components/surfaces/Mercatus/Mercatus.tsx#L108-L318) | Coverage matrix + `<details>` source table stacked vertically; lacks visual price-vs-context comparison chart and inline watchlist editing (`mercatus_save_config` is registered in `main.rs:329`!). | Add **Price/Context Scatter & Spend Burn Recharts Bento card** + wire **`mercatus_save_config`** (`main.rs:329`) so operators can toggle source `enabled` switches (`RomanSwitch`) and edit `target_usd` thresholds live! |
| **`vox-graph`** | [VoxGraphStatusPanel.tsx](crates/vox-gui/ui/src/components/surfaces/VoxGraph/VoxGraphStatusPanel.tsx#L220-L330) | Corpora cards stacked above `CodeAtlasCanvas`, pushing the interactive atlas below the fold. | Compact Corpora health + `RomanRotaryKnob` TTL governance into a dense top/left Bento rail so `CodeAtlasCanvas` occupies >=65% of above-the-fold viewport height. |

#### Tier B: Master-Detail & Data-Heavy Surfaces Needing `react-resizable-panels`, `RomanSelect` & Chart Interactivity (Priority 2)

| Surfaces (`viewKey`) | Target Upgrades |
|----------------------|-----------------|
| **`policies`** (`PoliciesView.tsx`), **`explorer`** (`ExplorerView.tsx`), **`memory`** (`MemoryView.tsx`), **`repository`** (`RepositoryView.tsx`), **`publications`** (`PublicationsView.tsx`), **`scientia`** (`DiscoverySurface.tsx`) | Replace fixed pixel sidebars with `react-resizable-panels` `<Group>` / `<Separator>`; swap all raw `<select>` filters to `RomanSelect`; purge remaining Unicode dingbats (`✎`, `⏻`, `☐`, `★`, `⏸`). |
| **`runs`** (`RunsView.tsx`), **`tasks`** (`TasksView.tsx`), **`sub-agents`** (`SubAgentsView.tsx`), **`skills`** (`SkillsPluginsView.tsx`), **`coderabbit`** (`CodeRabbitView.tsx`), **`activity`** (`ActivitySurface.tsx`), **`needs-you`** (`NeedsYouSurface.tsx`) | Replace `<DataTable>` `▶`/`▼` with `<Icon.chevR />`; replace `TasksView` & `ActivitySurface` `<select>`s with `RomanSelect`; add interactive Recharts latency/success mini-chart in `RunsView`; wire live header gauges. |
| **`models`** (`ModelsView.tsx`), **`settings`** (`SettingsView.tsx`), **`mesh`** (`MeshView.tsx`), **`mens-runs`** (`MensTrainingView.tsx`), **`research`** (`ResearchView.tsx`) | Hydrate `ModelsView` header gauges from `ModelsSnapshot`; upgrade `PriorityChainEditor` (7 `<select>`s + 2 range sliders) to `RomanSelect` + `RomanRotaryKnob`; add `<Brush>` zoom to `MensTrainingView` loss curves. |

#### Tier C: Signature Flagship Surfaces Needing Surgical Control Wiring & Zero-Emoji Polish (Priority 1–2)

| Surface / Workspace | Target Upgrades |
|---------------------|-----------------|
| **`dashboard`** (`Dashboard.tsx`), **`chat`** (`ChatSurface.tsx` + `ContextWindowMeter.tsx` + `SessionInteropModal.tsx`), **`loquela`** (`Loquela.tsx`), **`gamify`** (`GamifyView.tsx` + `LudusSandbox.tsx` + `ImperiumInspector.tsx` + `HarnessRiverPanel.tsx`), **`console`** (`Console.tsx`), **`browser`** (`BrowserView.tsx`), **`flow`** (`FlowEditorView.tsx`) | Wire all P0 paper-code buttons in `HarnessRiverPanel`, `ImperiumInspector`, and `LudusSandbox`; remove dark `bg-zinc-900`/`bg-zinc-950` islands (`ImperiumInspector.tsx:427`, `FunGauge.tsx:16`); purge all emojis/dingbats in `ImperiumInspector`, `ChatTranscript`, `PlanPanel`, `LudusHud`, and `<canvas>` renderers; enable interactive `<Brush>` + drill-down on Dashboard Recharts widgets. |

---

## Feature Dependencies

```
[Unified radix-ui@1.8.1 + shadcn Primitives]
   ├──> RomanSelect / RomanSwitch / RomanPopover / RomanTabs
   │       └──> Replaces 28 raw <select> controls & native checkboxes
   └──> RomanSlider + Custom SVG RomanRotaryKnob
           └──> Replaces 5 <input type="range"> + powers Oratio VAD, Routing Weights, Imperium Slider

[Expanded Icons.tsx + lucide-react@^1.39.0 + Canvas Path2D Helpers]
   └──> Purges emojis/dingbats across 50 JSX files + 2 <canvas> renderers
           └──> Enables strict zero-emoji/dingbat gate in e2e/review/audits.ts (removing Imperium exemption)

[Honest Transport & Typed Navigation Guardrails]
   ├──> SurfaceViewKey union on onNavigate ──> Fixes HudPanels.tsx & HarnessRiverPanel.tsx dead links
   └──> t3Wave3Rpc.ts !backendAvailable() guard ──> Eliminates silent fake fallbacks in live Tauri sessions
           └──> Live Control Wiring (HarnessRiverPanel, ImperiumInspector, LudusSandbox, Mercatus, ContextWindowMeter)

[react-resizable-panels@4.22.1 + Recharts 3.8.1 <Brush> + Concept-Art Plates]
   └──> Dense Bento Re-Architecture (OratioStudioView, PopuliMeshBentoView, Catalog, Approvals, GSD, Mercatus)
           └──> Verified by CV Flywheel (cv-flywheel.spec.ts: contrast >= 4.5, 0 emojis, coverage >= 72%, 0 dead buttons)
```

---

## MVP Definition for Milestone v7.4

### Must Ship in v7.4 (Core Milestone Definition)
- [ ] **Zero Paper-Code / Broken Controls:** Fix all 6 P0 broken routes/RPC casts (`HudPanels`, `HarnessRiverPanel`, `ImperiumInspector`), wire all 11 client-only buttons/toggles (`Compact Context`, `Claim Yield`, `Sluice Gates`, `Verification Gate`, `timeWindow`, `Approve`, `modelSlider`, `Pin Context`, `Ludus Yield`, `mercatus_save_config`), and gate `t3Wave3Rpc.ts` demo fallbacks behind `!backendAvailable()`.
- [ ] **100% Live Gauges & Meters:** Remove every hardcoded magic ratio (`0.78`, `0.85`, `0.9`, `0.95`) and synthetic `ContextWindowMeter` slice multiplier (`0.18 / 0.32 / 0.28`); wire `onClick` drill-downs/filters onto `RomanBrassGauge` across headers.
- [ ] **Zero Emojis & Zero Unicode Dingbats:** Replace every raw emoji and Unicode symbol substitute across all 50 identified JSX files + `worldRenderer.ts` + `hydraulicNetwork.ts` with SVG `<Icon.*>` / `Path2D` graphics; remove the `[data-testid="urbs-imperium-inspector"]` exemption and expand `coreEmojiRe` in `e2e/review/audits.ts`.
- [ ] **shadcn + Tactile Brass Control Kit:** Add `radix-ui@1.8.1`, `react-resizable-panels@4.22.1`, and `cmdk@1.1.1`; ship `RomanRotaryKnob`, `RomanSelect`, `RomanSlider`, `RomanSwitch`, and interactive Recharts frames (`<Brush>` + visible axes), replacing all 28 raw `<select>` and 5 `<input type="range">` elements.
- [ ] **Bento Compaction & Concept-Art CV Flywheel:** Retire `CommandCardsView` on `oratio` and `populi` in favor of live Bento consoles; upgrade `catalog`, `harness-health`, `approvals`, `gsd`, `mercatus`, `vox-graph`, and master-detail views with resizable split panes, bespoke concept-art plates where appropriate, and automated Playwright CV Flywheel gates.

### Defer Post-v7.4
- **New Backend Daemon Subsystems:** Do not invent new Rust crates or network protocols in v7.4 — `crates/vox-gui/src/main.rs` already exposes >175 `#[tauri::command]` endpoints covering every UI control audited above.
- **Custom WebGL Shader Gauges:** Keep gauges and rotary knobs in crisp, accessible SVG + CSS metallic layers.

---

## Feature Prioritization Matrix

| Feature / Work Package | User Value | Implementation Cost | Priority |
|------------------------|------------|---------------------|----------|
| Fix broken `viewKey` routes (`HudPanels`, `HarnessRiverPanel`) & `ImperiumInspector` `vcsCheckpoint*` RPC casts | HIGH | LOW | **P1 (Wave 1)** |
| Wire live backend RPCs for `HarnessRiverPanel`, `ImperiumInspector`, `LudusSandbox` (`Pin Context`, `Yield`), `ContextWindowMeter`, and `t3Wave3Rpc.ts` honesty guards | HIGH | MEDIUM | **P1 (Wave 1)** |
| Expand `Icons.tsx` + Canvas `Path2D` helpers; purge all emojis & Unicode dingbats across 50 files; tighten `audits.ts` | HIGH | MEDIUM | **P1 (Wave 2)** |
| Install `radix-ui@1.8.1`; build `RomanRotaryKnob`, `RomanSelect`, `RomanSlider`, `RomanSwitch`; replace 28 `<select>` & 5 `<input type="range">` | HIGH | MEDIUM | **P1 (Wave 3)** |
| Hydrate all `RomanBrassGauge` ratios from live DTOs + wire `onClick` filters + upgrade Recharts widgets (`<Brush>`, axes, click drill-down) | HIGH | MEDIUM | **P1 (Wave 3)** |
| Install `react-resizable-panels@4.22.1` & `cmdk@1.1.1`; upgrade `Omnibar`, `Catalog`, `Policies`, `GSD`, `Approvals`, `Mercatus`, `HarnessHealth`, `VoxGraph` | HIGH | MEDIUM | **P1 (Wave 4)** |
| Build dedicated `OratioStudioView` & `PopuliMeshBentoView` + Concept-Art CV Flywheel (`cv-flywheel.spec.ts` dead-whitespace & live-control gates) | HIGH | HIGH | **P2 (Wave 5)** |

---

## Competitor & Reference Analysis

| Capability | Cursor / Windsurf | Linear / Raycast | Universal Audio / Teenage Engineering UI | Vox Axis v7.4 Approach |
|------------|-------------------|------------------|------------------------------------------|------------------------|
| **Command Palette** | Fast fuzzy palette, minimal domain facets | `cmdk` benchmark: instant keyboard facets & sub-actions | N/A | **`cmdk@1.1.1` inside `Omnibar.tsx`** preserving federated graph neighbor discovery (`vox_search_structural`) + SVG keycaps. |
| **Parameter Controls** | Plain HTML inputs / settings JSON | Clean Radix selects & switches | Precision rotary detent knobs with tick rings & instant readout | **`RomanRotaryKnob` (SVG brass chronometer)** for bounded weights/temp/VAD + **`RomanSelect`** (`radix-ui@1.8.1`) for model/tier pickers. |
| **Telemetry & Gauges** | Minimal token counter in footer | Crisp sparklines, dense Bento tables | Live VU meters, zero decorative dummy switches | **Clickable `RomanBrassGauge` dials + interactive Recharts `<Brush>` + empirical `ContextWindowMeter`** backed 100% by Rust Tauri commands. |
| **Iconography** | Codicons (monochrome SVG, 0 emojis) | Custom 1.5px stroke SVGs, 0 emojis | Engraved vector legends, 0 system font dingbats | **100% bespoke Romanesque `<Icon.*>` + `lucide-react` SVGs + Canvas `Path2D`**, enforced by Playwright `audits.ts`. |

---

## Sources

- **Live Vox Axis Codebase Inspection:**
  - Surface Registry & Decorators: [surfaceRegistry.generated.ts](crates/vox-gui/ui/src/generated/surfaceRegistry.generated.ts), [surfaceComponents.tsx](crates/vox-gui/ui/src/components/layout/surfaceComponents.tsx), [decoratorRegistry.ts](crates/vox-gui/ui/src/components/surfaces/decoratorRegistry.ts)
  - Rust Tauri Command Registry (175+ live commands): [main.rs](crates/vox-gui/src/main.rs#L190-L445)
  - Transport & Honesty Guards: [t3Wave3Rpc.ts](crates/vox-gui/ui/src/transport/t3Wave3Rpc.ts), [honestyScan.ts](crates/vox-gui/ui/src/components/surfaces/__guards__/honestyScan.ts)
  - CV Flywheel & E2E Audits: [cvFlywheel.ts](crates/vox-gui/ui/src/lib/cvFlywheel.ts), [audits.ts](crates/vox-gui/ui/e2e/review/audits.ts#L269-L281), [cv-flywheel.spec.ts](crates/vox-gui/ui/e2e/review/cv-flywheel.spec.ts)
- **Live Package Ecosystem Verification (`pnpm view` & official docs, verified 2026-11-13):**
  - `radix-ui@1.8.1` — Unified tree-shakeable Radix UI primitives with React 19 native ref support (shadcn/ui Tailwind v4 `new-york` standard).
  - `react-resizable-panels@4.22.1` — Native React 19 peer dependency (`^18.0.0 || ^19.0.0`), `<Group>` / `<Panel>` / `<Separator>` v4 layout API.
  - `cmdk@1.1.1` — Headless accessible command menu component compatible with React 19 + `pnpm` + Radix Dialog.
  - Installed workspace baseline (`crates/vox-gui/ui/package.json`): `react@19.2.8`, `tailwindcss@^4.3.3`, `recharts@^3.8.1`, `lucide-react@^1.39.0`, `dockview@6.6.1`.
