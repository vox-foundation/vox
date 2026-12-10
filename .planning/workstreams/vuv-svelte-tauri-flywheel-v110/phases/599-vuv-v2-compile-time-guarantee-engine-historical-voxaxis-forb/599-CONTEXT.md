# Phase 599: VUV v2 Compile-Time Guarantee Engine & Historical VoxAxis Forbidden Corpus - Context

**Gathered:** 2026-12-06
**Status:** Ready for execution
**Workstream:** `vuv-svelte-tauri-flywheel-v110`

<domain>
## Phase Boundary

Turn every historical VoxAxis runtime defect recorded in `crates/vox-gui/ui/e2e/review/audits.ts` (`GuiDomAuditMetrics`) into a blocking compile-time WebIR validation guarantee across desktop (`Target::TypeScript`, `Target::RustTauri`, upcoming `Target::SvelteTs`) and mobile (`vox-rn-codegen`), backed by `>= 25` new `.vox` regression fixtures under `examples/forbidden/`. Covers `VUV2-01` through `VUV2-06`.

</domain>

<decisions>
## Implementation Decisions

### Sign-offs (auto-accepted per SSOT + A1/A3)
- Reference SSOT: `docs/src/architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md`.
- Preserve byte-identical TSX/snapshot outputs for valid programs by stripping all analysis-only `data-vox-*` shadow attributes inside `is_analysis_only_attr` (`crates/vox-codegen/src/web_ir/emit_tsx.rs`).
- Update `examples/golden/ref_syntax.vox` and `docs/src/reference/ref-syntax.md` (`// ANCHOR: functions`) in lockstep so golden corpus stays clean under VUV v2 interactive totality (`vox/vuv/paper-control`).
- Keep legacy unit-test orphan-node fixtures passing by walking `module.view_roots` for VUV v2 passes.
- No git commits/adds during execution (`00-core.md` Rule 6).

</decisions>
