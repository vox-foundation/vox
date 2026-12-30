---
phase: 749
status: passed
verified: 2026-12-30
requirements: [VIS-01, VIS-02, VIS-03, VIS-04, VIS-05]
---

# Phase 749 Verification (`VIS-01..05`)

**Overall Status:** `passed` (zero violations in any Phase `749` file; pre-existing unrelated guard failures and `ChatMessageDto` follow-up noted honestly below)

## Raw Post-Stage-4 Verification Evidence

| Gate | Command / Check | Raw Result |
|---|---|---|
| `vox-gui` `commands::chat` | `VOX_GUI_SKIP_SIDECAR_AUTOBUILD=1 cargo test --broker-run-timeout 1800 -p vox-gui --bin vox-gui -- commands::chat` | `44 passed; 0 failed; 0 ignored; 407 filtered out` (`0.02s`), incl. `persist_assistant_reply_preserves_compaction_and_posture_audits` |
| TypeScript | `pnpm --dir crates/vox-gui/ui typecheck` | `EXIT 0` (`17s`) |
| Vitest (9 Phase 749 files) | `ProjectTabContext`, `ProjectTabsBar`, `ProjectRepoPopover`, `ProjectCommandCenter`, `ChatExecutionRail`, `ChatSurface`, `Loquela`, `AppShell`, `chatSend` | `9 passed (9), 205 passed (205)` (`24.28s`) |
| Transport LOC budget | `projectTabsRpc.ts` / `projectTabsMutationsRpc.ts` | `434` / `211` non-blank LOC (`<= 480`) |
| Static UI guards (11 files) | `noRawNativeControlsGuard`, `ipcBoundaries`, `noPaperFallbackGuard`, `transportIpcGuard`, `toastBodyGuard`, `zeroEmojiAndDingbat`, `chatContrast`, `statusColorTokens`, `chatTypeScale`, `englishVocabulary`, `surfaceHonesty.guard` | `7/11` files passed (`66/70` tests); **0** violations in any Phase `749` file |
| Security & boundary guards | `vox ci crate-edges`, `vox ci secret-env-guard` | `crate-edges: OK (677 live in-tree edges within baseline)`, `secret-env-guard OK` |

## Pre-Existing Unrelated Static Guard Failures (Unowned Files)
- `chatTypeScale.test.ts`: `CapabilitiesPanel.tsx`, `ProvenanceHoverPopover.tsx`, `TurnProvenancePill.tsx`
- `noRawNativeControlsGuard.test.ts`: `LocaleSwitcher.tsx`, `CapabilitiesPanel.tsx`, `HarnessRiver.tsx`
- `toastBodyGuard.test.ts`: `LudusSandbox.tsx`, `ImperiumInspector.tsx`, `AgentFlow.tsx`, `ModelsView.tsx`, `ParallelBatchConfirm.tsx`
- `zeroEmojiAndDingbat.test.ts`: `HarnessHealthView.tsx`

## Open Follow-Ups
- **C1 (`ChatMessageDto` projection):** `vox-orchestrator-mcp/src/gui_ops/dto/chat.rs` needs `metadata_json` exposed on `ChatMessageDto` for full server-to-UI reload round-trip of `compaction_audit`/`posture_audit`.
- **H6:** Per-task `repositoryId` override (currently session-scoped target repo selector).
