//! Pure-types L0 leaf for vox-orchestrator: agent/task IDs, file affinity, switch actions, provider catalogs.
//!
//! No async runtime, no DB. Consumers wanting just the wire/data shape depend
//! here instead of pulling in the full orchestrator.

// AUTO-GENERATED parts included below.

pub mod agent_types;
pub mod clutch;
pub mod concilium;
pub mod gsd;
pub mod merge_outcome;
pub mod pity_types;
pub mod pricing;
pub mod project_capsule;
pub mod routing_values;
pub mod socrates_policy;
pub mod task_priority;
pub mod trust;
pub mod vcs_capability;
pub mod workspace_context;

pub use clutch::{BudgetAggressiveness, ClutchProfile, QualityLevel, ResolvedClutch};
pub use concilium::{
    CausalSwarmStamp, ComputeNodeStatus, ComputeTier, ConciliumAgentLane,
    ConciliumPilotActionInput, ConciliumPilotActionKind, ConciliumPilotActionResult,
    ConciliumSnapshotDto, ConciliumSpanBar, ConciliumSpanKind, ConciliumWakeupArc,
    DockedSwarmWorkerPill, FileLockCellDto, HybridComputeNodeCardDto, PopuliPlacementDto,
    SequenceBoardEntry, SequenceBoardFilter, SwarmWorkerStatus, SwarmWorkspaceMode,
};
pub use gsd::{
    GsdDocument, GsdDocumentKind, GsdMilestone, GsdMilestoneStatus, GsdPhase, GsdPhaseStatus,
    GsdPlanWave, GsdProgressSnapshot, GsdRequirement, GsdWaveTask,
};
pub use pity_types::{DispatchTargetKind, PitySchedulePolicy, PityScoreBreakdown};
pub use pricing::PricingSource;
pub use project_capsule::{
    AgentSourceKind, CapsuleRepoMode, IntentLeaseSpec, IntentScopeKind, ProjectCapsuleV1,
    ProjectId, ProjectPriorityTier, ProjectRepoBinding, validate_project_slug,
};
pub use routing_values::{CostPreference, RoutingProfile};
pub use socrates_policy::{
    CragEscalationPolicy, EscalationReason, ResearchContinuumMode, ResearchContinuumTier,
};
pub use task_priority::TaskPriority;
pub use vcs_capability::{
    BranchCreate, BranchName, BranchNameError, RemoteId, WorkingTreeWrite, WorkspaceId,
};
pub use workspace_context::{
    CodeLanguage, ContextDetectionTier, RepoContextHints, ResolvedWorkspaceContext,
    SpokeRoutingPolicy, TurnContextInput, WorkspaceTargetProfile, detect_prompt_language_cue,
    resolve_repo_baseline_profile, resolve_workspace_turn_context,
};

pub use agent_types::{
    AccessKind, AgentId, AgentIdGenerator, BatchId, ChangeId, CorrelationId,
    CorrelationIdGenerator, FileAffinity, IdParseError, LockToken, PrioritySource, SnapshotId,
    SnapshotIdGenerator, SwitchAccessMode, SwitchAction, SwitchActionType, TaskId, TaskIdGenerator,
};
pub use merge_outcome::{DaemonId, MergeOutcome};
pub use trust::{ContextTrustTier, FindingTier, tier_for_curated, tier_for_knowledge_node_type};
include!(concat!(env!("OUT_DIR"), "/generated_providers.rs"));

/// Pinned **Inference Endpoint** (dedicated deployment) with an explicit OpenAI-compatible chat URL.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HuggingFaceDedicatedEndpoint {
    pub model: String,
    pub chat_completions_url: String,
    pub bearer_token: Option<String>,
}

/// Resolved router endpoint for chat; bearer token is optional for some public models but usually required.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HuggingFaceRouterEndpoint {
    pub model: String,
    pub chat_completions_url: String,
    pub bearer_token: Option<String>,
}

