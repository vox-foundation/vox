use crate::spec::types::*;
use serde::{Deserialize, Serialize};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, strum::Display, Serialize, Deserialize,
)]
pub enum SecretId {
    GeminiApiKey,
    OpenRouterApiKey,
    OpenRouterModel,
    OpenaiApiKey,
    OpenaiModel,
    OpenaiBaseUrl,
    GeminiModel,
    TogetherFinetuneModel,
    GeminiDirectModel,
    OpenRouterGeminiModel,
    VoxPopuliLocalOllamaUrl,
    AnthropicApiKey,
    OllamaUrl,
    OllamaModel,
    HuggingFaceToken,
    ForgeToken,
    /// Expo / EAS access token for `eas` CLI build & submit flows.
    ExpoToken,
    GroqApiKey,
    CerebrasApiKey,
    MistralApiKey,
    DeepSeekApiKey,
    SambaNovaApiKey,
    CustomOpenaiApiKey,
    V0ApiKey,
    OpenClawToken,
    /// API key for publishing skills to OpenClaw / ClawHub gateways.
    OpenClawApiKey,
    VoxOpenClawUrl,
    VoxOpenClawWsUrl,
    TogetherApiKey,
    VoxRunpodApiKey,
    VoxVastApiKey,
    VoxApiKey,
    VoxBearerToken,
    VoxDbUrl,
    VoxAppDbUrl,
    VoxDbToken,
    VoxMeshToken,
    VoxMeshWorkerToken,
    VoxMeshSubmitterToken,
    VoxMeshAdminToken,
    VoxMeshJwtHmacSecret,
    /// Wire auth scheme: "ed25519-envelope" (default) | "jwt-hs256" | "both" (P5-T1c).
    VoxMeshAuthScheme,
    /// Raw URL of this node's attestation Gist (P5-T2c).
    VoxMeshGithubAttestationGistUrl,
    VoxMeshWorkerResultVerifyKey,
    VoxNewsTwitterBearer,
    VoxSocialBlueskyHandle,
    VoxSocialBlueskyPassword,
    VoxNewsOpenCollectiveToken,
    VoxSocialRedditClientId,
    VoxSocialRedditClientSecret,
    VoxSocialRedditRefreshToken,
    VoxSocialRedditUserAgent,
    VoxSocialYoutubeClientId,
    VoxSocialYoutubeClientSecret,
    VoxSocialYoutubeRefreshToken,
    VoxSocialMastodonToken,
    VoxSocialMastodonDomain,
    VoxSocialLinkedinAccessToken,
    VoxSocialLinkedinAuthorUrn,
    VoxSocialBlueskyPdsUrl,
    VoxNewsOpenCollectiveSlug,
    VoxSocialDiscordWebhook,
    VoxSocialTwitterApiBase,
    VoxSocialLinkedinApiBase,
    VoxSocialRedditApiBase,
    VoxZenodoAccessToken,
    VoxOpenReviewEmail,
    VoxOpenReviewAccessToken,
    VoxOpenReviewPassword,
    VoxCrossrefPlusApiKey,
    VoxArxivAssistHandoffSecret,
    VoxSearchQdrantApiKey,
    PopuliApiKey,
    VoxTelemetryUploadUrl,
    VoxTelemetryUploadToken,
    /// CSV of hex Ed25519 public keys trusted to sign self-hosted OperatorFleet bundles.
    VoxTelemetryBundleSignerAllowlist,
    WebhookIngressToken,
    VoxMcpHttpBearerToken,
    VoxMcpHttpReadBearerToken,
    WebhookSigningSecret,
    /// Server key for context-envelope `obo_token` MACs.
    VoxContextEnvelopeSigningSecret,
    VoxOrcidClientId,
    VoxOrcidClientSecret,
    VoxOrcidToken,
    VoxDataCiteRepository,
    VoxDataCitePassword,
    VoxOpenAlexEmail,
    VoxSemanticScholarApiKey,
    VoxOsfApiToken,
    VoxArxivAccessToken,
    VoxNanopubSigningKeyHex,
    /// Research-trial campaign / benchmark-bundle signing key (Ed25519 private
    /// key hex). Distinct from the nanopub key (D-11); vault-only in strict mode.
    VoxResearchTrialSigningKeyHex,
    /// CSV of hex Ed25519 public keys trusted to sign research trials; unset
    /// trusts nobody.
    VoxResearchTrialSignerAllowlist,
    /// Per-user RSA nanopublication signing key, base64-encoded PKCS#8 private
    /// key (account/profile-scoped, persistable, non-shareable).
    VoxUserRsaNanopubPrivateKeyB64,
    VoxSwhidApiToken,
    TavilyApiKey,
    VoxScholarlyAdapter,
    VoxScholarlyDisable,
    VoxScholarlyDisableLive,
    VoxScholarlyDisableZenodo,
    VoxScholarlyDisableOpenReview,
    VoxOpenReviewApiBase,
    VoxOpenReviewInvitation,
    VoxOpenReviewSignature,
    VoxZenodoSandbox,
    VoxZenodoApiBase,
    VoxNewsTwitterTextChunkMax,
    VoxNewsTwitterTruncationSuffix,
    VoxSocialTwitterSummaryMarginChars,
    VoxSocialRedditSelfpostSummaryMax,
    VoxSocialHnMode,
    VoxSocialYoutubeDefaultCategoryId,
    TavilyProject,
    /// Enable Tavily `/research` deep-research tier (`VOX_TAVILY_RESEARCH`).
    VoxTavilyResearch,
    /// Sonatype Guide MCP / dependency intelligence API token.
    SonatypeGuideToken,
    VoxNewsSiteBaseUrl,
    VoxNewsRssFeedPath,
    VoxNewsPublishArmed,
    VoxZenodoAttachManifestBody,
    VoxZenodoPublishDeposition,
    VoxZenodoDraftOnly,
    VoxZenodoPublishNow,
    VoxZenodoStagingDir,
    VoxZenodoUploadAllowlist,
    VoxZenodoVerifyStagingChecksums,
    VoxZenodoRequireMetadataParity,
    VoxMcpAgentFleet,
    VoxZenodoHttpMaxAttempts,
    VoxOpenReviewHttpMaxAttempts,
    VoxScholarlyJobLockOwner,
    VoxScientiaCrossrefMailto,
    VoxScientiaResearchMeshConsumerPollEnabled,
    VoxScientiaResearchMeshConsumerPollIntervalMs,
    VoxScientiaResearchMeshIntakeWriterEnabled,
    VoxMeshBootstrapToken,
    VoxMeshBootstrapExpiresUnixMs,
    VoxIdentityKeyPath,
    VoxIdentityMasterPwd,
    VoxGithubClientId,
    VoxGithubClientSecret,
    VoxGithubOauthToken,
    VoxGoogleClientId,
    VoxGoogleClientSecret,
    VoxAuthRelayUrl,
    CoolifyWebhookUrl,
    CoolifyBaseUrl,
    CoolifyToken,
    CoolifyReadToken,
    CoolifyAppUuid,
    VoxMeshEnabled,
    VoxMeshMode,
    VoxMeshNodeId,
    VoxMeshLabels,
    VoxMeshControlAddr,
    VoxMeshRegistryPath,
    VoxMeshAdvertiseGpu,
    VoxMeshScopeId,
    VoxMeshServerStalePruneMs,
    VoxMeshA2aMaxMessages,
    VoxMeshA2aLeaseMs,
    VoxMeshHttpRateLimit,
    VoxMeshVisibility,
    VoxMeshDonationPolicyJson,
    VoxMeshDonationPolicyPath,
    VoxOrchestratorEnabled,
    VoxOrchestratorMaxAgents,
    VoxOrchestratorLockTimeoutMs,
    VoxOrchestratorToestubGate,
    VoxOrchestratorMaxDebugIterations,
    VoxOrchestratorMaxToestubDebugIterations,
    VoxOrchestratorMaxSocratesDebugIterations,
    VoxOrchestratorLogLevel,
    VoxOrchestratorFallbackSingle,
    VoxOrchestratorMinAgents,
    VoxOrchestratorScalingThreshold,
    VoxOrchestratorIdleRetirementMs,
    VoxOrchestratorScalingEnabled,
    VoxOrchestratorCostPreference,
    VoxOrchestratorScalingLookback,
    VoxOrchestratorResourceWeight,
    VoxOrchestratorResourceCpuMult,
    VoxOrchestratorResourceMemMult,
    VoxOrchestratorResourceExponent,
    VoxOrchestratorScalingProfile,
    VoxOrchestratorMaxSpawnPerTick,
    VoxOrchestratorScalingCooldownMs,
    VoxOrchestratorUrgentRebalanceThreshold,
    VoxOrchestratorSocratesGateShadow,
    VoxOrchestratorSocratesGateEnforce,
    VoxOrchestratorSocratesReputationRouting,
    VoxOrchestratorSocratesReputationWeight,
    VoxOrchestratorTrustGateRelaxEnabled,
    VoxOrchestratorTrustGateRelaxMinReliability,
    VoxOrchestratorTrustEwmaAlpha,
    VoxOrchestratorTrustProvisionalThreshold,
    VoxOrchestratorTrustTrustedThreshold,
    VoxOrchestratorTrustAutoApproveMin,
    VoxOrchestratorMigrationV2Enabled,
    VoxOrchestratorMigrationLegacyFallback,
    VoxOrchestratorMeshControlUrl,
    VoxOrchestratorPopuliInferenceBaseUrl,
    VoxOrchestratorMeshPollIntervalSecs,
    VoxOrchestratorMeshHttpTimeoutMs,
    VoxOrchestratorMeshRoutingExperimental,
    VoxOrchestratorMeshRebalanceOnRemoteSchedulableDrop,
    VoxOrchestratorMeshReplayQueuedRoutesOnRemoteSchedulableDrop,
    VoxOrchestratorMeshTrainingRoutingExperimental,
    VoxOrchestratorMeshTrainingBudgetPressure,
    VoxOrchestratorMeshRemoteExecuteExperimental,
    VoxOrchestratorMeshRemoteExecuteReceiverAgent,
    VoxOrchestratorMeshRemoteExecuteSenderAgent,
    VoxOrchestratorMeshRemoteResultPollIntervalSecs,
    VoxOrchestratorMeshRemoteResultMaxMessagesPerPoll,
    VoxOrchestratorMeshRemoteWorkerPollIntervalSecs,
    VoxOrchestratorMeshRemoteLeaseGatingEnabled,
    VoxOrchestratorMeshRemoteLeaseGatedRoles,
    VoxOrchestratorChatmlStrict,
    VoxOrchestratorCompletionGroundingShadow,
    VoxOrchestratorCompletionGroundingEnforce,
    /// Env override for orchestrator `completion_markdown_link_audit_enabled` (after Vox.toml merge).
    VoxOrchestratorCompletionMarkdownLinkAuditEnabled,
    VoxOrchestratorPlanningLlmSynthesisEnabled,
    VoxOrchestratorPlanningLlmSynthesisModel,
    VoxOrchestratorPlanningEnabled,
    VoxOrchestratorPlanningRouterEnabled,
    VoxOrchestratorPlanningReplanEnabled,
    VoxOrchestratorPlanningWorkflowHandoffEnabled,
    VoxOrchestratorPlanningShadowMode,
    VoxOrchestratorResearchModelEnabled,
    VoxOrchestratorPlanningAutoModeEnabled,
    VoxOrchestratorPlanningRolloutPercent,
    VoxOrchestratorPlanAdequacyShadow,
    VoxOrchestratorPlanAdequacyEnforce,
    VoxOrchestratorContextLifecycleShadow,
    VoxOrchestratorContextLifecycleEnforce,
    VoxOrchestratorSocratesGateAutoMode,
    VoxOrchestratorSocratesGateThreshold,
    VoxOrchestratorAttentionEnabled,
    VoxOrchestratorAttentionBudgetMs,
    VoxOrchestratorAttentionAlertThreshold,
    VoxOrchestratorAttentionInterruptCostMs,
    VoxOrchestratorTlxMental,
    VoxOrchestratorTlxTemporal,
    VoxOrchestratorTlxFrustration,
    VoxOrchestratorTlxTrustDiscount,
    VoxOrchestratorTierGateEntropyThreshold,
    VoxOrchestratorTierGateMinObservations,
    VoxOrchestratorInterruptionCalPlanGain,
    VoxOrchestratorInterruptionCalA2AGain,
    VoxOrchestratorInterruptionCalBacklogPenalty,
    VoxOrchestratorAttentionTrustRoutingWeight,
    VoxOrchestratorRepoShardSpecializationWeight,
    VoxOrchestratorRepoShardValidationFailurePenalty,
    VoxOrchestratorRepoReduceConflictCooldownPenalty,
    VoxOrchestratorRepoReduceConflictCooldownMs,
    VoxOrchestratorExecTimeBudgetEnabled,
    VoxOrchestratorExecTimeSafetyMultiplier,
    VoxOrchestratorExecTimeTimeoutRateAlert,
    VoxOrchestratorExecTimeDefaultBudgetMs,
    VoxOrchestratorExecTimeHistoryWindowDays,
    VoxOrchestratorCampaignId,
    /// Env override for orchestrator `agentos_aci_envelope_enabled` (after Vox.toml merge).
    VoxOrchestratorAgentosAciEnvelopeEnabled,
    /// Env override for orchestrator `agentos_guardrail_kernel_enabled`.
    VoxOrchestratorAgentosGuardrailKernelEnabled,
    /// Env override for orchestrator `agentos_checkpoint_hints_enabled`.
    VoxOrchestratorAgentosCheckpointHintsEnabled,
    VoxRepositoryRoot,
    VoxProviderDailyLimitDefault,
    VoxProviderLimitProviders,
    VoxProviderDailyLimitsFile,
    VoxProviderDailyLimitsJson,
    PopuliModel,
    VoxOpenRouterCatalogMinRefreshIntervalSecs,
    VoxOpenRouterCatalogRefreshJitterMs,
    VoxOrchestratorHarnessCompletionGuard,
    /// Stress integration tests only: periodic stderr progress in `crates/vox-orchestrator/tests/stress_test.rs`.
    /// Not merged into orchestrator `merge_env_overrides`; read via `resolve_secret`.
    VoxOrchestratorStressDebug,
    VoxOrchestratorMeshExecLeaseReconcile,
    VoxOrchestratorMeshExecLeaseAutoRevoke,
    VoxWorkspaceRoot,
    VoxOrchestratorDaemonSocket,
    /// Shared secret for authenticating `vox-orchestrator-d` TCP connections
    /// (T0.2). Optional: the daemon auto-generates one at startup when unset.
    VoxOrchestratorDaemonToken,
    VoxModel,
    VoxBudgetUsd,
    VoxDataDir,
    VoxMcpBinary,
    VoxGamifyEnabled,
    VoxGamifyMode,
    VoxWebRunMode,
    VoxOpenRouterClassifierEnabled,
    VoxSocialWorthinessScoreMin,
    VoxSocialChannelWorthinessFloors,
    VoxSyndicationTemplateProfile,
    VoxNewsScanRecursive,
    VoxGenericApiKey,
    VoxMeshHttpJoin,
    VoxMeshHttpHeartbeatSecs,
    VoxMeshA2aStorePath,
    VoxMeshExecLeaseStorePath,
    VoxMeshDispatchStorePath,
    VoxMeshHttpMaxBodyBytes,
    VoxMeshReplayPersist,
    VoxMeshReplayStatePath,
    VoxMensExperimentalOptimizer,
    VoxCloudMaxBudget,
    VoxCloudPriceTtl,
    VoxCloudImage,
    VoxCloudMaxRuntime,
    VoxGpuModel,
    VoxGpuVramMb,
    VoxMeshTrain,
    VoxMeshRank,
    VoxBaseModel,
    VoxTrainProfile,
    VoxQwen35NativeCutover,
    VoxAllowQwen2Native,
    VoxMensTrainJsonlStrict,
    VoxVramOverrideGb,
    VoxCandleDevice,
    VoxQuestioningMirrorGlobalAttention,
    VoxMcpOrchestratorDaemonRepositoryIdStrict,
    /// Umbrella for MCP daemon read-RPC pilots (today: status tool only).
    VoxMcpOrchestratorRpcReads,
    /// `vox_orchestrator_status` attaches `orch.status` from the aligned daemon.
    VoxMcpOrchestratorStatusToolRpc,

