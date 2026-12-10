---
title: "Clutch-Aware In-Chat Automatic CV Flywheel & Routing SSOT (2026)"
description: "Specifies the configurable three-stage computer-vision flywheel wired into Chat turns, scaling inspection passes and VLM routing by Loquela clutch, mode, and risk knobs."
category: "Architecture SSOTs"
status: "current"
domain: "orchestration"
topic: "model-routing"
authorship: "llm-generated"
authorship_model: "gemini-4-carbon"
training_eligible: false
---

# Clutch-Aware In-Chat Automatic CV Flywheel & Routing SSOT (2026)

<!-- kb:summary -->
This document specifies the clutch-aware, configurable automatic computer-vision flywheel integrated directly into the Vox Chat execution loop and Loquela composer. It unifies existing browser DOM audits, RGBA Sobel and contrast analyzers, SHA-256 cached visus_review vision critiques, and Axis Drive automation into a zero-waste three-stage cascade. Users and agents control depth through explicit cv_mode and cv_max_passes knobs coupled to the free, efficiency, balanced, and genius clutches, surfacing live pass receipts, before-and-after inspection loupes, and Auto-DPO visual repair training labels in Chat.
<!-- /kb:summary -->

## Design Principle: Best of All Worlds, Zero Duplicate Flywheels

Vox already owns four mature visual verification subsystems that today operate disconnectedly:

1. **Compile-Time WebIR Gate:** `crates/vox-codegen/src/web_ir/` (`EmissionProfile::web_ir_as_diagnostics`).
2. **Browser DOM & Pixel CV Core:** `crates/vox-gui/ui/src/lib/cvFlywheel.ts` (`computeRgbaFrameCvMetrics`, `computeRgbaMotionDeltaPct`, `evaluateGuiSurfaceRubric`, `runUniversalCvFlywheelPass`) + `e2e/review/audits.ts` (`auditDomQualityInPage`, `auditIconsInPage`, `auditOverflowInPage`) + `e2e/review/vlmVisionFlywheel.ts` (`evaluateVlmSurfaceCritique`).
3. **SHA-256 Cached VLM Review Binary:** `crates/vox-orchestrator-mcp/src/visus_review/mod.rs` (`decide_status`, `parse_defect_report`, `parse_ux_report`, `CACHE_SCHEMA_VERSION`).
4. **Live Agent Loop & Repair Cascade:** `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop.rs`, `lifecycle_hooks.rs`, `zero_paper_and_ratchet.rs`, and `vox-plugin-browser` / `AxisDrive` (`contracts/gui/axis-drive.v1.yaml`).

Instead of inventing a second CV pipeline for Chat, `v11.0` promotes those shared engines into an **automatic, clutch-scaled, bounded 3-stage cascade** triggered inside `agent_loop.rs` (`PostToolBatch` / `Stop` hooks) whenever an agent creates or edits a UI artifact (`.vox`, `.svelte`, `.tsx`, `.css`, or token contracts).

```vox-diagram
graph {
    direction: right
    node Edit: "Agent UI Edit (.vox / .svelte / .tsx)"
    node Policy: "Resolve (clutch, mode, risk, cv_mode, cv_max_passes)"
    node Stage0: "Stage 0: VUV v2 Compile Gate (0 tokens, <20ms)"
    node Stage1: "Stage 1: Headless DOM + Axe + RGBA Sobel (<400ms, 0 LLM tokens)"
    node Digest: "<250-token Repair Directive -> agent_loop"
    node Stage2: "Stage 2: sha256 Cache Check -> visus_review VLM"
    node Escalate: "Pass 2..N Escalation + Motion/Tab Sweep"
    node Receipt: "ChatCvFlywheelReceipt + TRACE-04 DPO Label"
    Edit -> Policy
    Policy -> Stage0
    Stage0 -> Digest
    Stage0 -> Stage1
    Stage1 -> Digest
    Stage1 -> Stage2
    Stage2 -> Escalate
    Escalate -> Digest
    Stage2 -> Receipt
}
```

---

## Configurable Knobs Across Contracts, Transport, and Loquela

Every control follows the single-seam contract established in `v2.3` (`contracts/gui/drive-console.v1.yaml`, `contracts/gui/axis-drive.v1.yaml`, `crates/vox-gui/ui/src/lib/buildChatTurn.ts`, and `crates/vox-orchestrator-mcp/src/chat_tools/chat/`):

| Knob | Values | Default | Ownership & Sync |
|---|---|---|---|
| `cv_mode` | `off \| auto \| dom \| vlm \| deep_audit` | `auto` | Added to `CHAT_TURN_KEYS` (`buildChatTurn.ts`), `drive-console.v1.yaml`, `axis-drive.v1.yaml` `set_keys`, and session posture (`get/set_session_chat_posture`) |
| `cv_max_passes` | `0..=5` (`Option<u8>`) | Derived from `clutch` (when `None`) | Explicit override in Loquela flywheel popover (`1..5` stepper) or Axis Drive (`set cv_max_passes=3`) |
| `cv_viewports` | Derived preset or explicit list | Derived from `clutch` | `1440x900` (`free`/`efficiency`), `900x600 + 1440x900` (`balanced`), 4 desktop + mobile (`genius`) |
| `cv_themes` | Subset of `[arcane, slate, high-contrast]` | Derived from `clutch` | Active theme (`free`/`efficiency`), `arcane + slate` (`balanced`), all 3 (`genius`) |

