---
phase: 762-transparent-editable-prompt-envelope-and-compaction-inspector
milestone: v13.3
stream: axis-deep-observability-reality-v133
status: verified
---

# Phase 762 Verification (`PROMPT-OBS-01..06`)

## Requirement Status
- **PROMPT-OBS-01:** Verified (`vox_chat_preview_context_envelope` + Clavis-scrubbed `envelope_scrub.rs`).
- **PROMPT-OBS-02:** Verified (`ContextWindowMeter` + `ChatExecutionRail` `Turn Audit` open `PromptEnvelopeInspectorModal`).
- **PROMPT-OBS-03:** Verified (inline-editable user-governed prompt slots with round-trip persistence).
- **PROMPT-OBS-04:** Verified (`vox_chat_compaction_get` / `vox_chat_compaction_set` / `Compact Now` verified in both Rust chaos test and Chromium E2E across `daemon.restart()`).
- **PROMPT-OBS-05:** Verified (retrieved facts/KB passages list with inline `Pin`, `Edit Fact`, and `Exclude from Session` controls backed by project-scoped `memory_tools`).
- **PROMPT-OBS-06:** Verified (LOC caps: `envelope_inspector.rs=252`, `envelope_compaction.rs=352`, `envelope_scrub.rs=228`, `promptEnvelopeRpc.ts=343 <= 480` non-blank LOC; `Segment.tsx` raised to `text-[11px]`).

## Closed Follow-Ups & Review Notes
- Closed: Inline `Edit Fact` button in `PromptEnvelopeInspectorModal.tsx` (`updateContextMemoryFact` uses `unwrapMcpData` + 1-arg `toSanitizedRpcError`, resets draft state on `[open, trimmedSessionId, trimmedProjectId]`, passes `trimmedProjectId || null` to overlay & excluded-facts RPCs).
- Closed: `memory_tools/{config,handlers_memory,tests}.rs` isolate `MEMORY.md`/logs under `<repo_root>/.vox/memory/` and namespace keys by `{project_id}:{key}` when `active_effective_repo.project_id` is non-empty.
- Code review: [`764-REVIEW.md`](../764-zero-mock-live-daemon-playwright-e2e-and-chaos-closeout/764-REVIEW.md) (`0 Critical open`, `0 Warning open`).

## Commands & Verbatim Output (Post-Review)
- `pnpm --dir crates/vox-gui/ui typecheck`: exit `0` (`13s`).
- `PromptEnvelopeInspectorModal.test.tsx`: `7 passed (7)` (within `6/6 files, 64/64 tests` Vitest run, `6.11s`).
- `cargo test --broker-run-timeout 900 -p vox-orchestrator-mcp --lib -- turn_events git_tools filter_gui_run_rows_by_scope memory_tools`: `test result: ok. 50 passed; 0 failed; 0 ignored; 0 measured; 1445 filtered out; finished in 1.17s`.
- `cargo test --broker-run-timeout 900 -p vox-orchestrator-mcp --test scripted_llm_2repo_chaos`: `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 10.01s`.
- `VOX_E2E_PORT=1523 /opt/homebrew/bin/timeout 300s pnpm --dir crates/vox-gui/ui exec playwright test e2e/axis-deep-observability-live.spec.ts --project=chromium`: `2 passed (37.2s)`.