    VoxQuestioningMaxAttentionMs,
    VoxOratioLogitBiasStrength,
    VoxOratioLogitBiasMaxTokens,
    VoxOratioLogitForbidTokens,
    VoxOratioConstrainedTrie,
    VoxOratioConstrainedPhrases,
    VoxOratioTrieStuckSteps,
    VoxOratioSpeechLexiconPath,
    VoxOratioSessionHotwords,
    VoxOratioMaxBiasPhrases,
    VoxOratioContextualBias,
    VoxOratioAcousticPreprocessBudgetMs,
    VoxOratioModel,
    VoxOratioRevision,
    VoxOratioCuda,
    VoxOratioLanguage,
    VoxOratioChunkSec,
    VoxOratioChunkOverlapSec,
    VoxOratioEmitPartialPath,
    VoxOratioStreamTokens,
    VoxOratioSeed,
    VoxOratioVerbose,
    VoxOratioTask,
    VoxOratioNoSpeechThreshold,
    VoxPopuliModel,
    VoxPopuliTemperature,
    VoxPopuliMaxTokens,
    VoxSearchBm25K1,
    VoxSearchBm25B,
    VoxSearchRrfK,
    VoxSearchQdrantUrl,
    VoxSearchQdrantCollection,
    VoxSearchQdrantVectorName,
    VoxSearchTantivyRoot,
    VoxSearchPreferRrf,
    VoxSearchTavilyEnabled,
    VoxSearchTavilyDepth,
    VoxSearchTavilyMaxResults,
    VoxSearchTavilyOnEmpty,
    VoxSearchTavilyOnWeak,
    VoxSearchTavilyBudget,
    VoxSearchSearxngUrl,
    VoxSearchSearxngMaxResults,
    VoxSearchSearxngMaxScrape,
    VoxSearchSearxngEngines,
    VoxSearchSearxngLanguage,
    VoxSearchDdgFallbackDisabled,
    /// Task 8e: when truthy, `SearchPolicy::from_env` forces
    /// `web_research_enabled = false` so no code path can reach a live web
    /// search engine — set by `vox-orchestrator-mcp`'s hermetic test ctors
    /// (`src/lib.rs` and `tests/common/mod.rs`), never by production code.
    VoxSearchWebResearchDisabled,
    VoxSearchScraperTimeout,
    VoxSearchScraperRobotsRespect,
    VoxSearchScraperMinDensity,
    VoxSearchMaxHops,
    /// When truthy, skip persisting SearXNG/DDG/Tavily web hits into `search_documents`.
    VoxSearchPersistWebHitsDisabled,
    VoxSearchNoveltyMinScore,
    VoxResearchFreeTier,
    VoxResearchFreeTierModels,
    /// Embedding model id (`VOX_EMBEDDING_MODEL`); non-secret config surfaced via secrets resolver for parity.
    VoxEmbeddingModel,
    VoxSocialWorthinessEnforce,
    VoxReviewRepositoryId,
    VoxRegistryToken,
    VoxPmAllowGitUnverified,
    VoxCoderabbitGithubPerPage,
    VoxScriptCacheMaxEntries,
    VoxScriptCacheMaxSizeMb,
    VoxEvalMinParseRate,
    VoxEvalMinCoverage,
    VoxEvalStrict,
    VoxBenchmarkTelemetry,
    VoxSyntaxKTelemetry,
    VoxOpenclawSidecarDisable,
    VoxMeshCodexTelemetry,
    VoxOratioBackend,
    VoxOratioAcousticPreprocess,
    VoxOratioRmsTargetDbfs,
    VoxOratioRoutingSessionCap,
    VoxOratioRoutingSessionTtlSecs,
    VoxOratioStreamPartialQuietMs,
    VoxOratioStreamMaxWaitMs,
    VoxOratioConfig,
    VoxOratioToolRouteMinConfidence,
    VoxOratioVad,
    VoxOratioVadEnergyThreshold,
    VoxOratioVadMergeGapMs,
    VoxOratioSherpaModelDir,
    VoxOratioSherpaHfModel,
    VoxOratioSherpaModel,
    VoxMcpHttpHost,
    VoxMcpHttpPort,
    VoxMcpHttpRateLimitPerMinute,
    VoxMcpHttpAllowedTools,
    VoxMcpHttpReadRoleAllowedTools,
    VoxMcpHttpEnabled,
    VoxMcpHttpAllowUnauthenticated,
    VoxMcpHttpRequireForwardedHttps,
    VoxMcpHttpHealthAuth,
    VoxMcpHttpTrustXForwardedFor,
    VoxMcpHttpPublicEvalEnabled,
    VoxMcpHttpTlsCert,
    VoxMcpHttpTlsKey,
    VoxMcpHttpBehindTunnel,
    VoxMeshMaxStaleMs,
    VoxMcpLlmCostEvents,
    VoxMcpGrammarMask,
    VoxMcpDecodePolicy,
    VoxAnthropicDirect,
    VoxOpenrouterHttpReferer,
    VoxOpenrouterAppTitle,
    VoxOpenrouterRouteHint,
    VoxCostPreference,
    VoxDogfoodTracePath,
    VoxBrowserLlmContextChars,
    VoxOllamaHost,
    VoxDashHost,
    VoxDashPort,
    VoxDashboardEnabled,
    VoxDashboardPort,
    VoxDashboardAutoOpen,
    VoxSubmitTaskBypassQuestioningGate,
    VoxWebTanstackStart,
    VoxLudusExperiment,
    VoxGroqChatCompletionsUrl,
    VoxCerebrasChatCompletionsUrl,
    VoxMistralChatCompletionsUrl,
    VoxDeepseekChatCompletionsUrl,
    VoxSambanovaChatCompletionsUrl,
    VoxAnthropicChatCompletionsUrl,
    VoxSearchPolicyVersion,
    VoxSearchMemoryVectorWeight,
    VoxSearchChunkVectorWeight,
    VoxSearchVerificationQualityThreshold,
    VoxSearchRepoMaxFiles,
    VoxSearchRepoSkipDirs,
    VoxGithubSha,
    VoxEmitExpressServer,
    VoxOrchestratorEventLog,
    VoxJsonOutput,
    VoxBenchmarkDir,
    VoxWebViteSmoke,
    VoxGuiPlaywright,
    VoxLineEndingsHead,
    VoxLineEndingsBase,
    VoxMensScorecardMaxTokens,
    VoxOpenclawSidecarExpectVersion,
    VoxCliGlobalJson,
    VoxToestubMaxRustParseFailures,
    VoxBuildTimingsBudgetWarn,
    VoxBuildTimingsBudgetFail,
    VoxScriptRelease,
    VoxCargoBin,
    SkipCudaFeatureCheck,
    VoxLudusChannel,
    VoxLudusMcpToolArgs,
    VoxLudusEmergencyOff,
    VoxLudusSessionEnabled,
    VoxLudusSessionMode,
    VoxLudusExperimentRewardMult,
    VoxSecretGuardGitRef,
    VoxMeshFederationSigningKey,
    VoxRoutingPreferMesh,
    VoxAutoModelStrategy,
    VoxAutoRoutingPriority,
    VoxGeminiRoutePolicy,
    VoxHfChatModel,
    VoxHfDedicatedChatModel,
    VoxHfDedicatedChatUrl,
    VoxHfRouterChatCompletionsUrl,
    VoxOpenRouterChatModel,
    VoxRoutingExplorationEpsilon,
    VoxRoutingHardPinModel,
    VoxRoutingMaxSpendUsdPerSession,
    VoxRoutingProfile,
    VoxRoutingProviderAllowlist,
    VoxRoutingProviderDenylist,
    VoxCapabilityRequireImageGeneration,
    VoxCapabilityRequireToolUse,
    VoxCapabilityRequireReasoning,
    VoxCapabilityRequireWebSearch,
    VoxCapabilityPreferReasoning,
    VoxCapabilityImageGenerationModel,
    VoxCapabilityVisionModel,
    VoxCapabilityCodeGenModel,
    TogetherTuningTemperature,
    TogetherTuningTopP,
    GeminiTuningTemperature,
    GeminiTuningTopP,
    OllamaTuningTemperature,
    OllamaTuningTopP,
    OllamaTuningNumCtx,
    OpenaiTuningTemperature,
    OpenaiTuningTopP,
    AnthropicTuningTemperature,
    AnthropicTuningTopP,
    VoxChatResearchEnabled,
    /// OpenAlex API key (`VOX_OPENALEX_API_KEY`) for scholarly work-graph queries.
    VoxOpenAlexApiKey,
    /// Optional HTTP endpoint override (`VOX_MINICHECK_ENDPOINT`) for MiniCheck verification.
    VoxMinicheckEndpoint,
    /// Optional model ID override (`VOX_MINICHECK_MODEL`) for calibrated hybrid MiniCheck verification.
    VoxMinicheckModel,
    /// Base URL override (`VOX_OMLX_BASE_URL`) for local Apple Silicon `oMLX` inference server.
    VoxOmlxBaseUrl,
    /// Optional API key (`VOX_OMLX_API_KEY`) for local Apple Silicon `oMLX` inference server.
    VoxOmlxApiKey,
}

