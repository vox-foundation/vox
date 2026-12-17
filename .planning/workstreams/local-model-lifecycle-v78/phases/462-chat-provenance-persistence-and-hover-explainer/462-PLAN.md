---
phase: 462-chat-provenance-persistence-and-hover-explainer
plan: 01
type: execute
wave: 1
depends_on: [460-01, 461-01]
files_modified:
  - crates/vox-orchestrator/src/models/provenance.rs
  - contracts/gui/turn-event-kinds.v1.json
  - crates/vox-gui/ui/src/lib/turnEvents.ts
  - crates/vox-gui/ui/src/types/dashboard.ts
  - crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/turn_events.rs
  - crates/vox-orchestrator-mcp/src/chat_tools/chat/message/persist_and_envelope.rs
  - crates/vox-orchestrator-mcp/src/gui_ops/dto/chat.rs
  - crates/vox-gui/src/commands/chat.rs
  - crates/vox-gui/src/commands/chat_turn.rs
  - crates/vox-gui/ui/src/components/surfaces/Chat/TurnProvenancePill.tsx
  - crates/vox-gui/ui/src/components/surfaces/Chat/ProvenanceHoverPopover.tsx
  - crates/vox-gui/ui/src/components/surfaces/Chat/ChatTranscript.tsx
  - crates/vox-gui/ui/src/components/surfaces/Chat/TurnTrace.tsx
  - crates/vox-gui/ui/src/components/surfaces/Chat/ChatTranscript.test.tsx
autonomous: true
requirements:
  - PROV-01
  - PROV-02
  - PROV-03
---

# Phase 462: End-to-End Chat Provenance Persistence, Progressive-Disclosure Bubble & Hover "Why Chosen" Explainer

## Objective
Ship `'mesh'` provenance and post-turn finalized `routing_decision` events carrying sanitized `endpoint_label`, gateway egress disclosure, top-N candidate `ScoreParts`, `fallback_hops`, and repair escalations across 100% of chat execution tracks (D-01, D-02, `PROV-01`); persist and hydrate `ChatTurnProvenanceDto` + `events` across reloads (D-03, `PROV-02`); and declutter `MessageBubble` while rendering `<TurnProvenancePill>` + `<ProvenanceHoverPopover>` on every assistant reply (D-04, `PROV-03`).

## Global Constraints
- `0` `VoxDb` handles in `crates/vox-gui` and `0` direct `@tauri-apps/api` `invoke`/`listen` calls outside `crates/vox-gui/ui/src/transport.ts`.
- `contracts/gui/turn-event-kinds.v1.json` examples MUST use fictional model family `acme/widget` (never real versioned vendor model IDs, per contract header line 3!).
- Keep `TurnProvenancePill.tsx` and `ProvenanceHoverPopover.tsx` each `< 300` LoC; use semantic Style Dictionary tokens (`bg-bg-elevated`, `text-text-primary`, `border-border-subtle`, `z-(--z-popover)`), `data-slot` attributes, and `0` raw emojis or dingbats.

---

## Tasks

<task type="auto">
  <name>Task 1: `ResolvedFrom::Mesh` & `routing_decision` Turn-Event Contract (`PROV-01` Wire) [PARALLEL-SAFE — Wave A5]</name>
  <files>
    crates/vox-orchestrator/src/models/provenance.rs
    contracts/gui/turn-event-kinds.v1.json
    crates/vox-gui/ui/src/lib/turnEvents.ts
    crates/vox-gui/ui/src/types/dashboard.ts
  </files>
  <action>
    Implement D-01 (`PROV-01` schema & validator layer):
    1. In `crates/vox-orchestrator/src/models/provenance.rs`:
       - Add `ResolvedFrom::Mesh` (`as_str() => "mesh"`) and map `(ProviderType::PopuliMesh, _) => ResolvedFrom::Mesh` in `resolved_from(spec)` (`L35-45`), keeping `Ollama | VoxLocal | OmlxLocal => ResolvedFrom::Local`. Add unit test asserting `ProviderType::PopuliMesh` yields `ResolvedFrom::Mesh`.
    2. In `contracts/gui/turn-event-kinds.v1.json`:
       - Extend the `routing_decision` entry (`L44-55`, keeping fictional `acme/widget` model IDs!) to document optional provenance fields: `tier` (`"local" | "mesh" | "free_cloud" | "paid_cloud"`), `provider`, `endpoint_label`, `via_gateway`, `selection_source`, `top_candidates` (compact `{ id, provider, tier, is_free, score, parts }` array), `fallback_hops`, `repaired_by_model`, `ttft_ms`, `tpot_ms`, `tokens_in`, `tokens_out`, and `cost_usd`.
    3. In `crates/vox-gui/ui/src/types/dashboard.ts` and `crates/vox-gui/ui/src/lib/turnEvents.ts`:
       - Add `ChatTurnProvenanceDto`, `ProvenanceCandidateScoreDto`, and `ProvenanceFallbackHopDto` TypeScript interfaces.
       - Add `'mesh'` to `RESOLVED_FROM` (`turnEvents.ts:24`), validate optional provenance fields XSS-safely (rejecting `javascript:` / raw credential URLs in `endpoint_label`), and update `routingModelLabel` (`L119-123`) to return `${String(e.resolved_id)} (mesh)` when `e.resolved_from === 'mesh'`.
  </action>
  <verify>
    timeout 600s cargo nextest run -p vox-orchestrator provenance
    timeout 300s pnpm --dir crates/vox-gui/ui test src/components/surfaces/Chat/turnEventContract.test.tsx
  </verify>
  <done>
    `ResolvedFrom::Mesh` serializes as `"mesh"`, `turnEventContract.test.tsx` passes on both Rust and TS contract fixtures, and `routingModelLabel` distinguishes catalog, local, mesh, and offline bootstrap picks.
  </done>
