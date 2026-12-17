# Phase 462: End-to-End Chat Provenance Persistence, Progressive-Disclosure Bubble & Hover "Why Chosen" Explainer - Context

**Gathered:** 2026-12-09
**Status:** Ready for execution

<domain>
## Phase Boundary

Guarantee 100% of live, fallback, SOTA-repair-escalated, attachment, cognitive-profile, `/plan`, regenerated, background, and reloaded Chat replies retain complete endpoint, model, top-N candidate `ScoreParts`, and cascade `fallback_hops` provenance; declutter `MessageBubble` (`ChatTranscript.tsx`) via progressive disclosure; and render an always-available pointer-hover and keyboard-focus `<TurnProvenancePill>` + `<ProvenanceHoverPopover>` card. Covers `PROV-01`, `PROV-02`, `PROV-03`.

</domain>

<decisions>
## Implementation Decisions

- **D-01:** Add `ResolvedFrom::Mesh` (`"mesh"`) in `crates/vox-orchestrator/src/models/provenance.rs:9-45`, `contracts/gui/turn-event-kinds.v1.json:44-55`, and `crates/vox-gui/ui/src/lib/turnEvents.ts:24, 119-123` (`routingModelLabel` rendering `${resolved_id} (mesh)`).
- **D-02:** Return sanitized, XSS-safe `EndpointProvenance` (`tier`, `provider`, `endpoint_label` — host/port or canonical vendor name without query strings, credentials, or user paths — and `via_gateway: Option<String>` disclosing e.g. `"openrouter"` when `GoogleDirect`/`Anthropic` routes over OpenRouter fallback) from `model_spec_to_llm_config` in `turn_events.rs`, and finalize `routing_decision` *after* turn execution so `fallback_hops` and mid-turn SOTA repair model escalations (`repaired_by_model`) are recorded across sync, attachment, cognitive-profile, `/plan`, regenerate, and background turns.
- **D-03:** Persist full `ChatTurnProvenanceDto` + `events` inside `conversation_messages.payload_json` in `crates/vox-orchestrator-mcp/src/gui_ops/dto/chat.rs` and `crates/vox-gui/src/commands/chat.rs` (`persist_assistant_reply` + `ChatMessageDto::from_row`), degrading gracefully to `selection_reason` + `model_id` on historical pre-`v7.8` rows (`0` `VoxDb` handles added to `vox-gui` — persistence continues through `vox_chat_session_append` / daemon IPC).
- **D-04:** In `crates/vox-gui/ui/src/components/surfaces/Chat/ChatTranscript.tsx`, delete the fabricated `'1.8s'` latency fallback (`L146` — render duration only when `message.latencyMs != null`), persist `Regenerate` replacements in React state + backend session history, tuck `Branch here`, `Rewind`, and `Compact Here` into a hover/focus `DropdownMenu` (`⋯`) while keeping primary `Edit` / `Regenerate` clean, and keep child modules `< 400` LoC by extracting `<TurnProvenancePill>` and `<ProvenanceHoverPopover>` (`data-slot="provenance-popover"`, `z-(--z-popover)`, Radix `Popover` / pointer+focus trigger, `0` raw emojis).

</decisions>