pub const ALL_CHAT_OPTIONALS: &[SecretId] = &[
    // The OpenRouter key is the primary cloud credential (blocking in Cloud mode
    // via CHAT_CLOUD_PRIMARY), but it must still be *observable* as an optional
    // capability in Local/Dev mode like every sibling provider — otherwise
    // `vox secrets status` silently omits it. This list never contributes to the
    // blocking set, so OpenRouter remains non-blocking in Dev.
    SecretId::OpenRouterApiKey,
    SecretId::GeminiApiKey,
    SecretId::OpenaiApiKey,
    SecretId::AnthropicApiKey,
    SecretId::HuggingFaceToken,
    SecretId::GroqApiKey,
    SecretId::CerebrasApiKey,
    SecretId::MistralApiKey,
    SecretId::DeepSeekApiKey,
    SecretId::SambaNovaApiKey,
    SecretId::CustomOpenaiApiKey,
    SecretId::VoxOpenRouterChatModel,
    SecretId::OpenRouterGeminiModel,
    SecretId::VoxHfChatModel,
    SecretId::VoxHfDedicatedChatUrl,
    SecretId::VoxHfDedicatedChatModel,
    SecretId::VoxAutoModelStrategy,
    SecretId::VoxAutoRoutingPriority,
    SecretId::VoxGeminiRoutePolicy,
    SecretId::VoxRoutingProfile,
    SecretId::VoxRoutingExplorationEpsilon,
    SecretId::VoxRoutingMaxSpendUsdPerSession,
    SecretId::VoxRoutingProviderAllowlist,
    SecretId::VoxRoutingProviderDenylist,
    SecretId::VoxCapabilityRequireImageGeneration,
    SecretId::VoxCapabilityRequireToolUse,
    SecretId::VoxCapabilityRequireReasoning,
    SecretId::VoxCapabilityRequireWebSearch,
    SecretId::VoxCapabilityPreferReasoning,
    SecretId::VoxCapabilityImageGenerationModel,
    SecretId::VoxCapabilityVisionModel,
    SecretId::VoxCapabilityCodeGenModel,
    SecretId::VoxRoutingHardPinModel,
    SecretId::VoxHfRouterChatCompletionsUrl,
    SecretId::VoxOmlxBaseUrl,
    SecretId::VoxOmlxApiKey,
];

