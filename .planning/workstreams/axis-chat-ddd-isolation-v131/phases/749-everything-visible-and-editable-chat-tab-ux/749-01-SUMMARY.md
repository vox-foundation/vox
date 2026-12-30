---
phase: 749
plan: 01
status: complete
completed: 2026-12-30
requirements: [VIS-01, VIS-02, VIS-03, VIS-04, VIS-05]
---

# Phase 749 Plan 01 Summary: Everything Visible & Editable Chat/Tab UX & VUV Guard Compliance

## Outcome
Completed Stage 1 parallel implementation (`v131_phase749.py`, 15 files, `2m 39s`), `surfaceComponents.tsx` + `App.tsx` integration wiring, fresh-context Stage 3 Adversarial DDD Review (`749-REVIEW.md`, reviewer `a7202f91-bb83-49ab-a3b6-fa18325b5a2a`), and Stage 4 parallel remediation (`v131_phase749_stage4.py`, 17 files, `4m 25s`).

## Delivered
- **VIS-01 (Project Tab CRUD & ARIA Compliance):** Enabled `+ New Project` with duplicate/archived slug collision protection (`projectTabsMutationsRpc.ts`, 211 non-blank LOC; `projectTabsRpc.ts`, 434 non-blank LOC). Added `display_name` rename preserving immutable `slug`/`project_id`, `<VoxSelect>` priority tier, archive/unarchive toggle (`showArchived`, `archivedProjects`, `refresh()` preventing archived ID leaks). Moved settings trigger outside `<div role="tablist">` (`aria-required-children` clean) and switched keyboard arrow nav to `querySelectorAll('[role="tab"]')[nextIdx]`.
- **VIS-02 (`ProjectRepoPopover` & Active Target Repo Pill):** Created `ProjectRepoPopover.tsx` with `1..N` repo bindings CRUD (last-repo deletion blocked in UI and RPC), active target repo switching, inline `scoped_instructions` & `pinned_kb_shards` editors, and clean draft reset on popover open/close. Added compact `<VoxSelect>` active target repo pill in Chat top bar.
- **VIS-03 (Inline Editable Controls & Persisted Feedback):** Wired `activeSessionTitle` + async `handleRenameSession` (`Promise<boolean>`) with error rollback and blur-to-session-switch cancellation. Added `strategyReqSeqRef` + error rollback on compaction strategy selector, rollback + error notice/toast on `setSessionContextPins` failures, and deferred `recordTaskLedgerOp` to `.then()` after IPC resolves across task mutations.
- **VIS-04 (Honest Live Audit Deck & Metadata Persistence):** Replaced hardcoded fake `"All checks passing"`, `".vox Hooks: 3 active"`, `"Oracle: Ready"`, `"100% pass rate"`, static `execution-rail-health-svg`, substring-heuristic spoke guessing, and default `Goal Anchor: Kept · 4,000 BPE` with live `execution-rail-audit-deck` rendering real task counts, `compactionAudit`, and `postureAudit`. Persisted `compaction_audit`/`posture_audit` into metadata JSON in `commands/chat.rs::persist_assistant_reply`, added optional fields on `ChatTurnDto`/`ParsedChatReply`/`ChatMessage`, and defensively hydrated them in `App.tsx`.
- **VIS-05 (Chrome Budget, Deduplication & Guard Compliance):** Compacted `ProjectTabsBar` (`h-7`) + omitted empty `BreadcrumbBar` wrapper on `chat` + tightened `chat-top-header-bar` (`h-6`) -> `~52px <= 56px`. Removed duplicate `ContextWindowMeter` strategy buttons, unmounted hidden `kb-context-inspector-toggle`, replaced retired `"-> Loquela"` toast copy, and maintained `>= 11px` fonts, `<VoxSelect>`, zero emojis/dingbats, and `<= 480` non-blank LOC across `src/transport/*.ts`.

## Follow-Ups Tracked Honestly
- **C1 (`ChatMessageDto` projection):** `vox-orchestrator-mcp/src/gui_ops/dto/chat.rs` (`ChatMessageDto`) does not yet project `metadata_json` back to the UI on reload — track cleanly into Phase `750` alongside event/replay DTO work.
- **H6 (Task-level target repo):** Target repo switching is currently session-scoped; per-task `repositoryId` field remains optional follow-up if needed.
- **Pre-existing unrelated guard failures:** 4 static guards fail solely in unowned files outside Phase `749` (see `749-VERIFICATION.md`).
