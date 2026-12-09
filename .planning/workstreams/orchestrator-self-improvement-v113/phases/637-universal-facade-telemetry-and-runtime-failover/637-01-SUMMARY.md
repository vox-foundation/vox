---
phase: 637-universal-facade-telemetry-and-runtime-failover
plan: "01"
subsystem: orchestrator-telemetry-and-failover
tags: [telemetry, failover, 404-tombstone, model-scoreboard, bradley-terry, prompt-profiles]
requires: [635-dogfood-and-wire-correctness, 636-single-selection-funnel-and-socrates-unification]
provides:
  - "Universal `TelemetryEvent::ModelCall` emission in `vox_actor_runtime::llm::{llm_chat, llm_stream}` with taxonomy-normalized `error_class`"
  - "Deduplication of model call telemetry by removing duplicate emission from `vox-orchestrator-mcp/src/llm_bridge/infer.rs`"
  - "Synthetic route isolation in `vox-db/src/store/ops_agents.rs` (`is_synthetic_benchmark_or_canary` excludes bench/canary from production `model_scoreboard`)"
  - "Automatic 1-hop runtime 404 failover (`MAX_404_REROUTE_HOPS = 1`) and persistent disk tombstones (`~/.vox/cache/model-tombstones.v1.json`) in CLI chat and MCP bridge"
  - "Live Bradley-Terry preference feedback (`record_arena_preference_outcome`) and Beta posterior updates on retry/repair recovery"
  - "Prompt profile outcome tracking (`ModelPromptRegistry::record_outcome`) with EWMA updates"
affects:
  - crates/vox-actor-runtime/src/llm/chat.rs
  - crates/vox-actor-runtime/src/llm/stream.rs
  - crates/vox-db/src/store/ops_agents.rs
  - crates/vox-cli-research/src/chat.rs
  - crates/vox-orchestrator-mcp/src/llm_bridge/infer.rs
  - crates/vox-orchestrator/src/models/registry/selection_queries.rs
  - crates/vox-orchestrator/src/models/prompt_profiles.rs
tech-stack:
  added: []
  patterns:
    - "Universal facade telemetry emission with `!config.telemetry_skip_interaction` guard and `error_class` normalization"
    - "Synthetic profile filtering in database aggregations (`bench` and `canary` partitioned from production percentiles)"
    - "Runtime error classification (`is_model_not_found_error`), persistent tombstoning, and bounded 1-hop candidate failover"
    - "Online bandit and Bradley-Terry Elo updates on retry repair feedback"
key-files:
  created: []
  modified:
    - crates/vox-actor-runtime/src/llm/chat.rs
    - crates/vox-actor-runtime/src/llm/stream.rs
    - crates/vox-db/src/store/ops_agents.rs
    - crates/vox-cli-research/src/chat.rs
    - crates/vox-orchestrator-mcp/src/llm_bridge/infer.rs
    - crates/vox-orchestrator/src/models/registry/selection_queries.rs
    - crates/vox-orchestrator/src/models/prompt_profiles.rs
key-decisions:
  - "Unified `TelemetryEvent::ModelCall` into `vox_actor_runtime::llm` so every completion and stream emits exactly once regardless of caller surface."
  - "Guarded production latency and call rollups in `vox-db` by excluding `route_profile` values matching `bench` or `canary`."
  - "Capped 404 runtime reroute hops at `1` to avoid failover cascades while logging tombstones to disk cache and removing dead models from the in-memory registry."
  - "Wired repair feedback to online Bradley-Terry duel outcomes and Beta posterior arm stats for continuous bandit self-improvement."
requirements-completed: [SELF-01, SELF-02, SELF-03, SELF-04]
completed: 2026-12-09
---

# Phase 637 Summary: Universal Facade Telemetry and Runtime Failover

## Overview
Phase 637 establishes universal facade telemetry, scoreboard profile isolation, runtime 404 failover with persistent disk tombstoning, and online self-improvement hooks across the model registry and prompt profiles.

## Delivered Requirements
- **SELF-01 (Universal Facade Telemetry):**
  - Integrated `TelemetryEvent::ModelCall` emission into `crates/vox-actor-runtime/src/llm/{chat.rs,stream.rs}` once per completion or stream with taxonomy-normalized `error_class` when `!config.telemetry_skip_interaction`.
  - Removed redundant telemetry emission from `crates/vox-orchestrator-mcp/src/llm_bridge/infer.rs`.
  - Verified with `39/39` tests passing in `vox-actor-runtime` `llm::`.
- **SELF-02 (Scoreboard Profile Isolation):**
  - Implemented `is_synthetic_benchmark_or_canary` in `crates/vox-db/src/store/ops_agents.rs` to filter `"bench"` and `"canary"` profiles from production `model_scoreboard` latency and call rollups.
  - Verified with `6/6` tests passing in `vox-db` `ops_agents`.
- **SELF-03 (Runtime 404 Tombstoning & 1-Hop Failover):**
  - Added `is_model_not_found_error`, `record_404_tombstone`, `MAX_404_REROUTE_HOPS = 1`, and `find_404_failover_candidate` (with `google-direct/*` direct provider resolution) in `crates/vox-cli-research/src/chat.rs`.
  - Added runtime `404` / `MODEL_NOT_FOUND:` tombstone recording, `ModelRegistry::remove`, and `MAX_404_REROUTE_HOPS = 1` automatic failover in `crates/vox-orchestrator-mcp/src/llm_bridge/infer.rs`.
  - Verified with `9/9` tests in `chat::` and `111/111` tests in `llm_bridge::` passing.
- **SELF-04 (Arena Preference & Prompt Profile Outcomes):**
  - Added `ModelRegistry::record_retry_repair_feedback` in `crates/vox-orchestrator/src/models/registry/selection_queries.rs`, updating Bradley-Terry arena preferences (`record_arena_preference_outcome`) and Beta posterior arm stats upon failover recovery.
  - Added `ModelPromptRegistry::record_outcome` in `crates/vox-orchestrator/src/models/prompt_profiles.rs` with EWMA updates for prompt profile learning.
