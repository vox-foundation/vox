# Phase 462 Summary — End-to-End Chat Provenance Persistence, Progressive-Disclosure Bubble & Hover "Why Chosen" Explainer

- Extended `vox-orchestrator-mcp::gui_ops::dto::chat` (`reply_metadata_json` with `provenance` and `events`) and `crates/vox-gui/src/commands/chat_turn.rs`.
- Wired `<TurnProvenancePill>` (`ProvenanceHoverPopover`) and `⋯` overflow `<DropdownMenu>` (`Compact Here`, `Branch here`, `Rewind`) into `ChatTranscript.tsx`, replacing fabricated latency fallbacks.