/// Normalized HTTP/backend lane for chat route telemetry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatRouteBackend {
    /// Google AI Studio / Generative Language API (direct).
    GeminiDirect,
    OpenRouter,
    /// Local Ollama / Mens (`PopuliLocal`).
    Ollama,
    /// Remote Populi mesh node over LAN.
    PopuliMesh,
    /// Aggregators, dedicated endpoints, BYOK OpenAI-compatible, and other non-native lanes.
    CascadeFallback,
    /// Vox-trained MENS checkpoint at 127.0.0.1:11434 (custom wire protocol).
    VoxLocal,
    /// Apple Silicon oMLX server at 127.0.0.1:8000/v1 (OpenAI/Anthropic compat + tiered prefix KV cache).
    OmlxLocal,
}

/// Resolved high-level route before HTTP client configuration.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind")]
pub enum ChatProviderRouteKind {
    /// Explicit base URL + model (BYOK / custom endpoint).
    ManualOpenAiCompatible {
        base_url: String,
        model: String,
        bearer: Option<String>,
    },
    /// Local Ollama-compatible OpenAI chat API (`{base}/v1/chat/completions`).
    PopuliLocal { base_url: String, model: String },
    /// Remote mesh node API.
    PopuliMesh { base_url: String, model: String },
    /// Hugging Face Inference Providers router (OpenAI-compatible).
    HuggingFaceRouter(HuggingFaceRouterEndpoint),
    /// Pinned HF Inference Endpoint (dedicated deployment).
    HuggingFaceDedicated(HuggingFaceDedicatedEndpoint),
    /// OpenRouter chat completions.
    OpenRouter { model: String },
}

#[must_use]
pub fn route_backend_for_chat_route(route: &ChatProviderRouteKind) -> ChatRouteBackend {
    match route {
        ChatProviderRouteKind::PopuliLocal { .. } => ChatRouteBackend::Ollama,
        ChatProviderRouteKind::PopuliMesh { .. } => ChatRouteBackend::PopuliMesh,
        ChatProviderRouteKind::OpenRouter { .. } => ChatRouteBackend::OpenRouter,
        ChatProviderRouteKind::ManualOpenAiCompatible { base_url, .. } => {
            if base_url
                .to_ascii_lowercase()
                .contains("generativelanguage.googleapis.com")
            {
                ChatRouteBackend::GeminiDirect
            } else {
                ChatRouteBackend::CascadeFallback
            }
        }
        ChatProviderRouteKind::HuggingFaceRouter(_)
        | ChatProviderRouteKind::HuggingFaceDedicated(_) => ChatRouteBackend::CascadeFallback,
    }
}

#[must_use]
pub fn backend_telemetry_labels(backend: ChatRouteBackend) -> (&'static str, &'static str) {
    match backend {
        ChatRouteBackend::GeminiDirect => ("google", "direct"),
        ChatRouteBackend::OpenRouter => ("openrouter", "openrouter"),
        ChatRouteBackend::Ollama => ("mens", "populi_local"),
        ChatRouteBackend::PopuliMesh => ("mens", "populi_mesh"),
        ChatRouteBackend::CascadeFallback => ("custom", "cascade"),
        ChatRouteBackend::VoxLocal => ("vox", "local"),
        ChatRouteBackend::OmlxLocal => ("omlx", "local"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_backend_and_telemetry_labels_stay_aligned() {
        let route = ChatProviderRouteKind::ManualOpenAiCompatible {
            base_url: "HTTPS://GENERATIVELANGUAGE.GOOGLEAPIS.COM/v1beta".into(),
            model: "gemini".into(),
            bearer: None,
        };
        let backend = route_backend_for_chat_route(&route);
        assert_eq!(backend, ChatRouteBackend::GeminiDirect);
        assert_eq!(backend_telemetry_labels(backend), ("google", "direct"));

        let mesh = ChatProviderRouteKind::PopuliMesh {
            base_url: "http://mesh.local".into(),
            model: "mens".into(),
        };
        let backend = route_backend_for_chat_route(&mesh);
        assert_eq!(backend, ChatRouteBackend::PopuliMesh);
        assert_eq!(backend_telemetry_labels(backend), ("mens", "populi_mesh"));
    }
}
