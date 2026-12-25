# Requirements: Orchestrator Skill/MCP/VoxMens Spoke Lifecycle, GSD-Primary Precedence, Telemetry & Chat-Tab Capabilities Panel (`v12.6`)

**Workstream:** `skills-mcp-spokes-panel-v126`  
**Phases:** `712–716`  
**Created:** 2026-12-25

## Audit & Baseline (`AUDIT`)

- [x] **AUDIT-01**: Forensic audit documents exact `file:line` skill discovery, indexing, matching (`ChatARC`, `render_skill_catalog`, `discover_external_skills`, `hydrate_external_skills`), injection, and scoping across orchestrator turns and sub-agents.
- [x] **AUDIT-02**: Active skill inventory maps GSD, `superpowers`, `vox`-native (`assets/skills/`), and `~/dev/brPrompts/prompts/` — explicitly identifying trigger collisions, conflicting instructions, and dead/unused skills.
- [x] **AUDIT-03**: Exact byte/char/BPE-estimate token footprint measured for cold-start vs. multi-turn sessions (`VOX.md`, `MEMORY.md`, Tier-1 24-skill catalog, `PINNED_BODY_CAP`, `TOOL_REGISTRY` vs. capped 20/40 schemas, `LazyMcpGroupRegistry`).
- [x] **AUDIT-04**: `VoxMens` spoke (`LocalModelSupervisor`, `spoke-scope-policy.v1.yaml`, `oMLX`, `CandleNative`, mesh) and external MCP lifecycle reality documented in `.planning/skills-audit/ORCHESTRATOR_SKILLS_AND_SPOKES_AUDIT.md` and `docs/src/architecture/orchestrator-skills-mcp-spokes-ssot-2026.md`.

## GSD-Primary Precedence & Brainstorm Bridge (`PREC`)

- [x] **PREC-01**: Deterministic routing precedence enforces `GSD > superpowers` for project/milestone initialization, research, roadmapping, atomic slice execution, and verification — shadowing overlapping `superpowers` planning/execution skills without breaking skill discovery.
- [x] **PREC-02**: `brainstorming` is preserved as a first-class pre-GSD upstream skill eligible for activation on creative/underspecified design requests.
- [x] **PREC-03**: Completed brainstorm outputs produce a structured handoff contract (`BrainstormHandoff`) that feeds directly into GSD milestone/phase initialization without re-interviewing from scratch.

## 3-Tier Context-Width Governance & Lifecycle (`CTX`)

- [x] **CTX-01**: Tier-0 compact manifest keeps ultra-compact trigger metadata in base context (byte-stable, KV-prefix-safe) while deferring full `SKILL.md` bodies, auxiliary files, and verbose MCP JSON tool schemas until matched or pinned.
- [x] **CTX-02**: Tier-1 active skills and hydrated MCP toolsets attach explicit turn/phase leases with TTL and remaining-budget tracking.
- [x] **CTX-03**: Active leases automatically unload or fold to a 1-line summary checkpoint when a phase completes, when token pressure crosses configurable thresholds, or when toggled off manually.
- [x] **CTX-04**: Automated unit tests prove prefix KV-cache stability across turns and measurable token-width reduction between flat eager loading and Tier-0/Tier-1 lazy loading.

## VoxMens Spoke Coordination (`SPOKE`)

- [x] **SPOKE-01**: Unified routing manifests bind `(Skill + Optional VoxMens LoRA Spoke + Required MCP Servers)` while strictly honoring `contracts/mens/spoke-scope-policy.v1.yaml` (never routing forbidden spokes).
- [x] **SPOKE-02**: VRAM/unified-memory-aware spoke hot-swap coordinator supports pre-warming predicted spokes, LRU eviction / clean unload on domain switches, and anti-thrash hysteresis across concurrent tasks.
- [x] **SPOKE-03**: High-token, high-frequency prompt skills and successful trajectory traces log structured distillation candidates flagged as `distill_candidate`, `prompt_only`, or `deterministic_code`.

## Empirical Skill Telemetry & A/B Evaluation (`TELEM`)