### `cv_mode` Semantics

- **`off`:** Runs Stage 0 VUV v2 compile check only (`0` browser launches, `0` vision tokens).
- **`auto` (Recommended Default):** Resolves full behavior from the active `clutch`, `mode` (`plan | act | verify`), and `risk` (`high | moderate | low`).
- **`dom`:** Forces Stage 0 + Stage 1 deterministic DOM/Axe/RGBA checks on every UI edit with `0` vision LLM spend.
- **`vlm`:** Forces Stage 0 + Stage 1 + Stage 2 SHA-256 cached VLM critique regardless of clutch.
- **`deep_audit`:** Forces full `genius`-class multi-viewport, multi-theme, interactive tab/popover sweep, animation motion delta (`computeRgbaMotionDeltaPct`), and Concept-Art Q1–Q5 scoring.

---

## Clutch x Mode x Risk Power Resolution Matrix

The backend policy resolver (`resolve_cv_flywheel_policy`) deterministically maps `(clutch, mode, risk, cv_mode, cv_max_passes)` into execution parameters without LLM guesswork:

| `clutch` (`drive-console.v1.yaml`) | Default `cv_max_passes` | Stage 1 Scope (Zero Vision Spend) | Stage 2 Vision Model & Escalation Route | Extra Sweeps Enabled |
|---|---|---|---|---|
| **`free`** | `1` (`2` in `verify`) | `1440x900` active theme; full `audits.ts` + Axe + RGBA Sobel/Contrast | **Zero paid calls:** `Stage 1` only in `act`; local `oMLX` / `PopuliMesh` Qwen-VL in `verify` (`cv_mode=vlm` uses `free_floor` vision if available) | None |
| **`efficiency`** | `1` | `1440x900` active theme + compact `900x600` overflow probe | Single `sha256`-cached `TaskCategory::Visus` call via `oMLX` local VLM (if online) else `~anthropic/claude-haiku-latest` -> `~google/gemini-flash-latest` | Auto-captures Before/After RGBA deltas on touched route only |
| **`balanced`** | `2` | `900x600` + `1440x900` across dual themes (`arcane`, `slate`) | Fast cached VLM (`oMLX` VLM / `claude-haiku-latest` / `gemini-flash-latest`); escalates to `~anthropic/claude-sonnet-latest` if `0.78 <= score < 0.88` or Pass 1 fails convergence | Sub-tab click verification on touched surface |
| **`genius`** (or `deep_audit` / `risk=low` + `mode=verify`) | `3` (clamped `<= 5`) | `900x600`, `1280x800`, `1440x900`, `1920x1080` (+ `390x844` mobile if mobile target) across `arcane`, `slate`, `high-contrast` | Dual-pass critique: Fast VLM triage + `~anthropic/claude-opus-latest` (or `claude-sonnet-latest` per `visual_review_escalation`) on any residual defect or `vlmOverallScore < 0.94` | `computeRgbaMotionDeltaPct` animation liveness, full `discoveredSubTabLabels` & `discoveredPopoverTriggers` sweep, Concept-Art Q1–Q5 histogram similarity |

**Risk Posture Coupling:**
- `risk = high`: Allows auto-accepting converged passes (`visualAfterScore >= 0.88`, `0` hard DOM defects) without pausing Chat.
- `risk = moderate` (default): Auto-repairs up to `cv_max_passes`; emits a summary warning if score finishes between `0.85` and `0.90`.
- `risk = low`: Requires `0` `audits.ts` defects, `0` Axe serious/critical violations, and `vlmOverallScore >= 0.92` before `evaluate_stop_hook` permits turn completion; otherwise blocks or requests HITL review.

---

## Three-Stage Execution & Token-Saving Repair Loop

### Stage 0: Compile-Time VUV v2 Gate (`0` Tokens, `< 20ms`)

Runs immediately on `vox_write_file` / `vox_apply_structured_edit` / `vox_edit_file` when targeting `.vox` or UI templates. Any `web_ir_validate.*` or `vox/vuv/*` blocking error short-circuits browser launch and injects the exact compact `--for-llm` diagnostic + autofix span directly into the tool result.

### Stage 1: Deterministic Headless Browser / Axis Drive Gate (`0` LLM Tokens, `< 400ms`)

Only executes after Stage 0 passes:

