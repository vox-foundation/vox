# Orchestrator Skills, MCP Servers, `VoxMens` Spokes & `brPrompts` Forensic Audit

**Milestone:** `v12.6` (`skills-mcp-spokes-panel-v126`, Phase 712 / Slice 0)  
**Date:** 2026-12-25  
**Scope:** Read-only forensic inspection of live source code, contracts, skill roots, `~/dev/brPrompts`, and `Vox Axis` GUI components.

---

## Executive Summary

1. **Silent 21/45 Tier-1 skill truncation:** `build_system_prompt_with_skill` (`crates/vox-orchestrator-mcp/src/chat_tools/mod.rs:338`) calls `render_skill_catalog(&skill_entries, 24)`. Because **zero live producers** call `VoxDb::record_skill_reliability_observation` (`crates/vox-db/src/store/ops_skills.rs:7-10`), `reliability_scores` (`entity_type = 'skill'`) is empty and the catalog degrades to **strict alphabetical order**. Vendored Anthropic design skills (`algorithmic-art`, `brand-guidelines`, `canvas-design`, `claude-api`, `frontend-design`) occupy slots 1–7, silently dropping **21 of 45 skills** (#25–#45), including core GSD execution skills (`gsd-new-milestone`, `gsd-new-project`, `gsd-plan-phase`, `gsd-progress`, `gsd-ship`, `gsd-spec-phase`, `gsd-verify-work`) and `vox-graph`.
2. **Broken `.skill.md` / `.agents/skills` wiring:** `discover_external_skills()` (`crates/vox-plugin-host/src/external_skills.rs:38-45`) only accepts `<root>/<dir>/SKILL.md` where `dir == manifest.name`. Five skills in `crates/vox-skills/skills/superpowers/` (`antigravity-pipeline.skill.md`, `brainstorming.skill.md`, `deep-research.skill.md`, `delegate-gemini.skill.md`, `research.skill.md`) and all 30 `.skill.md` files in `crates/vox-skills/skills/gsd/` use `.skill.md` instead. On disk, `.agents/skills/` contains only `drive-task` (not a symlink to `crates/vox-skills/skills/superpowers/` as claimed in `GEMINI.md`).
3. **Brainstorming 5.2× content divergence:** `assets/skills/brainstorming/SKILL.md` is **10,697 B** (upstream `obra/superpowers`), while `crates/vox-skills/skills/superpowers/brainstorming.skill.md` is **2,055 B** (Vox adaptation with terminal handoff `gsd-spec-phase` / `gsd-plan-phase`).
4. **No unified `(Skill + Spoke + MCP)` lifecycle or VRAM LRU coordinator:** `LocalModelSupervisor` (`crates/vox-orchestrator-mcp/src/local_supervisor.rs:128-350`) tracks a single `RunningServe` process (`vox-ml-cli mens serve`) plus a `Vec<String>` of Ollama tags — zero LRU eviction, zero anti-thrash dwell hysteresis, zero pre-warming, and zero binding between skills, `VoxMens` LoRA spokes, and MCP servers.
5. **No `brPrompts` sync bridge:** Zero references to `brPrompts` exist anywhere under `crates/`, `docs/`, `contracts/`, or `scripts/`. Meanwhile `~/dev/brPrompts` already defines a rich faceted schema (`SCHEMA.md`: `when_to_use`, `do_not_use_when`, `core.md` + `overlays/` + `--budget`).
6. **GUI lacks live skill/MCP/spoke lifecycle controls in Chat:** `ContextWindowMeter.tsx` (`crates/vox-gui/ui/src/components/surfaces/Chat/ContextWindowMeter.tsx:3-10`) tracks only `system | kb | ast | history` slices (no `Active Skills`, `MCP Tool Schemas`, or `VoxMens` spoke residency). Skill management lives only on the separate `SkillsPluginsView.tsx` surface.

---

## 1. Skill Discovery, Indexing & Lookup Mechanics

| Stage | File & Line | Behavior | Gap / Doubt |
|---|---|---|---|
| Search roots | `crates/vox-config/src/paths.rs:296-309` | 9 ordered roots (workspace `.vox/skills`, `.cursor/skills`, `.agents/skills`, `.claude/skills` → home equivalents → `assets/skills`). First root wins on `id` collision. | Does not include `crates/vox-skills/skills/` or `~/dev/brPrompts/prompts/`. |
| Bare discovery | `crates/vox-plugin-host/src/external_skills.rs:26-74` | Walks immediate subdirectories for `SKILL.md`; skips if `dir_name != manifest.name`. | Ignores `.skill.md` files; skips nested category folders like `brPrompts/prompts/<category>/<slug>/`. |
| Boot hydration | `crates/vox-orchestrator-mcp/src/skills_hydrate.rs:11-31` | Installs discovered external skills into `Arc<SkillRegistry>` once at boot. | No live watch/reload, no overlay composition, no precedence filter (`GSD > superpowers`). |
| Builtin shim | `crates/vox-skills/src/builtins.rs:14-16` | Intentional no-op (`Ok(0)`). | Safe, but misleadingly still spawned in `server_state.rs:460`. |
| Exclusion filter | `crates/vox-orchestrator-mcp/src/chat_tools/mod.rs:103-114` | Single upstream `filter_excluded_skills()` drops session-excluded ids/names before Tier-1 rendering and pinning. | Session-scoped only; no per-skill trigger mode (`Auto-Trigger`, `Pinned On`, `Manual`, `Disabled`). |
| Tier-1 catalog | `crates/vox-orchestrator-mcp/src/chat_tools/skill_catalog.rs:456-494` | Sorts by `reliability_scores` (`entity_type = 'skill'`) desc, then alphabetical; caps at `24` (`mod.rs:338`) and `DESC_CAP = 1024` chars. | Silent alphabetical starvation drops 21/45 skills when `reliability_scores` is empty. |
| Pinned body | `crates/vox-orchestrator-mcp/src/chat_tools/skill_catalog.rs:498-512` | Injects full `SKILL.md` body capped at `PINNED_BODY_CAP = 32 KiB`. | Silently truncates `claude-api` (71.6 KiB) and `skill-creator` (33.2 KiB). |
| ChatARC shortlist | `crates/vox-orchestrator-mcp/src/chat_tools/skill_catalog.rs:195-315` | Composes skills + `TOOL_REGISTRY` + CLI catalog into top-`K` (`K <= 10`) lexical shortlist with `none` abstention. Gated behind `VOX_TURN_DECISION_PACKS` (`skill_catalog.rs:325`). | Default **OFF** in live turns; lexical substring scoring only (no GSD-primary precedence or brainstorm bridge). |
| Tier-2 tool load | `crates/vox-orchestrator-mcp/src/skills_tools.rs:247-273` | `vox_skill_use { id }` returns full body and mutates global `state.active_skill_id`. | Global mutable `active_skill_id` has **no TTL, no turn lease, no phase-end unload, and no summary folding**. |
| Tool selection | `crates/vox-orchestrator-mcp/src/llm_bridge/tool_selection.rs:163-204, 224` | Filters `TOOL_REGISTRY` (330 tools) by permission → lane → active skill allowlist → prefix exclusion → pin hoist → BM25/spoke rank → cap (`DEFAULT_MAX_TOOLS = 40`, `DEFAULT_RANKED_MAX_TOOLS = 20`). | Skill allowlist reads global `active_skill_id`, not scoped turn/phase leases. |
| MCP lazy groups | `crates/vox-orchestrator-mcp/src/external_mcp.rs:350-450` | `LazyMcpGroupRegistry` provides `vox_list_mcp_servers` / `vox_list_mcp_tools` / `vox_call_mcp_tool` with BLAKE3 `tools/list` pinning and egress allowlist. | External MCP groups are disconnected from skill activation manifests and ContextWindowMeter token breakdown. |

---

## 2. Active Skill Inventory & `GSD` vs. `Superpowers` vs. `brPrompts` Overlap

### Source Counts
- **`assets/skills/` (45 dirs, 225,791 B total `SKILL.md`):**
  - `30` `gsd-*` skills (`gsd-add-tests` .. `gsd-verify-work`)
  - `1` `brainstorming` (`10,697 B`, upstream `obra/superpowers`)
  - `12` Anthropic Apache-2.0 skills (`algorithmic-art`, `brand-guidelines`, `canvas-design`, `claude-api`, `frontend-design`, `internal-comms`, `mcp-builder`, `skill-creator`, `slack-gif-creator`, `theme-factory`, `web-artifacts-builder`, `webapp-testing`)
  - `2` Vox-native skills (`browser-research`, `vox-graph`) — **missing from `assets/skills/SOURCES.toml`**
- **`crates/vox-skills/skills/gsd/` (30 `.skill.md` files, 34,970 B total):** mirrors `assets/skills/gsd-*/SKILL.md` in `.skill.md` format (ignored by `discover_external_skills`).
- **`crates/vox-skills/skills/superpowers/` (5 `.skill.md` + 1 `SKILL.md`, 16,986 B total):**
  - `antigravity-pipeline.skill.md` (3,815 B)
  - `brainstorming.skill.md` (2,055 B — Vox adaptation pointing to `gsd-spec-phase` / `gsd-plan-phase`)
  - `deep-research.skill.md` (2,749 B)
  - `delegate-gemini.skill.md` (3,933 B)
  - `research.skill.md` (1,407 B)
  - `nushell-structured-shell/SKILL.md` (3,027 B)
- **`.agents/skills/` (1 dir):** `drive-task` only.
- **`~/dev/brPrompts/prompts/` (14 markdown files, 67,043 B total, branch `main`, ahead 1, clean working tree):**
  - Planning: `execute-reviewed-plan.md` (6,792 B), `grill-plan-stress-test.md` (16,545 B)
  - Code review: `post-execution-code-review.md` (6,134 B), `review-fix-executed-plan.md` (18,886 B)
  - Agent config invariants: `fix-forward-no-revert.md`, `llm-single-funnel.md`, `no-invented-data.md`, `no-money-commands.md`, `coolify-agent-runbook.md`, `self-hosted-ci-runners.md`, `README.md`
  - Agent system: `antigravity-senior-dev-persona.md`
  - Templates: `prompt-template.md`, `system-prompt-template.md`

### Trigger Collision & Precedence Matrix

| Intent / Trigger | GSD Skill (Primary) | Superpowers / brPrompts Overlap | Resolution Required (Phase 713) |
|---|---|---|---|
| Project / milestone planning | `gsd-new-project`, `gsd-new-milestone`, `gsd-plan-phase` | `superpowers:writing-plans`, `brPrompts:execute-reviewed-plan`, `brPrompts:grill-plan-stress-test` | **Shadow** overlapping `superpowers` planning skills; `GSD` owns roadmap/plans; `brPrompts` review prompts attach as optional post-plan overlays. |
| Slice / phase execution | `gsd-execute-phase`, `gsd-quick`, `gsd-fast`, `gsd-autonomous` | `superpowers:executing-plans`, `superpowers:subagent-driven-development`, `superpowers:dispatching-parallel-agents` | **Shadow** overlapping `superpowers` execution skills; `GSD` owns wave execution. |
| Verification / review | `gsd-verify-work`, `gsd-code-review`, `gsd-audit-fix`, `gsd-validate-phase` | `superpowers:verification-before-completion`, `superpowers:requesting-code-review`, `brPrompts:post-execution-code-review`, `brPrompts:review-fix-executed-plan` | `GSD` owns gate sequencing; code-review prompts compose as checklists inside `gsd-code-review`. |
| Creative / underspecified design | *(none — upstream)* | `brainstorming` (`assets/skills/brainstorming/SKILL.md` vs `vox-skills/skills/superpowers/brainstorming.skill.md`) | **Preserve `brainstorming`** as first-class pre-GSD upstream skill; emit structured `BrainstormHandoff` feeding `gsd-new-milestone` / `gsd-spec-phase` / `gsd-plan-phase`. |
| Research | `gsd-explore` | `deep-research.skill.md`, `research.skill.md`, `browser-research` | Keep `research`/`browser-research` scoped as tool-backed research helpers under `gsd-explore`. |

### Alphabetical Tier-1 Starvation Evidence (`mod.rs:338`, cap = 24)
With `reliability_scores` empty, slots 1–24 are consumed by `algorithmic-art` through `gsd-mvp-phase`. **Dropped silently on every cold turn (21/45 = 46.7%):**
`gsd-new-milestone`, `gsd-new-project`, `gsd-next`, `gsd-pause-work`, `gsd-phase`, `gsd-plan-phase`, `gsd-progress`, `gsd-quick`, `gsd-resume-work`, `gsd-ship`, `gsd-spec-phase`, `gsd-validate-phase`, `gsd-verify-work`, `internal-comms`, `mcp-builder`, `skill-creator`, `slack-gif-creator`, `theme-factory`, `vox-graph`, `web-artifacts-builder`, `webapp-testing`.

---

## 3. Context-Width Footprint Baseline (Bytes & Estimated Tokens @ 4 chars/tok)

| Surface / Artifact | Raw Bytes | Est. Tokens | Loaded Today | Problem |
|---|---:|---:|---|---|
| `AGENTS.md` (workspace policy) | 12,089 B | ~3,022 tok | Host harness | Always-loaded base policy |
| `assets/skills/` all 45 `SKILL.md` bodies | 225,791 B | ~56,448 tok | If eagerly expanded | Huge bloat (`claude-api` alone = 71,590 B / ~17,898 tok) |
| Top-24 Tier-1 catalog (`DESC_CAP = 1024`) | up to 24,576 B + header | up to ~6,200 tok | Every chat turn | High base tax for long descriptions; worst-case 64 skills = ~16k tok (`skill_catalog.rs:451`) |
| Single pinned skill (`PINNED_BODY_CAP = 32 KiB`) | up to 32,768 B | up to ~8,192 tok | While pinned | No TTL/unload; truncates `claude-api` & `skill-creator` |
| `crates/vox-skills/skills/gsd/` (30 files) | 34,970 B | ~8,743 tok | Duplicate of `assets/skills/gsd-*` | Dual source-of-truth drift risk |
| `brPrompts/prompts/` (14 files) | 67,043 B | ~16,761 tok | Not hydrated | Zero sync bridge |
| `TOOL_REGISTRY` (`330` tools, `tool_selection.rs:5`) | ~330 schemas | very high un-capped | Capped to `40` (`DEFAULT_MAX_TOOLS`) / `20` (`DEFAULT_RANKED_MAX_TOOLS`) | Good tool cap, but `active_skill_id` lacks lease lifecycle |

**Target after Phase 713 (Tier-0 / Tier-1 Lazy Lifecycle):**
- Tier-0 ultra-compact manifest (`name | 1-line trigger | precedence badge`): `<= 80 chars/skill` → 45 skills = `<= 3,600 chars` (**~900 tok**, down **~85%** from worst-case 6,200 tok and **~98.4%** vs. eager 56.4k tok), **zero silently dropped GSD skills**, byte-stable for KV prefix caching.
- Tier-1 active leases hydrate only matched/pinned skill bodies + required MCP schemas with explicit TTL/turn caps and fold to a 1-line checkpoint on phase completion or budget pressure.

---

## 4. `VoxMens` Spoke & MCP Lifecycle Reality

- **`LocalModelSupervisor`** (`crates/vox-orchestrator-mcp/src/local_supervisor.rs:128-350`):
  - Owns one `RunningServe` (`vox-ml-cli mens serve` on `:11435` avoiding `:11434`).
  - Tracks `warmed_ollama_models: Arc<Mutex<Vec<String>>>` and `active_turn_count: AtomicUsize`.
  - Serializes `hot_swap(target_model, backend)` via `hot_swap_mutex`, drains turns up to 10 s, shuts down previous runtime, polls `read_free_memory()` up to 5 s, starts next runtime.
  - **Missing:** Multi-spoke LRU cache, unified-memory pressure eviction threshold, anti-thrash dwell hysteresis, predicted spoke pre-warming, and binding to `(Skill + Optional VoxMens Spoke + Required MCP Servers)`.
- **Spoke scope policy SSOT:** `contracts/mens/spoke-scope-policy.v1.yaml` already defines:
  - `canonical_active`: `vox-lang`, `harness`, `vox-arch`, `oratio`
  - `experimental_gated`: `ui-interop`, `predict`
  - `forbidden`: `css`, `tailwind`, `sql`, `openapi`, `dockerfile`, `tauri-json`, `mermaid`, `visus-vlm`
  - Serving backends: `oMLX (:8000/v1)`, `vLLM`, `SGLang`, `llama.cpp`, `CandleNative (:11435)`, `PopuliMesh`, `Ollama (:11434 fallback)` with **1 Apple Silicon Metal GPU job at a time**.
- **MCP lifecycle:** `LazyMcpGroupRegistry` (`external_mcp.rs:350`) supports BLAKE3 `tools/list` pinning and egress allowlists, but does not tie server hydration/unloading to active skill leases or report schema token counts into `ContextWindowMeter`.

---

## 5. `Vox Axis` Chat Tab & Capabilities Surfaces

- `ChatSurface.tsx`: hosts dockable `dockview` panels (`transcript`, `executionRail`, `todos`, plus opt-in panels including `skills`).
- `ChatExecutionRail.tsx`: houses `ContextWindowMeter`, session context pins, posture, spend, and CV flywheel receipt — **no collapsible Capabilities & Skills section yet**.
- `ContextWindowMeter.tsx:3-10`: `ContextSliceKey = 'system' | 'kb' | 'ast' | 'history'` — needs `skills` and `mcp` segments + live `VoxMens` spoke residency display.
- `SkillsPluginsView.tsx`: standalone surface calling `vox_skill_list`, `vox_plugin_list`, `vox_skill_discover`, `vox_skill_add` — no trigger mode toggles (`Auto-Trigger`, `Pinned On`, `Manual / Slash Only`, `Disabled`), no overlay editor, no usefulness badges, no `brPrompts` sync status, no spoke/MCP unload controls.

---

## 6. Gap-to-Phase Mapping

| Gap | Target Phase | Verification |
|---|---|---|
| GSD-primary precedence + `brainstorming` handoff contract | Phase 713 (Slice 1) | Unit tests proving `GSD > superpowers`, `brainstorming` upstream, `BrainstormHandoff` round-trip |
| Tier-0 compact manifest (no silent 24-cap drop) + Tier-1 leases & folding | Phase 713 (Slice 1) | Byte-stable prefix test + token reduction assertion + TTL/pressure/manual unload tests |
| `(Skill + Spoke + MCP)` routing manifest honoring `spoke-scope-policy.v1.yaml` | Phase 714 (Slice 2) | Rejects all 8 forbidden spokes; maps canonical active spokes |
| VRAM-aware spoke LRU + anti-thrash hysteresis + distillation trace logger | Phase 714 (Slice 2) | Deterministic thrash/eviction/classification tests |
| Skill outcome telemetry (`reliability_scores`) + `vox skill eval` A/B + tweak proposals | Phase 714 (Slice 2) | Unit tests for pass/revert/delta scoring and tweak emission |
| Bidirectional `brPrompts` lockfile sync + `SCHEMA.md` ↔ `SKILL.md` adapter + overlays | Phase 715 (Slice 3) | Lossless round-trip + conflict + overlay composition tests |
| Dockable/collapsible Chat-Tab Capabilities Panel + upgraded `ContextWindowMeter` | Phase 716 (Slice 4) | Vitest + `tsc` + anti-slop zero-emoji/tooltip checks |
