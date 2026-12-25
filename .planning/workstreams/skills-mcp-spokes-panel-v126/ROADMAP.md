# Roadmap: Orchestrator Skill/MCP/VoxMens Spoke Lifecycle, GSD-Primary Precedence, Telemetry & Chat-Tab Capabilities Panel (`v12.6`)

**Milestone:** `v12.6`  
**Workstream:** `skills-mcp-spokes-panel-v126`  
**Phase Numbering:** Continuing cleanly after `v12.5` (`Phases 706–711`) → `Phases 712–716`

## Overview

Audit, unify, and harden how the `vox` Orchestrator discovers, scores, loads, unloads, evaluates, and customizes Skills, MCP Servers, and `VoxMens` Hub-and-Spoke QLoRA Adapters — establishing GSD as the primary execution spine over `superpowers` (preserving `brainstorming` upstream), wiring empirical skill usefulness telemetry and lockfile-tracked bidirectional `brPrompts` synchronization, and shipping a dockable/collapsible Capabilities & Skills Panel in the `Vox Axis` Chat Tab.

## Phases

- [x] **Phase 712 (Slice 0): Orchestrator Skill/MCP/`VoxMens` Spoke Forensic Audit, Token Footprint Baseline & `brPrompts` Sync Spec** — `AUDIT-01..04`
- [x] **Phase 713 (Slice 1): 3-Tier Context-Width Engine, GSD-Primary + `Brainstorm` Precedence Router & Dynamic Skill/MCP Load-Unload Lifecycle** — `PREC-01..03`, `CTX-01..04`
- [x] **Phase 714 (Slice 2): `VoxMens` Spoke Hot-Swap Coordinator + Skill Telemetry, A/B Evaluation & Tweak-Surfacing Pipeline** — `SPOKE-01..03`, `TELEM-01..03`
- [x] **Phase 715 (Slice 3): Bidirectional `brPrompts` Lockfile Sync & Overlay Promotion CLI/Service** — `SYNC-01..03`
- [x] **Phase 716 (Slice 4): `Vox Axis` Chat-Tab Capabilities Panel + End-to-End DDD & CV Flywheel Proof** — `UI-01..04`

## Phase Details

### Phase 712 (Slice 0): Forensic Audit, Token Footprint Baseline & `brPrompts` Sync Spec

**Goal:** Produce a grounded `file:line` audit of skill discovery, GSD vs. `superpowers` vs. `brPrompts` overlap, cold-start vs. multi-turn token footprints, and `VoxMens`/MCP lifecycle reality, plus the Architecture SSOT doc under `docs/src/architecture/`.  
**Model Routing:** `Carbon`  
**Depends on:** Nothing  
**Requirements:** `AUDIT-01`, `AUDIT-02`, `AUDIT-03`, `AUDIT-04`  
**Doubt Hypotheses:**
- Installed skills under `crates/vox-skills/skills/`, `assets/skills/`, and `.agents/skills/` diverge silently in count, format (`.skill.md` vs `SKILL.md`), and trigger descriptions.
- `render_skill_catalog`'s 24-skill cap × 1,024-char `DESC_CAP` can silently bloat cold-start system prompts while dropping GSD/domain skills when `reliability_scores` is empty.
- `LocalModelSupervisor` tracks one active `vox-ml-cli mens serve` process and Ollama tags, lacking LRU multi-spoke residency, hysteresis, and unified `(Skill + Spoke + MCP)` manifests.  
**Success Criteria:**
1. `.planning/skills-audit/ORCHESTRATOR_SKILLS_AND_SPOKES_AUDIT.md` exists with exact `file:line` citations, active inventory, collision matrix, token footprint tables, and gap-to-phase map.
2. `docs/src/architecture/orchestrator-skills-mcp-spokes-ssot-2026.md` exists with required YAML frontmatter and 40–120 word `<!-- kb:summary -->`.

### Phase 713 (Slice 1): 3-Tier Context-Width Engine, GSD-Primary + `Brainstorm` Precedence Router & Dynamic Skill/MCP Load-Unload Lifecycle

**Goal:** Implement deterministic `GSD > superpowers` precedence with preserved `brainstorming` → GSD handoff, plus a KV-prefix-safe Tier-0/Tier-1 leased Capability Lifecycle Manager with folding/unloading.  
**Model Routing:** `Neon` / `Helium`  
**Depends on:** Phase 712  
**Requirements:** `PREC-01`, `PREC-02`, `PREC-03`, `CTX-01`, `CTX-02`, `CTX-03`, `CTX-04`  
**Doubt Hypotheses:**
- Both `GSD` and `superpowers` auto-trigger on "plan this feature", injecting contradictory instructions unless precedence explicitly shadows overlapping `superpowers` skills.
- Unloading a skill or MCP server mid-conversation could break tool-call history serialization or bust KV prefix caching unless folded as a turn-local checkpoint rather than rewriting earlier prefix bytes.  
**Success Criteria:**
1. Unit tests prove `GSD > superpowers` precedence, `brainstorming` upstream preservation, and `BrainstormHandoff` serialization.
2. Unit tests prove Tier-0 compact manifest token savings vs. Tier-1 eager expansion, TTL/phase/pressure folding, and byte-stable Tier-0 prefix invariance.

