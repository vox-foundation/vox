# Pitfalls Research: Milestone `v11.0` (`vuv-svelte-tauri-flywheel-v110`)

**Researched:** 2026-12-06

## 1. Svelte 4 / Tauri v1 LLM Drift
- **Pitfall:** Frontier and local models trained on 2023–2024 data emit Svelte 4 (`export let`, `$: reactive`, `createEventDispatcher`, `<slot>`) or Tauri v1 (`@tauri-apps/api/tauri`, `tauri.conf.json` v1 `allowlist`).
- **Prevention:** `Target::SvelteTs` deterministically emits Svelte 5/6 runes (`$props`, `$derived`, `{#snippet}`) and Tauri v2 (`@tauri-apps/api/core`, `capabilities/*.json`), verified by `svelte-check` + `cargo check`. Any `ui-interop` corpus is filtered against Svelte 4 / Tauri v1 tokens.

## 2. Portal & Focus-Restore Traps
- **Pitfall:** Inline `position: fixed` modals break inside `transform`/`overflow: hidden` Bento cards; hotkey-opened dialogs without a trigger drop focus to `document.body` (recorded in project memory).
- **Prevention:** VUV v2 lowers `modal`/`drawer`/`toast`/`popover`/`sheet` through real portal roots with deterministic opener-focus capture/restore.

## 3. Multi-Theme Contrast & OKLCH Leaks
- **Pitfall:** Fixing contrast in Carrara light (`arcane`) often introduces invisible cream-on-white or unreadable slate-on-dark in `slate`/`high-contrast`, or leaks raw `oklch()` / `#38bdf8` sky-blue onto brass frames.
- **Prevention:** `validate_palette_matrix` checks all 4 themes simultaneously and bans raw digital hues outside `terminal_well`.

## 4. `oMLX` vs Candle-Metal GPU Contention
- **Pitfall:** Launching Candle QLoRA training (`vox-ml-cli`) while `oMLX` holds Unified Memory causes Apple Silicon Metal OOM or MPS watermark crashes.
- **Prevention:** `vox-ml-cli` preflights `oMLX` active GPU residency (`1` Metal GPU job at a time) and releases/unloads before training or eval begins.

## 5. Paper Code, Vacuous Tests, and False-Positive CV Flywheel Spend
- **Pitfall:** Writing stub UI components with no-op handlers (`() => {}`), tests that pass via mocks when production wiring is missing, or burning VLM tokens on layout bugs that DOM bounds already catch.
- **Prevention:** `vox/vuv/paper-control` compiler error, `zero_paper_and_ratchet`, Stage 0/Stage 1 `<250`-token short-circuit before Stage 2 VLM, and `HeldoutFirewall` digests frozen before any `v11.0` corpus build.