pub const CHAT_CLOUD_PRIMARY: &[SecretId] = &[SecretId::OpenRouterApiKey];

impl std::str::FromStr for SecretId {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let clean = s.trim().to_uppercase();
        for reg in crate::spec::ALL_REGISTRIES {
            for spec in *reg {
                if spec.canonical_env.to_uppercase() == clean {
                    return Ok(spec.id);
                }
                for alias in spec.aliases {
                    if alias.to_uppercase() == clean {
                        return Ok(spec.id);
                    }
                }
                if format!("{:?}", spec.id).to_uppercase() == clean {
                    return Ok(spec.id);
                }
            }
        }
        Err(format!("Unknown SecretId: {}", s))
    }
}

impl SecretId {
    #[must_use]
    pub const fn metadata(self) -> SecretMetadata {
        match self {
            SecretId::GeminiApiKey
            | SecretId::OpenRouterApiKey
            | SecretId::OpenaiApiKey
            | SecretId::AnthropicApiKey
            | SecretId::HuggingFaceToken
            | SecretId::ExpoToken
            | SecretId::GroqApiKey
            | SecretId::CerebrasApiKey
            | SecretId::MistralApiKey
            | SecretId::DeepSeekApiKey
            | SecretId::SambaNovaApiKey
            | SecretId::CustomOpenaiApiKey
            | SecretId::TogetherApiKey
            | SecretId::VoxRunpodApiKey
            | SecretId::VoxVastApiKey
            | SecretId::PopuliApiKey
            | SecretId::V0ApiKey
            | SecretId::OpenClawToken
            | SecretId::OpenClawApiKey
            | SecretId::VoxSearchQdrantApiKey
            | SecretId::VoxCrossrefPlusApiKey
            | SecretId::VoxZenodoAccessToken
            | SecretId::VoxOrcidClientId
            | SecretId::VoxOrcidClientSecret
            | SecretId::VoxOrcidToken
            | SecretId::VoxDataCiteRepository
            | SecretId::TavilyApiKey
            | SecretId::TavilyProject
            | SecretId::VoxTavilyResearch
            | SecretId::SonatypeGuideToken
            | SecretId::VoxDataCitePassword
            | SecretId::VoxOpenAlexEmail
            | SecretId::VoxOpenAlexApiKey
            | SecretId::VoxSemanticScholarApiKey
            | SecretId::VoxOsfApiToken
            | SecretId::VoxArxivAccessToken
            | SecretId::VoxNanopubSigningKeyHex
            | SecretId::VoxSwhidApiToken
            | SecretId::VoxIdentityKeyPath
            | SecretId::VoxGithubClientId
            | SecretId::VoxGithubClientSecret
            | SecretId::VoxGithubOauthToken
            | SecretId::VoxGoogleClientId
            | SecretId::VoxGoogleClientSecret
            | SecretId::VoxAuthRelayUrl
            | SecretId::CoolifyToken
            | SecretId::CoolifyReadToken
            | SecretId::TogetherTuningTemperature
            | SecretId::TogetherTuningTopP
            | SecretId::GeminiTuningTemperature
            | SecretId::GeminiTuningTopP
            | SecretId::OllamaTuningTemperature
            | SecretId::OllamaTuningTopP
            | SecretId::OllamaTuningNumCtx
            | SecretId::OpenaiTuningTemperature
            | SecretId::OpenaiTuningTopP
            | SecretId::AnthropicTuningTemperature
            | SecretId::AnthropicTuningTopP
            | SecretId::VoxIdentityMasterPwd => SecretMetadata {
                class: SecretClass::Integration,
                material_kind: SecretMaterialKind::ApiKey,
                persistable_account_secret: true,
                shareable: true,
                device_local_only: false,
                allow_env_in_strict: true,
                allow_compat_sources_in_strict: true,
                rotation_policy: RotationPolicy::Periodic,
                taxonomy_class: TaxonomyClass::AuxTooling,
                lifecycle: LifecycleMeta::MANUAL,
            },
            // Per-user RSA nanopub signing key: a persistable account secret that
            // is NOT shareable (per-user private key) and is rotated manually.
            SecretId::VoxUserRsaNanopubPrivateKeyB64 => SecretMetadata {
                class: SecretClass::Integration,
                material_kind: SecretMaterialKind::ApiKey,
                persistable_account_secret: true,
                shareable: false,
                device_local_only: false,
                // A private signing key must be vault-only in strict mode: never
                // sourced from the environment or compat fallbacks.
                allow_env_in_strict: false,
                allow_compat_sources_in_strict: false,
                rotation_policy: RotationPolicy::Manual,
                taxonomy_class: TaxonomyClass::ScholarlyPublication,
                lifecycle: LifecycleMeta::MANUAL,
            },
            // Research-trial private signing key: vault-only in strict mode, never
            // from the environment or compat fallbacks (D-07, D-11); not shareable.
            SecretId::VoxResearchTrialSigningKeyHex => SecretMetadata {
                class: SecretClass::Integration,
                material_kind: SecretMaterialKind::ApiKey,
                persistable_account_secret: true,
                shareable: false,
                device_local_only: false,
                allow_env_in_strict: false,
                allow_compat_sources_in_strict: false,
                rotation_policy: RotationPolicy::Manual,
                taxonomy_class: TaxonomyClass::ScholarlyPublication,
                lifecycle: LifecycleMeta::MANUAL,
            },
            SecretId::WebhookSigningSecret
            | SecretId::VoxOpenReviewAccessToken
            | SecretId::VoxOpenReviewPassword
            | SecretId::VoxOpenReviewEmail
            | SecretId::VoxSocialRedditClientId
            | SecretId::VoxSocialRedditClientSecret
            | SecretId::VoxSocialRedditRefreshToken
            | SecretId::VoxSocialRedditUserAgent => SecretMetadata {
                class: SecretClass::Integration,
                material_kind: SecretMaterialKind::ApiKey,
                persistable_account_secret: true,
                shareable: true,
                device_local_only: false,
                allow_env_in_strict: false,
                allow_compat_sources_in_strict: false,
                rotation_policy: RotationPolicy::Periodic,
                taxonomy_class: TaxonomyClass::AuxTooling,
                lifecycle: LifecycleMeta::MANUAL,
            },
            _ => SecretMetadata {
                class: SecretClass::Operator,
                material_kind: SecretMaterialKind::ApiKey,
                persistable_account_secret: false,
                shareable: false,
                device_local_only: true,
                allow_env_in_strict: true,
                allow_compat_sources_in_strict: true,
                rotation_policy: RotationPolicy::Manual,
                taxonomy_class: TaxonomyClass::AuxTooling,
                lifecycle: LifecycleMeta::MANUAL,
            },
        }
    }