### Phase 714 (Slice 2): `VoxMens` Spoke Hot-Swap Coordinator + Skill Telemetry, A/B Evaluation & Tweak-Surfacing Pipeline

**Goal:** Bind `(Skill + Optional VoxMens Spoke + Required MCP Servers)` manifests honoring `spoke-scope-policy.v1.yaml`, add LRU/hysteresis spoke coordination and distillation candidate logging, wire live `reliability_scores` outcome telemetry, and add repeatable `vox skill eval` A/B comparison & tweak proposals.  
**Model Routing:** `Neon` / `Helium`  
**Depends on:** Phase 713  
**Requirements:** `SPOKE-01`, `SPOKE-02`, `SPOKE-03`, `TELEM-01`, `TELEM-02`, `TELEM-03`  
**Doubt Hypotheses:**
- Without anti-thrash dwell hysteresis, alternating domain turns can repeatedly swap LoRA adapters and stall unified memory.
- Without wiring `record_skill_reliability_observation`, `list_skill_reliability()` stays permanently empty and catalog ranking degrades to alphabetical order.  
**Success Criteria:**
1. Routing manifests reject forbidden spokes (`css`, `tailwind`, `sql`, `openapi`, `dockerfile`, `tauri-json`, `mermaid`, `visus-vlm`) and resolve canonical active spokes cleanly.
2. LRU/hysteresis tests prove no thrashing under rapid alternating requests and clean eviction under memory pressure.
3. Outcome telemetry, distillation classification, A/B shadow eval delta calculation, and tweak proposal generation pass deterministic unit tests.

### Phase 715 (Slice 3): Bidirectional `brPrompts` Lockfile Sync & Overlay Promotion CLI/Service

**Goal:** Implement lockfile-tracked `vox skill sync` translating `brPrompts/SCHEMA.md` ↔ `agentskills.io` `SKILL.md` with `.vox/skills/overlays/` layering, conflict detection, diff preview, and upstream promotion.  
**Model Routing:** `Neon` / `Helium`  
**Depends on:** Phase 713  
**Requirements:** `SYNC-01`, `SYNC-02`, `SYNC-03`  
**Doubt Hypotheses:**
- Naive file copy between `brPrompts` and `vox` overwrites `vox`-specific rules or pollutes portable upstream prompts with repo-only invariants.
- Round-tripping frontmatter drops `when_to_use` / `do_not_use_when` or `overlays` facets unless modeled explicitly in the adapter.  
**Success Criteria:**
1. Round-trip tests verify lossless `brPrompts` ↔ `SKILL.md` conversion preserving `when_to_use`, `do_not_use_when`, and overlay facets.
2. Lockfile sync tests verify clean pull, drift/conflict detection, overlay composition without mutating portable upstream files, and dry-run promotion diff.

### Phase 716 (Slice 4): `Vox Axis` Chat-Tab Capabilities Panel + End-to-End DDD & CV Flywheel Proof

**Goal:** Build and wire the dockable/collapsible Capabilities & Skills Panel in the `Vox Axis` Chat Tab (`ChatExecutionRail` + dock panel), upgrade `ContextWindowMeter` to show `Conversation` / `Active Skills` / `MCP Tool Schemas` / `System` + active `VoxMens` spoke residency, add inline Edit/Customize/Fork overlay controls, and verify via Vitest and anti-slop checks.  
**Model Routing:** `Neon` / `Helium` → `Carbon` CV Gate  
**Depends on:** Phases 713, 714, 715  
**Requirements:** `UI-01`, `UI-02`, `UI-03`, `UI-04`  
**Doubt Hypotheses:**
- Adding a Capabilities panel inside `ChatExecutionRail` or the Chat dock can overflow horizontally on narrow split-screen widths unless layout wraps cleanly with zero spillover button clouds.
- Hardcoding mock skill scores or spoke residency hides backend absence instead of honest empty/unproven states.  
**Success Criteria:**
1. `ContextWindowMeter` renders real segmented `Conversation` / `Active Skills` / `MCP Tool Schemas` / `System` counts plus spoke residency.
2. Capabilities panel supports inspect, trigger-mode selection (`Auto-Trigger`, `Pinned On`, `Manual / Slash Only`, `Disabled`), inline overlay editor, usefulness badges, and 1-click unload/evict with plain-English **What it is** & **Why it exists** tooltips.
3. Targeted Vitest suites and TypeScript checks pass with zero Unicode emojis and zero regression.
