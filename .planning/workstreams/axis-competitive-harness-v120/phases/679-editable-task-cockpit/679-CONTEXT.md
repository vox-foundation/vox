# Phase 679: Editable Task Cockpit - Context

**Gathered:** 2026-12-21
**Status:** Ready for planning
**Mode:** Autonomous smart-discuss defaults accepted

<domain>
## Phase Boundary
Always-on editable task cockpit in Chat with sticky human edits, pin/split, wired to existing PlanPanel/hopper/ledger.
</domain>

<decisions>
## Implementation Decisions
- Compose TaskCockpit over PlanPanel (no second runtime)
- Sticky merge pure module taskStickyMerge.ts
- Always-on chrome even when empty
- Vitest covers sticky replan; Playwright deferred to 683 if needed
</decisions>