1. Renders the changed surface in an isolated headless Chromium / Vite preview (or `AxisDrive` loopback view) with mock or live fixture state and frozen clock (`caret: "initial"`).
2. Runs `auditDomQualityInPage`, `auditIconsInPage`, `auditOverflowInPage`, Axe (`serious`/`critical`), and `computeRgbaFrameCvMetrics` (downsampled `0.25x` RGBA Sobel sharpness, BT.709 luminance contrast, Laplacian noise floor).
3. If **any** hard invariant fails (`outerOverflowPx > 0`, `clippedInteractiveCount > 0`, `overlappingControlPairs > 0`, `rawEmojiCount > 0`, `lightThemeContrastLeakCount > 0`, `axeViolations > 0`, etc.), Stage 1 **does not invoke a vision LLM**. Instead it serializes a **<250-token structured JSON repair digest** (metric name, offending selector/testId, expected bound, measured value, and `nextBootstrapDirectives`) as a `[HARNESS REPAIR INTERVENTION]` message in `agent_loop.rs`.

### Stage 2: SHA-256 Cached VLM Critique & Multi-Pass Convergence

Only executes when Stage 0 and Stage 1 are clean (zero deterministic DOM/Axe/RGBA defects):

1. Computes `screenshot_sha256` of the rendered surface PNG (`Before` frame captured before the turn's first edit, `After` frame captured after Stage 1 passes).
2. Checks `visus_review::decide_status(cache, view_key, fresh_sha, model_id, prompt_version)`. If `Cached`, reuses the stored verdict at **0 VLM tokens**.
3. If `New` or `Changed`, sends the compressed PNG (respecting `max_image_edge_px`) plus the compact Stage 1 metrics summary through `vox_actor_runtime::llm` (`TaskCategory::Visus`) to the resolved route (`oMLX` Qwen-VL / Haiku / Flash / Sonnet / Opus).
4. Evaluates `runUniversalCvFlywheelPass` (`visualBeforeScore`, `visualAfterScore`, `visualDelta`, `estimatedPsnrDb`, `flywheelConverged`).
5. If `!flywheelConverged` or VLM reports actionable visual hierarchy/materiality defects and `pass < cv_max_passes`, loops into repair pass `pass + 1` with `temperature = 0.1` and explicit VLM `actionableDirectives`. On the final pass, attaches `promoteToGoldenBaseline` eligibility.

---

## In-Chat UI & Continuous MENS Auto-DPO Flywheel

- **Turn Event Contract (`contracts/gui/turn-event-kinds.v1.json`):** Add `cv_flywheel_pass` and `cv_flywheel_verdict` events carrying `pass_number`, `max_passes`, `stage_reached` (`vuv | dom | vlm`), `model_id`, `cache_hit`, `visual_before_score`, `visual_after_score`, `psnr_db`, `defects_repaired`, and artifact-relative `before_png`/`after_png` paths.
- **Chat Surface Component (`<ChatCvFlywheelReceipt>`):** Renders inside `ChatTurnEventRow.tsx` and `ChatExecutionRail.tsx` as a compact collapsible Roman tablet showing pass progression (`Pass 1 -> 2`), a Before/After interactive wipe slider for visual inspection, and two direct operator actions: `+1 CV Pass` (runs one escalated `genius` pass on demand) and `Promote Baseline` (commits verified After frame + DOM metrics).
- **MENS `TRACE-04` Integration:** Whenever Stage 1 or Stage 2 detects a visual defect in Pass 1 that the agent resolves in Pass 2 (proven by `visualDelta > 0` and Stage 1 defect count dropping to `0`), the turn emits a `vox.trace_event.v1` `label` event pairing `(Pass 1 flawed code, Stage 1/2 repair directive) -> (Pass 2 verified code)` for `vox-lang` / `harness` DPO curation (admitted only under `v9.8` `HeldoutFirewall` + oracle verification).

---

## Verification Matrix

1. **Matrix & Contract Tests:** Unit tests in `vox-orchestrator-mcp` verifying all `4` clutches × `3` modes × `3` risks × `5` `cv_mode` values resolve deterministically (`cv_max_passes` bounds, `free` zero-paid-API guarantee, `genius` multi-theme/multi-viewport matrix).
2. **Zero-Waste Cache & Short-Circuit Tests:** Inject a Stage 0 VUV error and verify Stage 1/2 are never called (`0` browser spawns, `0` VLM calls); inject a Stage 1 `outerOverflowPx = 24` error and verify `<250`-token JSON repair triggers without calling VLM; verify identical `screenshot_sha256` hits `ReviewDecision::Cached` (`0` VLM tokens).
3. **Live Multi-Pass Self-Repair E2E:** Seed a broken `.vox` / `.svelte` layout fixture in a Chat turn via `AxisDrive` (`cv_mode=vlm`, `cv_max_passes=2`), observe Pass 1 failure → repair directive → Pass 2 convergence → `<ChatCvFlywheelReceipt>` rendered in `ChatTurnEventRow.tsx` with non-empty `before_png`/`after_png`.