    #[must_use]
    pub const fn spec(self) -> &'static SecretSpec {
        let mut i = 0;
        while i < super::ALL_REGISTRIES.len() {
            let reg = super::ALL_REGISTRIES[i];
            let mut j = 0;
            while j < reg.len() {
                if reg[j].id as u32 == self as u32 {
                    return &reg[j];
                }
                j += 1;
            }
            i += 1;
        }
        panic!("SecretId must exist in SPECS")
    }
}

#[cfg(test)]
mod tests {
    use super::SecretId;

    #[test]
    fn metadata_and_spec_resolve_for_known_id() {
        let id = SecretId::AnthropicApiKey;
        let meta = id.metadata();
        assert_eq!(
            meta.material_kind,
            crate::spec::types::SecretMaterialKind::ApiKey
        );
        let spec = id.spec();
        assert_eq!(spec.id as u32, id as u32);
    }

    #[test]
    fn research_trial_signing_key_is_vault_only_in_strict() {
        let id = SecretId::VoxResearchTrialSigningKeyHex;
        let meta = id.metadata();
        assert!(!meta.allow_env_in_strict);
        assert!(!meta.allow_compat_sources_in_strict);
        assert!(!meta.shareable);
        assert_eq!(
            id.spec().canonical_env,
            "VOX_RESEARCH_TRIAL_SIGNING_KEY_HEX"
        );
    }

