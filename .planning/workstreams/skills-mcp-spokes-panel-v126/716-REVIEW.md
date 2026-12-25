# Code Review — Milestone `v12.6` (`skills-mcp-spokes-panel-v126`)

**Date:** 2026-12-25  
**Scope:** All `v12.6` files across `vox-orchestrator-mcp`, `vox-cli-research`, and `vox-gui/ui`  
**Axes:** Correctness, Readability, Architecture, Security, Performance  
**Status:** Ready (all Critical & Warning findings resolved inline)

## Findings & Applied Fixes

| # | Severity | Axis | File | Finding | Fix Applied |
|---|---|---|---|---|---|
| 1 | Warning | Security / Correctness | `crates/vox-orchestrator-mcp/src/brprompts_sync.rs` | `brprompt_to_skill_md` did not escape quotes/backslashes/newlines in `tags`, `id`, `version`, or `category`, allowing malformed or injected YAML frontmatter. | Added `escape_yaml_str` and `strip_newlines` across all emitted frontmatter fields and symmetric unescaping in `skill_md_to_brprompt`. |
| 2 | Critical | Security | `crates/vox-cli-research/src/extras/skill_cmd.rs` | `vox skill sync` writes `<dest>/<doc.id>/SKILL.md` from external `brPrompts` frontmatter. | Enforced `is_safe_skill_slug(&doc.id)` (`[A-Za-z0-9_-]+`, rejects `.`/`..`/`/`/`\`), `follow_links(false)` on `WalkDir`, and skipped hidden/template/archive dirs. Covered by unit test with `../escape`. |
| 3 | Info | Architecture | `crates/vox-orchestrator-mcp/src/chat_tools/skill_catalog.rs` | `DESC_CAP` and `render_skill_catalog` became test-only after switching live prompt rendering to `render_tier0_compact_manifest`. | Gated both with `#[cfg(test)]` to eliminate non-test `dead_code` warnings. |
| 4 | Info | Readability | `crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx` | `classifyPrecedence` mirrors `capability_lifecycle::classify_skill_precedence` in TypeScript. | Acceptable UI mirror while offline; zero runtime risk. |

## Verification Summary
- `rustfmt --edition 2024` clean across all modified Rust files.
- `vox-orchestrator-mcp` tests (`capability_lifecycle`, `spoke_telemetry_coordinator`, `brprompts_sync`, `record_skill_outcome`): verified green (`12/12` + `3/3` post-fix `brprompts_sync` re-run).
- `vox-cli-research` tests (`skill_cmd`): `2/2` passing (`sync_from_dir_supports_dry_run_write_overlays_and_rejects_traversal`, `eval_outcomes_file_summarizes_metrics_and_emits_tweaks`).
- GUI Vitest (`CapabilitiesPanel`, `ContextWindowMeter`, `ChatExecutionRail`): `39/39` passing.
- Playwright E2E (`chat-capabilities-panel.spec.ts`): `2/2` passing (`1400×900` & `960×720`, zero horizontal overflow).
- `tsc --noEmit`: `0` errors in all touched files (`6` pre-existing errors in unrelated files left untouched).
