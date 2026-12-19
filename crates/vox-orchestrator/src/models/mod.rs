pub mod adaptation;
pub mod admission;
pub mod auto_select;
pub mod autonomic;
pub mod bench_evidence;
pub mod capability_override;
pub mod consensus;
pub mod cost_tier;
pub mod credit_health;
pub mod discovery_pipeline;
pub mod edge_http;
pub mod family;
pub mod generated;
pub mod health;
pub mod intelligence_bundle;
pub mod key_guard;
pub mod leaderboard;
#[cfg(feature = "populi-transport")]
pub mod mesh_directory;
pub mod mode_select;
mod pareto;
pub mod policy;
pub mod prompt_profiles;
pub mod provenance;
pub mod quality_analyzer;
pub mod ranking;
pub mod reference;
mod registry;
pub mod routing_table;
pub mod routing_task;
pub mod scoring;
pub mod select;
mod select_predict;
pub mod spec;
#[cfg(test)]
mod tests;
pub mod tier1_calibrated_router;
pub mod tiering;
pub mod tombstone;
pub mod vram;

pub use auto_select::{
    AutoModelSelection, inference_serve_floor_mb, select_for_free_memory,
    select_optimal_local_model_for_host, select_optimal_spoke_and_size,
};
pub use cost_tier::{
    CHEAP_COST_PER_1K_USD, CostTier, blended_cost_per_1k, cost_tier_for, cost_tier_for_blended,
};
pub use credit_health::{
    ProviderCreditSnapshot, RateLimitCooldownTracker, fetch_openrouter_credit_snapshot,
};
pub use generated::{
    Capability, CapabilityFlags, ModelTier, PromptIntent, StrengthTag, infer_capabilities,
    infer_prompt_intents, intent_required_capabilities,
};
pub use pareto::{ParetoPoint, is_observed, pareto_frontier, pareto_point_for};
pub use policy::{
    FallbackCondition, PolicyContext, SelectionAxisKind, SelectionPolicy, SelectionStep,
    active_policy, install_active_policy, policy_for_profile, resolve_policy,
};
#[cfg(feature = "runtime")]
pub use registry::llm_config_for_spec;
pub use registry::{
    B3_RETRIEVAL_EMBEDDER_PIN, ConversationalRoutingDecision, ConversationalSessionReport,
    ConversationalTurnMode, ConversationalTurnReceipt, MIN_CALLS_FOR_CONFIDENT_RANK, ModelRegistry,
    ModelScore, MultiSpokeHarnessStepReceipt, MultiSpokeHarnessWorkflowReport,
    PredictLocalCandidate, SotaHarnessScorecardV1, research_expert_reward_hook,
    route_retrieval_lane_to_embedder, wilson_score_interval,
};
pub use routing_task::RoutingTask;
pub use scoring::install_base_routing_priority;
pub use select::{
    CandidateScope, ModelSelectionDecision, ModelSelectionRequest, ScoreBreakdown, SelectionAxes,
    SelectionIntent, SelectionOutcome, SelectionReason, decide, select,
    select_with_default_registry, select_with_policy,
};
pub use spec::{
    CostProvenanceTier, EnhancedPromptReceipt, ModelCapabilities, ModelConfig,
    ModelOperationalStatus, ModelRouteBackend, ModelSpec, PricingSource, ProviderType,
    ReasoningEffort, ResumableTurnStreamRegistry, SequencedTurnChunk, SessionPrivacyPosture,
    TurnCostDeltaReceipt, TurnStreamEventKind, route_backend_for_model, task_category_premium_key,
    task_category_strength,
};
pub use vox_orchestrator_types::TaskCategory;
pub use vram::{
    BYTES_PER_PARAM_DEFAULT_Q4, VramFit, VramProbe, estimate_vram_fit, free_vram_mb_hint,
    infer_bytes_per_param, refresh_free_vram_hint_from_nvml, refresh_free_vram_mb_hint_from_host,
    register_vram_probe, registered_vram_probe,
};