    #[test]
    fn research_trial_signer_allowlist_is_optional_csv() {
        let spec = SecretId::VoxResearchTrialSignerAllowlist.spec();
        assert_eq!(spec.canonical_env, "VOX_RESEARCH_TRIAL_SIGNER_ALLOWLIST");
        assert_eq!(spec.policy, crate::policy::SecretPolicy::optional_skip());

        let bundle_spec = SecretId::VoxTelemetryBundleSignerAllowlist.spec();
        assert_eq!(
            bundle_spec.canonical_env,
            "VOX_TELEMETRY_BUNDLE_SIGNER_ALLOWLIST"
        );
        assert_eq!(
            bundle_spec.policy,
            crate::policy::SecretPolicy::optional_skip()
        );
    }

    #[test]
    fn research_trial_ids_resolve_to_specs() {
        for id in [
            SecretId::VoxResearchTrialSigningKeyHex,
            SecretId::VoxResearchTrialSignerAllowlist,
        ] {
            assert_eq!(id.spec().id as u32, id as u32);
        }
    }

    #[test]
    fn scholarly_and_minicheck_ids_resolve_to_specs() {
        for (id, expected_env) in [
            (SecretId::VoxOpenAlexApiKey, "VOX_OPENALEX_API_KEY"),
            (SecretId::VoxMinicheckEndpoint, "VOX_MINICHECK_ENDPOINT"),
            (SecretId::VoxMinicheckModel, "VOX_MINICHECK_MODEL"),
        ] {
            let spec = id.spec();
            assert_eq!(spec.id as u32, id as u32);
            assert_eq!(spec.canonical_env, expected_env);
            assert_eq!(spec.policy, crate::policy::SecretPolicy::optional_skip());
        }
    }

    #[test]
    fn omlx_ids_resolve_to_device_local_optional_specs() {
        for (id, expected_env) in [
            (SecretId::VoxOmlxBaseUrl, "VOX_OMLX_BASE_URL"),
            (SecretId::VoxOmlxApiKey, "VOX_OMLX_API_KEY"),
        ] {
            let spec = id.spec();
            assert_eq!(spec.id as u32, id as u32);
            assert_eq!(spec.canonical_env, expected_env);
            assert_eq!(spec.policy, crate::policy::SecretPolicy::optional_skip());
            assert!(id.metadata().device_local_only);
        }
    }
}