- [x] **TELEM-01**: Live producer writes populate `VoxDb` `reliability_scores` (`entity_type = 'skill'`) alongside outcome telemetry: false/missed triggers, token overhead added, first-try compile/test pass rate, retry/revert signals (`jj abandon`/undo/edit override), and wall-clock delta. *(Core aggregation in `spoke_telemetry_coordinator.rs` + live `skills_tools::record_skill_outcome` producer verified against `VoxDb`.)*
- [x] **TELEM-02**: Repeatable shadow / A/B harness (`vox skill eval`) compares tasks with vs. without candidate skills (or `GSD` vs. adapted hybrids) without leaking live paid API calls. *(Verified: `vox skill eval` CLI subcommand + `eval_outcomes_file` unit test passing.)*
- [x] **TELEM-03**: Tweak-surfacing engine emits concrete `vox`-specific and general cross-repo prompt improvement proposals when a skill exhibits friction, verbosity, or failure loops.

## Bidirectional `brPrompts` Integration (`SYNC`)

- [x] **SYNC-01**: Lockfile-tracked `vox skill sync` bridge syncs deterministically against sibling `~/dev/brPrompts` (or configured git URL) with conflict detection and zero dirtying of unrelated files. *(Verified: `vox skill sync` CLI subcommand + `sync_from_dir` dry-run/write/traversal unit test passing.)*
- [x] **SYNC-02**: Schema adapter translates cleanly round-trip between `brPrompts/SCHEMA.md` frontmatter (`when_to_use`, `do_not_use_when`, `facets`/`overlays`) and `agentskills.io` `SKILL.md` format.
- [x] **SYNC-03**: Portable upstream skills stay separated from `vox`-specific overlays under `.vox/skills/overlays/`, with diff preview and CLI/service promotion of battle-tested tweaks back to `brPrompts`. *(Verified: `compose_with_overlay`, `extract_portable_for_upstream_promotion`, and `vox skill sync` overlay composition passing.)*

## Chat-Tab Capabilities Panel (`UI`)

- [x] **UI-01**: Dockable Chat-Tab Capabilities Panel + collapsible section in `ChatExecutionRail` expose active, available, and shadowed skills (`GSD` primary, `Brainstorm` upstream, `brPrompts` sync status), connected MCP servers, and active `VoxMens` spokes. *(Mounted collapsed in `ChatExecutionRail.tsx` with guarded live `vox_skill_list` / `vox_list_mcp_servers` / `vox_local_model_status` / `vox_gui_preference_set` / `vox_local_model_down` IPC wiring.)*
- [x] **UI-02**: Upgraded `ContextWindowMeter` renders real-time segmented token breakdown (`Conversation` / `Active Skills` / `MCP Tool Schemas` / `System`) plus live `VoxMens` spoke residency.
- [x] **UI-03**: Inline Edit / Customize / Fork Overlay editor manages instructions and trigger rules (`Auto-Trigger`, `Pinned On`, `Manual / Slash Only`, `Disabled`, domain/repo scope filters), displays empirical usefulness badges, and offers 1-click unload/evict controls.
- [x] **UI-04**: Strict anti-slop & accessibility compliance (zero Unicode emojis, zero spillover button clouds on narrow split widths, zero unexplained internal jargon, plain-English **What it is** & **Why it exists** tooltips) verified by Vitest (`39/39`), `tsc --noEmit` (`0` errors in modified files), and Playwright E2E (`chat-capabilities-panel.spec.ts` `2/2` at `1400x900` & `960x720`).

## Traceability

| REQ-ID | Phase | Status |
|---|---|---|
| AUDIT-01..04 | Phase 712 (Slice 0) | Complete |
| PREC-01..03 | Phase 713 (Slice 1) | Complete (4/4 unit tests passing) |
| CTX-01..04 | Phase 713 (Slice 1) | Complete (4/4 unit tests passing) |
| SPOKE-01..03 | Phase 714 (Slice 2) | Core Verified (4/4 unit tests passing) |
| TELEM-01..03 | Phase 714 (Slice 2) | Complete (DB producer + `vox skill eval` CLI + 4/4 core + 1/1 CLI tests) |
| SYNC-01..03 | Phase 715 (Slice 3) | Complete (`vox skill sync` CLI + overlay/escaping fixes + 3/3 core + 1/1 CLI tests) |
| UI-01..04 | Phase 716 (Slice 4) | Verified (live IPC wired, `39/39` Vitest, `2/2` Playwright E2E, `0` TS errors in touched files) |