</task>

<task type="auto">
  <name>Task 2a: Post-Turn Finalized `routing_decision` & Sanitized `EndpointProvenance` Across All Turn Tracks [PARALLEL-SAFE — Wave C1b]</name>
  <files>
    crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/turn_events.rs
    crates/vox-orchestrator-mcp/src/chat_tools/chat/message/persist_and_envelope.rs
  </files>
  <action>
    Implement D-02 (`PROV-01` producer side; co-scheduled in Wave C1 with Phase 461 Task 3):
    1. In `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/turn_events.rs`:
       - Add `ProviderType::PopuliMesh` mapping (`LlmConfig` `provider: "populi_mesh"`) to `model_spec_to_llm_config` and return `(LlmConfig, EndpointProvenance)` where `EndpointProvenance` strips userinfo/query/fragment from URLs (`127.0.0.1:11435`, `127.0.0.1:8000 (oMLX)`, `iroh:<short_peer_id>`, `openrouter.ai`, `generativelanguage.googleapis.com`) and sets `via_gateway = Some("openrouter")` whenever `GoogleDirect` or `Anthropic` uses `InferenceWire::OpenRouterFallback`.
       - Build/finalize the `routing_decision` event *after* turn execution finishes so it includes top-5 `CandidateDto` (`ScoreParts`), `fallback_hops`, `repaired_by_model` (if post-turn SOTA repair escalated), `ttft_ms`, `tpot_ms`, token counts, and `cost_usd`.
    2. In `crates/vox-orchestrator-mcp/src/chat_tools/chat/message/persist_and_envelope.rs` (and callers in `try_agent_turn.rs`):
       - Ensure attachment turns, cognitive-profile turns, `/plan` turns, and background task turns all emit a populated `routing_decision` event and top-level `provenance` object in `vox_chat_message`'s response envelope (`0` `events: vec![]` blind spots).
  </action>
  <verify>
    timeout 600s cargo nextest run -p vox-orchestrator-mcp turn_events
    timeout 600s cargo nextest run -p vox-orchestrator-mcp chat_tools
  </verify>
  <done>
    Every chat turn path (sync, attachment, `/plan`, cognitive-profile, background, cascade fallback, and SOTA repair escalation) emits a schema-valid `routing_decision` event with sanitized `endpoint_label`, `via_gateway` disclosure, top-5 `ScoreParts`, and `fallback_hops`.
  </done>
</task>

<task type="auto">
  <name>Task 2b: Persist & Hydrate `ChatTurnProvenanceDto` + `events` in `conversation_messages.payload_json` [PARALLEL-SAFE — Wave C2]</name>
  <files>
    crates/vox-orchestrator-mcp/src/gui_ops/dto/chat.rs
    crates/vox-gui/src/commands/chat.rs
    crates/vox-gui/src/commands/chat_turn.rs
  </files>
  <action>
    Implement D-03 (`PROV-02`):
    1. In `crates/vox-orchestrator-mcp/src/gui_ops/dto/chat.rs`:
       - Add `ChatTurnProvenanceDto` (`tier`, `provider`, `endpoint_label`, `via_gateway`, `resolved_from`, `selection_source`, `reason`, `mode`, `top_candidates`, `fallback_hops`, `repaired_by_model`, `ttft_ms`, `tpot_ms`, `tokens_in`, `tokens_out`, `cost_usd`) and add optional `provenance: Option<ChatTurnProvenanceDto>` + `events: Option<Vec<serde_json::Value>>` onto `ChatMessageDto` (`L21-48`).
       - Update `reply_metadata_json` (`L130-150`) to serialize `provenance` and `events` (bounded cleanly so payload stays compact) and update `ChatMessageDto::from_row` (`L101-125`) to hydrate `provenance` and `events` from `payload_json`, synthesizing a legacy fallback `provenance` from `model_id` + `selection_reason` + `latency_ms` when reading historical pre-`v7.8` rows.
    2. In `crates/vox-gui/src/commands/chat.rs` and `chat_turn.rs`:
       - Extract `provenance` in `parse_chat_message_envelope` (`chat.rs:343-409`) and pass `&reply.provenance` and `&reply.events` into `persist_assistant_reply` (`L421-434`).
       - Ensure `regenerate` turn command updates/replaces the target assistant transcript row cleanly via daemon session RPCs (`0` direct `VoxDb` handles in `vox-gui`).
  </action>
  <verify>
    timeout 600s cargo nextest run -p vox-orchestrator-mcp gui_ops::dto::chat
    timeout 600s cargo nextest run -p vox-gui commands::chat
  </verify>
  <done>
    Round-tripping an assistant reply through `reply_metadata_json` -> `ChatMessageDto::from_row` preserves 100% of `ChatTurnProvenanceDto` and `events`, pre-`v7.8` rows fall back cleanly to `selection_reason` + `model_id`, and `vox-gui` retains `0` `VoxDb` handles.
  </done>
