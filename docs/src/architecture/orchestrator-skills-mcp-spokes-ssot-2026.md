---
title: "Orchestrator Skills, MCP Servers & VoxMens Spokes Lifecycle SSOT (2026)"
description: "Architecture SSOT defining GSD-primary skill precedence with brainstorming handoff, 3-tier KV-safe context governance, VoxMens spoke hot-swap coordination, empirical skill telemetry, bidirectional brPrompts sync, and the Vox Axis Chat-Tab Capabilities Panel."
category: "Architecture SSOTs"
status: "current"
topic: "architecture"
domain: "orchestrator"
authorship: "llm-generated"
authorship_model: "Gemini"
training_eligible: true
training_rationale: "Verified forensic audit and lifecycle architecture specification for Vox milestone v12.6."
---

# Orchestrator Skills, MCP Servers & VoxMens Spokes Lifecycle SSOT (2026)

<!-- kb:summary -->
This architecture specification establishes the single source of truth for how the Vox Orchestrator discovers, prioritizes, loads, unloads, evaluates, and synchronizes skills, MCP servers, and VoxMens QLoRA spokes under milestone v12.6. Grounded in the Phase 712 forensic audit, it fixes silent alphabetical Tier-1 skill starvation (21 of 45 skills dropped past cap 24 when reliability data is empty), enforces GSD-primary precedence over overlapping superpowers workflows while preserving brainstorming as a pre-GSD upstream skill, introduces Tier-0/Tier-1 KV-cache-safe leases with automatic folding, coordinates VRAM-aware spoke hot-swapping, and connects bidirectional brPrompts lockfile synchronization to the Vox Axis Chat-Tab Capabilities Panel.
<!-- /kb:summary -->

## Lifecycle Architecture

```vox-diagram
graph {
    node BrPrompts: "brPrompts Repo (SCHEMA.md + overlays)"
    node Sync: "vox skill sync (lockfile + overlay adapter)"
    node Roots: "Skill Registry (GSD > superpowers, brainstorming upstream)"
    node Tier0: "Tier-0 Compact Manifest (KV-prefix stable)"
    node Lease: "Tier-1 Capability Lease (TTL / pressure / phase fold)"
    node Spoke: "VoxMens Spoke Coordinator (LRU + hysteresis)"
    node Mcp: "LazyMcpGroupRegistry (BLAKE3 pinned)"
    node Telem: "VoxDb reliability_scores + vox skill eval A/B"
    node Gui: "Vox Axis Chat-Tab Capabilities Panel + ContextWindowMeter"
    BrPrompts -> Sync
    Sync -> Roots
    Roots -> Tier0
    Tier0 -> Lease
    Lease -> Spoke
    Lease -> Mcp
    Lease -> Telem
    Telem -> Gui
    Telem -> Sync
    Spoke -> Gui
    Mcp -> Gui
}
```

## 1. Key Forensic Findings (Baseline)

Full `file:line` evidence lives in `.planning/skills-audit/ORCHESTRATOR_SKILLS_AND_SPOKES_AUDIT.md`.

- **Tier-1 alphabetical starvation:** `render_skill_catalog(&skill_entries, 24)` (`crates/vox-orchestrator-mcp/src/chat_tools/mod.rs:338`) silently drops 21 of 45 skills (including `gsd-new-milestone`, `gsd-plan-phase`, `gsd-verify-work`, and `vox-graph`) because `VoxDb::record_skill_reliability_observation` has zero live producers.
- **Format mismatch:** `discover_external_skills()` ignores `.skill.md` files in `crates/vox-skills/skills/{gsd,superpowers}/`; `assets/skills/brainstorming/SKILL.md` (10,697 B) diverges from `crates/vox-skills/skills/superpowers/brainstorming.skill.md` (2,055 B).
- **Spoke/MCP decoupling:** `LocalModelSupervisor` tracks a single `vox-ml-cli mens serve` process and Ollama tags without LRU eviction, anti-thrash hysteresis, or unified `(Skill + Spoke + MCP)` routing manifests.
- **No `brPrompts` bridge:** Zero sync code connects `vox` to sibling `~/dev/brPrompts` despite `brPrompts/SCHEMA.md` already defining `when_to_use`, `do_not_use_when`, and faceted `core.md` + `overlays/`.

## 2. Normative Contracts (`v12.6`)

1. **Precedence (`PREC-01..03`):** `GSD` owns project/milestone init, research, roadmapping, execution, and verification. Overlapping `superpowers` planning/execution skills are deterministically shadowed. `brainstorming` remains active as a pre-GSD upstream skill emitting a typed `BrainstormHandoff` payload.
2. **Context-Width Governance (`CTX-01..04`):** Tier-0 keeps a byte-stable ultra-compact manifest (`<= 80 chars/skill`) with zero silent drops of GSD primary skills. Tier-1 attaches explicit turn/phase leases to hydrated skills and MCP tool schemas, folding completed or pressured leases into 1-line turn-local checkpoints without rewriting earlier KV-cache prefix bytes.
3. **Spoke Coordination (`SPOKE-01..03`):** Every routing manifest honors `contracts/mens/spoke-scope-policy.v1.yaml` (never activating forbidden spokes). Hot-swapping applies dwell hysteresis, unified-memory pressure checks, and LRU eviction, while logging high-token/high-frequency skill traces as `distill_candidate`, `prompt_only`, or `deterministic_code`.
4. **Empirical Telemetry (`TELEM-01..03`):** Live outcomes write into `reliability_scores` (`entity_type = 'skill'`) alongside false/missed triggers, token delta, first-try pass rate, revert signals, and wall-clock delta. `vox skill eval` runs shadow A/B comparisons and emits structured tweak proposals.
5. **Bidirectional `brPrompts` Sync (`SYNC-01..03`):** Lockfile-tracked `vox skill sync` translates `brPrompts/SCHEMA.md` ↔ `agentskills.io` `SKILL.md` losslessly, layering `vox`-specific rules under `.vox/skills/overlays/` without dirtying portable upstream prompts.
6. **Chat-Tab Capabilities Panel (`UI-01..04`):** Dockable and collapsible inside `ChatExecutionRail` with empirical `System` / `Active Skills` / `MCP Tool Schemas` / `Conversation` meter segments, spoke residency, trigger-mode toggles, inline overlay editor, usefulness badges, 1-click unload/evict, zero Unicode emojis, and plain-English **What it is** & **Why it exists** tooltips.