</task>

<task type="auto">
  <name>Task 3: Progressive-Disclosure `MessageBubble`, `<TurnProvenancePill>` & `<ProvenanceHoverPopover>` [PARALLEL-SAFE — Wave C4]</name>
  <files>
    crates/vox-gui/ui/src/components/surfaces/Chat/TurnProvenancePill.tsx
    crates/vox-gui/ui/src/components/surfaces/Chat/ProvenanceHoverPopover.tsx
    crates/vox-gui/ui/src/components/surfaces/Chat/ChatTranscript.tsx
    crates/vox-gui/ui/src/components/surfaces/Chat/TurnTrace.tsx
    crates/vox-gui/ui/src/components/surfaces/Chat/ChatTranscript.test.tsx
  </files>
  <action>
    Implement D-04 (`PROV-03`):
    1. Create `crates/vox-gui/ui/src/components/surfaces/Chat/ProvenanceHoverPopover.tsx` (`< 260` LoC) and `TurnProvenancePill.tsx` (`< 180` LoC):
       - `<TurnProvenancePill>` renders a compact Romanesque inline badge on every assistant reply showing tier + resolved model label (e.g., `Local · mens/qwen3-8b`, `Mesh · qwen3.5-9b`, `Free Cloud · ...`, `Cloud · ...` with gateway badge when `via_gateway` is set).
       - Pointer hover (with hover-intent delay + focusable keyboard trigger `aria-expanded` / `Escape` dismissal) opens `<ProvenanceHoverPopover>` in a portal (`data-slot="provenance-popover"`, `z-(--z-popover)`) displaying:
         1. Exact sanitized endpoint & provider (`endpoint_label` + `via_gateway`),
         2. Model ID & `resolved_from` tier,
         3. Orchestrator "Why Chosen" rationale & active `Clutch` mode,
         4. Top candidate `ScoreParts` mini-bars (`quality`, `efficiency`, `latency`, `bonuses`),
         5. Cascade `fallback_hops` & `repaired_by_model` (when non-empty),
         6. Real `TTFT`, `TPOT`, latency, token counts, and USD cost (omitting absent metrics cleanly — never fabricating numbers).
       - Fallback chain: reads `message.provenance` -> `routing_decision` event in `message.events` -> legacy `{ modelId, selectionReason, latencyMs }` so 100% of live and historical turns render the hover card.
    2. In `crates/vox-gui/ui/src/components/surfaces/Chat/ChatTranscript.tsx` and `TurnTrace.tsx`:
       - Remove the fabricated `'1.8s'` fallback at `ChatTranscript.tsx:146` (only show duration when `typeof message.latencyMs === 'number' && message.latencyMs > 0`) and keep tool count strictly on real `'tool_receipt'` events.
       - Mount `<TurnProvenancePill>` in the assistant bubble header/footer and pass `selectionReason` + `provenance` cleanly.
       - Tuck secondary turn actions (`Branch here`, `Rewind`, `Compact Here`) into `components/ui/DropdownMenu.tsx` (`⋯` trigger with `aria-label="More turn actions"`), leaving at most `Edit` / `Regenerate` inline on hover/focus, and ensure `onRegenerateTurn` updates transcript state cleanly.
  </action>
  <verify>
    timeout 300s pnpm --dir crates/vox-gui/ui test src/components/surfaces/Chat/ChatTranscript.test.tsx src/components/surfaces/Chat/TurnTrace.test.tsx
  </verify>
  <done>
    Zero fabricated `'1.8s'` strings exist in `ChatTranscript.tsx`, secondary actions open via keyboard/pointer `DropdownMenu`, `<TurnProvenancePill>` renders on live, reloaded, and legacy pre-`v7.8` turns, and hovering or focusing opens `<ProvenanceHoverPopover>` with full endpoint, rationale, candidate `ScoreParts`, hops, and metrics.
  </done>
</task>
