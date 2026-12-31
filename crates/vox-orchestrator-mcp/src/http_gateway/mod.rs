//! Optional network gateway for `vox-mcp` (HTTP + WebSocket).
//!
//! This gateway is disabled by default. When enabled, it exposes a bounded, authenticated
//! remote-control surface intended for mobile/browser clients that connect to a **remote** host
//! running the full Vox workspace and toolchain.

mod status;
use status::*;
pub(crate) mod concilium_api;
pub(crate) mod dashboard_api;
pub(crate) mod scientia_feed;
use scientia_feed::{ResearchFeedHub, TopicMessage, spawn_scientia_feed_workers};
mod profile_info;
mod rpc_tools;
mod vcs_feed;
use rpc_tools::*;
pub mod bind_policy;
mod tls;
mod token;
mod ws;
use anyhow::{Context, Result};
use axum::Json;
use axum::extract::DefaultBodyLimit;
pub(super) use token::DashboardToken;
mod eval;
use eval::*;
#[cfg(test)]
mod floor_origin_tests;
mod origin_guard;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Router, serve};
use governor::clock::DefaultClock;
use governor::state::keyed::DefaultKeyedStateStore;
use governor::{Quota, RateLimiter};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::net::SocketAddr;
use std::num::NonZeroU32;
use std::sync::Arc;
use ws::*;

use crate::params::ToolResult;
use crate::profiles::{CallContext, CallerRole, ProfileDenial};
use crate::server_state::{ServerState, tool_json_envelope_is_error};
use crate::{canonical_tool_name, handle_tool_call, tool_registry};
pub use vox_mcp_registry::TOOL_REGISTRY;

const DEFAULT_BIND_HOST: &str = "127.0.0.1";
const DEFAULT_BIND_PORT: u16 = 3921;
const DEFAULT_RATE_LIMIT_PER_MINUTE: u32 = 120;

type IdentityRateLimiter = RateLimiter<String, DefaultKeyedStateStore<String>, DefaultClock>;

pub(super) fn new_identity_rate_limiter(calls_per_minute: u32) -> Arc<IdentityRateLimiter> {
    let n = NonZeroU32::new(calls_per_minute.max(1)).expect("rate limit min 1");
    Arc::new(RateLimiter::keyed(Quota::per_minute(n)))
}
const DEFAULT_ALLOWED_TOOLS: &[&str] = &[
    "vox_chat_message",
    "vox_plan",
    "vox_plan_status",
    "vox_gsd_status",
    "vox_gsd_progress",
    "vox_gsd_new_milestone",
    "vox_gsd_discuss_phase",
    "vox_gsd_plan_phase",
    "vox_gsd_execute_phase",
    "vox_gsd_verify_work",
    "vox_gsd_complete_milestone",
    "vox_gsd_list_documents",
    "vox_gsd_store_document",
    "vox_gsd_get_document",
    "vox_inline_edit",
    "vox_validate_file",
    "vox_validate_source",
    "vox_git_status",
    "vox_git_diff",
    "vox_workspace_modules",
    "vox_orchestrator_status",
    "vox_task_status",
    "vox_repo_index_status",
    "vox_pause_agent",
    "vox_resume_agent",
    "vox_drain_agent",
    "vox_retire_agent",
    "vox_cancel_task",
    "vox_emergency_stop",
    "vox_rebalance",
    "vox_doubt_task",
    "vox_propose_skill",
    "vox_gamify_progress_snapshot",
    "vox_gamify_notification_ack",
    "vox_gamify_notifications_ack_all",
    "vox_budget_status",
    "vox_language_surface",
    "vox_pipeline_status",
    "vox_a2a_tasks",
    "vox_oplog",
    "vox_preference_set",
    "vox_preference_get",
    "vox_attention_reset",
    "vox_trust_override",
    "vox_set_agent_budget",
    "vox_hopper_submit",
    "vox_hopper_dispatch",
    "vox_hopper_rename",
    "vox_hopper_reopen",
    "vox_hopper_cancel",
    "vox_hopper_mark_done",
    "vox_hopper_reprioritize",
    "vox_project_capsule_list",
    "vox_project_capsule_upsert",
    "vox_jj_workspace_status",
    "vox_scheduler_queue_status",
    "vox_plan_node_upsert",
    "vox_plan_node_status",
    "vox_plan_node_delete",
    "vox_plan_nodes_approve",
    "vox_resolve_approval",
    "vox_gui_preference_get",
    "vox_gui_preference_set",
    "vox_chat_session_create",
    "vox_chat_session_append",
    "vox_chat_session_rename",
    "vox_chat_session_archive",
    "vox_chat_edit_message_in_place",
    "vox_chat_regenerate",
    "vox_chat_compact_up_to",
    "vox_chat_preview_context_envelope",
    "vox_chat_compaction_get",
    "vox_chat_compaction_set",
    "vox_task_complete",
    "vox_task_retry",
    "vox_task_edit_spec",
    "vox_subagent_batch_spawn",
    "vox_subagent_control",
    "vox_workflow_list",
    "vox_workflow_inspect",
    "vox_workflow_signal",
    "vox_workflow_drain",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AccessRole {
    Read,
    Write,
}

#[derive(Clone)]
pub struct GatewayState {
    server_state: ServerState,
    bearer_token: Option<String>,
    read_bearer_token: Option<String>,
    dashboard_token: Option<DashboardToken>,
    allow_unauthenticated: bool,
    health_auth_required: bool,
    require_forwarded_https: bool,
    trust_forwarded_for: bool,
    /// `VOX_MCP_HTTP_BEHIND_TUNNEL`: a same-host tunnel/proxy makes remote callers arrive from
    /// 127.0.0.1, so no peer is treated as loopback.
    behind_tunnel: bool,
    allowed_tools: Arc<HashSet<String>>,
    read_role_eligible_tools: Arc<HashSet<String>>,
    read_role_tools_override: Option<Arc<HashSet<String>>>,
    calls_per_minute: u32,
    rate_limiter: Arc<IdentityRateLimiter>,
    pub public_eval_enabled: bool,
    pub public_eval_rate_limiter: Arc<IdentityRateLimiter>,
    /// Broadcast channel for topic-multiplexed WS messages (e.g.
    /// `scientia.queue.changed`). Each WS connection subscribes and filters by topic.
    topic_tx: tokio::sync::broadcast::Sender<TopicMessage>,
    /// Bounded research telemetry batcher, sequenced delta broadcast, and replay ring.
    research_feed: Arc<ResearchFeedHub>,
    /// Unified task hopper (Hp-T1). The dashboard `/api/v2/hopper/*` handlers
    /// program against the `HopperIntake` trait so the in-memory (Option A) impl
    /// can later be swapped for the persistent (Option B) one without touching
    /// the HTTP surface. The hopper shares the orchestrator's `EventBus`, so
    /// admitted/overridden items reach the same dashboard WS subscribers.
    hopper: Arc<dyn vox_orchestrator::hopper::HopperIntake>,
}

impl GatewayState {
    pub(crate) fn server_state(&self) -> &ServerState {
        &self.server_state
    }

    pub(crate) fn research_feed(&self) -> &Arc<ResearchFeedHub> {
        &self.research_feed
    }

    /// Gateway state for `orch.api_v2_get`: the caller already authenticated on the daemon's
    /// token-checked TCP RPC, so HTTP auth is off and the peer is loopback. GET-only is
    /// enforced by `gui_ops::inproc::api_v2_get`, not here.
    pub(crate) fn for_inproc_loopback(server_state: ServerState) -> Self {
        let hopper = crate::gui_ops::orchestrator::hopper_for(&server_state);
        let (topic_tx, _) = tokio::sync::broadcast::channel(scientia_feed::TOPIC_CHANNEL_CAPACITY);
        let research_feed = Arc::new(ResearchFeedHub::new(
            topic_tx.clone(),
            server_state.repository.repository_id.clone(),
        ));
        Self {
            server_state,
            bearer_token: None,
            read_bearer_token: None,
            dashboard_token: None,
            allow_unauthenticated: true,
            health_auth_required: false,
            require_forwarded_https: false,
            trust_forwarded_for: false,
            behind_tunnel: false,
            allowed_tools: Arc::new(HashSet::new()),
            read_role_eligible_tools: Arc::new(HashSet::new()),
            read_role_tools_override: None,
            calls_per_minute: DEFAULT_RATE_LIMIT_PER_MINUTE,
            rate_limiter: new_identity_rate_limiter(DEFAULT_RATE_LIMIT_PER_MINUTE),
            public_eval_enabled: false,
            public_eval_rate_limiter: new_identity_rate_limiter(10),
            topic_tx,
            research_feed,
            hopper,
        }
    }
    /// Minimal stub for tests — unauthenticated, no tools, no rate-limiting.
    #[cfg(test)]
    pub(crate) async fn for_test() -> Self {
        let server_state = ServerState::new_test().await;
        Self::for_test_with_state(server_state, HashSet::new()).await
    }

    /// Same as [`Self::for_test`], but takes a caller-supplied `ServerState`
    /// (so a test can share one orchestrator between the gateway and another
    /// consumer, e.g. a daemon's `orch.tool_call`) and an explicit
    /// `allowed_tools` set (`for_test`'s empty set makes every tool call fail
    /// the gateway's role-visibility check before it ever reaches the
    /// orchestrator).
    #[cfg(test)]
    pub(crate) async fn for_test_with_state(
        server_state: ServerState,
        allowed_tools: HashSet<String>,
    ) -> Self {
        let hopper = crate::gui_ops::orchestrator::hopper_for(&server_state);
        let (topic_tx, _) = tokio::sync::broadcast::channel(scientia_feed::TOPIC_CHANNEL_CAPACITY);
        let research_feed = Arc::new(ResearchFeedHub::new(
            topic_tx.clone(),
            server_state.repository.repository_id.clone(),
        ));
        Self {
            server_state,
            bearer_token: None,
            read_bearer_token: None,
            dashboard_token: None,
            allow_unauthenticated: true,
            health_auth_required: false,
            require_forwarded_https: false,
            trust_forwarded_for: false,
            behind_tunnel: false,
            allowed_tools: Arc::new(allowed_tools.clone()),
            read_role_eligible_tools: Arc::new(allowed_tools),
            read_role_tools_override: None,
            calls_per_minute: DEFAULT_RATE_LIMIT_PER_MINUTE,
            rate_limiter: new_identity_rate_limiter(DEFAULT_RATE_LIMIT_PER_MINUTE),
            public_eval_enabled: false,
            public_eval_rate_limiter: new_identity_rate_limiter(10),
            topic_tx,
            research_feed,
            hopper,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_tokens(mut self, write: Option<&str>, read: Option<&str>) -> Self {
        self.bearer_token = write.map(str::to_string);
        self.read_bearer_token = read.map(str::to_string);
        self.allow_unauthenticated = false;
        self
    }

    #[cfg(test)]
    pub(crate) fn with_behind_tunnel(mut self, on: bool) -> Self {
        self.behind_tunnel = on;
        self
    }

    #[cfg(test)]
    pub(crate) fn with_dashboard_token(mut self, token: &str) -> Self {
        self.dashboard_token = Some(DashboardToken(token.to_string()));
        self
    }
}

#[derive(Debug, Serialize)]
struct GatewayInfo {
    enabled: bool,
    bind_host: String,
    bind_port: u16,
    auth_required: bool,
    require_forwarded_https: bool,
    allowed_tools: Vec<String>,
    read_role_allowed_tools: Vec<String>,
    calls_per_minute: u32,
}

#[derive(Debug, Serialize)]
struct ToolDescriptor {
    name: String,
    description: String,
    input_schema: Value,
    product_lane: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ToolCallRequest {
    name: String,
    #[serde(default)]
    args: Value,
}

#[derive(Debug, Serialize, Deserialize)]
struct ToolCallResponse {
    success: bool,
    is_error: bool,
    result: Value,
}

#[derive(Debug, Deserialize)]
struct WsMessageIn {
    #[serde(default)]
    id: Option<String>,
    #[serde(rename = "type")]
    msg_type: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    args: Option<Value>,
}

#[derive(Debug, Serialize)]
struct WsMessageOut {
    #[serde(default)]
    id: Option<String>,
    #[serde(rename = "type")]
    msg_type: String,
    success: bool,
    #[serde(default)]
    is_error: bool,
    #[serde(default)]
    data: Value,
    #[serde(default)]
    error: Option<String>,
}

/// Returns true when `VOX_MCP_HTTP_ENABLED` is truthy.
pub fn http_gateway_enabled() -> bool {
    let result = read_bool_env(vox_secrets::SecretId::VoxMcpHttpEnabled).unwrap_or(false);
    let resolved = vox_secrets::resolve_secret(vox_secrets::SecretId::VoxMcpHttpEnabled);
    // Use tracing so this debug info honors RUST_LOG filters and never
    // corrupts stdout for callers piping the gateway output.
    tracing::debug!(
        enabled = result,
        status = ?resolved.status,
        source = ?resolved.source,
        "http gateway enablement resolved"
    );
    result
}

/// Build the production Axum [`Router`] for the HTTP gateway.
///
/// Extracted from [`spawn_http_gateway_if_enabled`] so tests can construct the same
/// router the production code uses without needing to bind a real TCP port.
pub fn build_app(state: GatewayState) -> Router {
    let app = Router::<GatewayState>::new()
        // /api/v2/* — versioned dashboard REST surface (envelope: { v, data } / { v, error })
        .merge(crate::services::routes::router())
        .nest("/api/v2", dashboard_api::router())
        .route("/health", get(http_health))
        .route("/v1/info", get(http_info))
        .route("/v1/tools", get(http_tools))
        .route("/v1/tools/call", post(http_call_tool))
        .route("/v1/profile", get(profile_info::http_profile))
        .route("/v1/eval", post(http_eval))
        .route("/v1/ws", get(http_ws))
        .route("/v1/mobile", get(http_mobile_workspace))
        .route("/v1/mobile/status", get(http_mobile_status));

    // SAFETY (CR-21): `origin_guard::check_origin_allowlist` is registered as an outer
    // middleware layer below, so Axum executes it before `CorsLayer` and rejects any
    // non-allowlisted `Origin` header with 403 Forbidden.
    let cors = tower_http::cors::CorsLayer::new()
        .allow_origin(tower_http::cors::Any)
        .allow_methods(tower_http::cors::Any)
        .allow_headers(tower_http::cors::Any)
        .expose_headers(tower_http::cors::Any);

    app.layer(cors)
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            origin_guard::check_origin_allowlist,
        ))
        .layer(DefaultBodyLimit::max(256 * 1024))
        .with_state(state)
}

/// Start the optional HTTP+WebSocket gateway in a background task.
pub fn spawn_http_gateway_if_enabled(
    state: ServerState,
) -> Result<Option<tokio::task::JoinHandle<()>>> {
    if !http_gateway_enabled() {
        return Ok(None);
    }
    spawn_http_gateway(state, resolve_bind_policy_input()).map(Some)
}

/// Evaluate the bind policy first; nothing listens unless it passes.
pub(crate) fn spawn_http_gateway(
    state: ServerState,
    bind_input: bind_policy::BindPolicyInput,
) -> Result<tokio::task::JoinHandle<()>> {
    let policy = bind_policy::evaluate_bind_policy(bind_input)?;
    let bind_host = policy.addr.ip().to_string();
    let bind_port = policy.addr.port();
    #[allow(unused_mut)]
    let mut bearer_token =
        vox_secrets::resolve_secret(vox_secrets::SecretId::VoxMcpHttpBearerToken)
            .expose()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
    let read_bearer_token =
        vox_secrets::resolve_secret(vox_secrets::SecretId::VoxMcpHttpReadBearerToken)
            .expose()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
    let allow_unauthenticated =
        read_bool_env(vox_secrets::SecretId::VoxMcpHttpAllowUnauthenticated).unwrap_or(false);

    let dashboard_token: Option<token::DashboardToken> = None;

    let public_eval_enabled =
        read_bool_env(vox_secrets::SecretId::VoxMcpHttpPublicEvalEnabled).unwrap_or(false);
    let public_eval_rate_limiter = new_identity_rate_limiter(10);

    if bearer_token.is_none()
        && read_bearer_token.is_none()
        && !allow_unauthenticated
        && !public_eval_enabled
    {
        anyhow::bail!(
            "VOX_MCP_HTTP_ENABLED=1 requires VOX_MCP_HTTP_BEARER_TOKEN or VOX_MCP_HTTP_READ_BEARER_TOKEN unless VOX_MCP_HTTP_ALLOW_UNAUTHENTICATED=1 or VOX_MCP_HTTP_PUBLIC_EVAL_ENABLED=1 is explicitly set."
        );
    }
    let require_forwarded_https =
        read_bool_env(vox_secrets::SecretId::VoxMcpHttpRequireForwardedHttps).unwrap_or(false);
    let health_auth_required =
        read_bool_env(vox_secrets::SecretId::VoxMcpHttpHealthAuth).unwrap_or(false);
    let trust_forwarded_for =
        read_bool_env(vox_secrets::SecretId::VoxMcpHttpTrustXForwardedFor).unwrap_or(false);
    let calls_per_minute =
        vox_secrets::resolve_secret(vox_secrets::SecretId::VoxMcpHttpRateLimitPerMinute)
            .expose()
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|n| *n > 0)
            .unwrap_or(DEFAULT_RATE_LIMIT_PER_MINUTE);
    let allowed_tools = Arc::new(parse_allowed_tools(&state.active_profile)?);
    let read_role_eligible_tools = Arc::new(metadata_read_role_eligible_tools());
    let read_role_tools_override = parse_read_role_allowed_tools_override()?.map(Arc::new);

    let (topic_tx, _) =
        tokio::sync::broadcast::channel::<TopicMessage>(scientia_feed::TOPIC_CHANNEL_CAPACITY);
    let research_feed = Arc::new(ResearchFeedHub::new(
        topic_tx.clone(),
        state.repository.repository_id.clone(),
    ));

    // Construct the production task hopper (Hp-T1), sharing the orchestrator's
    // EventBus so admitted/overridden items reach the same dashboard WS
    // subscribers. This is the first non-test caller of `InMemoryHopper` (B3).
    let hopper = crate::gui_ops::orchestrator::hopper_for(&state);

    let gateway_state = GatewayState {
        server_state: state,
        bearer_token: bearer_token.clone(),
        read_bearer_token,
        dashboard_token: dashboard_token.clone(),
        allow_unauthenticated,
        health_auth_required,
        require_forwarded_https,
        trust_forwarded_for,
        behind_tunnel: policy.behind_tunnel,
        allowed_tools: allowed_tools.clone(),
        read_role_eligible_tools,
        read_role_tools_override,
        calls_per_minute,
        rate_limiter: new_identity_rate_limiter(calls_per_minute),
        public_eval_enabled,
        public_eval_rate_limiter,
        topic_tx: topic_tx.clone(),
        research_feed: research_feed.clone(),
        hopper,
    };

    // Event-driven scientia feed + bounded mpsc(512) telemetry batcher reusing `state.db`.
    spawn_scientia_feed_workers(gateway_state.server_state(), research_feed);

    let app = build_app(gateway_state.clone());

    let listener = std::net::TcpListener::bind(policy.addr)
        .with_context(|| format!("failed to bind MCP HTTP gateway at {}", policy.addr))?;

    let mut info_allowed_tools: Vec<String> = allowed_tools.iter().cloned().collect();
    info_allowed_tools.sort();
    let mut info_read_tools: Vec<String> = visible_tools_for_role(&gateway_state, AccessRole::Read)
        .into_iter()
        .collect();
    info_read_tools.sort();
    let info = GatewayInfo {
        enabled: true,
        bind_host: bind_host.clone(),
        bind_port,
        auth_required: (bearer_token.is_some() || gateway_state.read_bearer_token.is_some())
            && !allow_unauthenticated,
        require_forwarded_https,
        allowed_tools: info_allowed_tools,
        read_role_allowed_tools: info_read_tools,
        calls_per_minute,
    };
    tracing::info!(
        host = %info.bind_host,
        port = info.bind_port,
        auth_required = info.auth_required,
        tools = %info.allowed_tools.join(","),
        bind = %policy.summary(),
        "VOX_MCP_HTTP_ENABLED: gateway started"
    );

    serve_gateway(listener, app, &policy.transport)
}

/// Serve `app` on an already-bound listener, terminating TLS when the policy says so.
pub(super) fn serve_gateway(
    listener: std::net::TcpListener,
    app: Router,
    transport: &bind_policy::GatewayTransport,
) -> Result<tokio::task::JoinHandle<()>> {
    use axum::serve::ListenerExt;
    listener
        .set_nonblocking(true)
        .context("failed to set nonblocking gateway listener")?;
    let listener = tokio::net::TcpListener::from_std(listener)
        .context("failed to convert listener to tokio")?;
    let make_service = app.into_make_service_with_connect_info::<SocketAddr>();
    let handle = match transport {
        bind_policy::GatewayTransport::PlainHttp => tokio::spawn(async move {
            if let Err(e) = serve(listener, make_service).await {
                tracing::error!("MCP HTTP gateway exited with error: {e}");
            }
        }),
        bind_policy::GatewayTransport::Tls { cert, key } => {
            let acceptor = tls::load_tls_acceptor(cert, key)?;
            let tls_listener = tls::TlsListener::spawn(listener, acceptor)
                .context("failed to start TLS listener")?;
            // `tap_io` routes ConnectInfo<SocketAddr> through axum's generic Listener impl.
            let tls_listener = tls_listener
                .tap_io(|_io: &mut tokio_rustls::server::TlsStream<tokio::net::TcpStream>| {});
            tokio::spawn(async move {
                if let Err(e) = serve(tls_listener, make_service).await {
                    tracing::error!("MCP HTTP gateway (TLS) exited with error: {e}");
                }
            })
        }
    };
    Ok(handle)
}

pub(super) fn enforce_auth(
    state: &GatewayState,
    headers: &HeaderMap,
    peer: Option<&SocketAddr>,
) -> std::result::Result<(), String> {
    resolve_access_role(state, headers, peer).map(|_| ())
}

pub(super) fn enforce_https_requirement(
    state: &GatewayState,
    headers: &HeaderMap,
) -> std::result::Result<(), String> {
    if !state.require_forwarded_https {
        return Ok(());
    }
    let forwarded_proto = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if forwarded_proto.eq_ignore_ascii_case("https") {
        Ok(())
    } else {
        Err("VOX_MCP_HTTP_REQUIRE_FORWARDED_HTTPS=1 requires X-Forwarded-Proto: https".to_string())
    }
}

pub(super) fn enforce_rate_limit(
    state: &GatewayState,
    identity: &String,
) -> std::result::Result<(), String> {
    state.rate_limiter.check_key(identity).map_err(|_| {
        format!(
            "rate limit exceeded (max {} requests/minute)",
            state.calls_per_minute
        )
    })
}

pub(super) fn parse_allowed_tools(
    profile: &crate::profiles::ActiveProfile,
) -> Result<HashSet<String>> {
    parse_allowed_tools_from_value(
        vox_secrets::resolve_secret(vox_secrets::SecretId::VoxMcpHttpAllowedTools).expose(),
        profile,
    )
}

pub(super) fn parse_read_role_allowed_tools_override() -> Result<Option<HashSet<String>>> {
    let explicit =
        vox_secrets::resolve_secret(vox_secrets::SecretId::VoxMcpHttpReadRoleAllowedTools)
            .expose()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
    if let Some(csv) = explicit {
        parse_allowed_tools_from_value(Some(csv.as_str()), &crate::profiles::ActiveProfile::dev())
            .map(Some)
    } else {
        Ok(None)
    }
}

pub(super) fn metadata_read_role_eligible_tools() -> HashSet<String> {
    TOOL_REGISTRY
        .iter()
        .filter(|e| e.http_read_role_eligible)
        .map(|e| canonical_tool_name(e.name).to_string())
        .collect()
}

pub(super) fn resolve_access_role(
    state: &GatewayState,
    headers: &HeaderMap,
    peer: Option<&SocketAddr>,
) -> std::result::Result<AccessRole, String> {
    if state.allow_unauthenticated {
        tracing::warn!("Unauthenticated access allowed by VOX_MCP_HTTP_ALLOW_UNAUTHENTICATED");
        return Ok(AccessRole::Write);
    }

    let mut got = String::new();

    if let Some(auth) = headers.get("authorization").and_then(|v| v.to_str().ok()) {
        got = auth
            .strip_prefix(vox_http_client::BEARER_PREFIX)
            .unwrap_or_default()
            .trim()
            .to_string();
    }

    if let Some(expected) = state.bearer_token.as_ref()
        && constant_time_eq(got.as_bytes(), expected.as_bytes())
    {
        return Ok(AccessRole::Write);
    }
    if let Some(expected_read) = state.read_bearer_token.as_ref()
        && constant_time_eq(got.as_bytes(), expected_read.as_bytes())
    {
        return Ok(AccessRole::Read);
    }

    if let Some(dt) = state.dashboard_token.as_ref()
        && constant_time_eq(got.as_bytes(), dt.0.as_bytes())
    {
        let is_loopback = peer.map(|p| caller_is_loopback(state, p)).unwrap_or(false);
        if is_loopback {
            return Ok(AccessRole::Write);
        }
    }

    Err("missing or invalid bearer token".to_string())
}

/// Peer-derived, never header-derived. Behind a same-host tunnel every remote caller arrives
/// from 127.0.0.1, so `behind_tunnel` disables loopback trust entirely.
pub(super) fn caller_is_loopback(state: &GatewayState, peer: &SocketAddr) -> bool {
    !state.behind_tunnel && bind_policy::is_loopback_ip(peer.ip())
}

pub(super) fn call_context(
    state: &GatewayState,
    peer: &SocketAddr,
    role: AccessRole,
) -> CallContext {
    CallContext {
        role: match role {
            AccessRole::Read => CallerRole::Read,
            AccessRole::Write => CallerRole::Write,
        },
        loopback: caller_is_loopback(state, peer),
    }
}

/// Advertised set = gateway allowlist for the role, filtered by `guard_tool` for `ctx`.
/// `/v1/tools`, `/v1/info`, WS `list_tools`, and `/v1/profile` all use this.
pub(super) fn visible_tools_for(state: &GatewayState, ctx: CallContext) -> HashSet<String> {
    let role = match ctx.role {
        CallerRole::Read => AccessRole::Read,
        CallerRole::Write => AccessRole::Write,
    };
    let mut visible = visible_tools_for_role(state, role);
    visible.retain(|name| crate::profiles::guard_tool(&state.server_state, ctx, name).is_ok());
    visible
}

pub(super) fn visible_tools_for_role(state: &GatewayState, role: AccessRole) -> HashSet<String> {
    match role {
        AccessRole::Write => (*state.allowed_tools).clone(),
        AccessRole::Read => {
            let mut visible: HashSet<String> = state
                .allowed_tools
                .intersection(&state.read_role_eligible_tools)
                .cloned()
                .collect();
            if let Some(override_tools) = &state.read_role_tools_override {
                visible = visible.intersection(override_tools).cloned().collect();
            }
            visible
        }
    }
}

/// `VOX_MCP_HTTP_ALLOWED_TOOLS` intersected with the profile. Unset means
/// `DEFAULT_ALLOWED_TOOLS` under `dev`, and the profile's own tools under a named profile.
pub(super) fn parse_allowed_tools_from_value(
    raw: Option<&str>,
    profile: &crate::profiles::ActiveProfile,
) -> Result<HashSet<String>> {
    let mut set = HashSet::new();
    if let Some(s) = raw {
        for v in s.split(',') {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                set.insert(canonical_tool_name(trimmed).to_string());
            }
        }
    }
    let explicit = !set.is_empty();
    let dev = crate::profiles::is_dev(profile);

    if !explicit {
        if dev {
            for n in DEFAULT_ALLOWED_TOOLS.iter() {
                set.insert(canonical_tool_name(n).to_string());
            }
        } else {
            for n in profile.tools.iter() {
                if crate::registry::dispatchable_under_features(n) {
                    set.insert((*n).to_string());
                }
            }
        }
    }

    let registry_names: HashSet<&str> = TOOL_REGISTRY.iter().map(|e| e.name).collect();
    for name in set.iter() {
        if !registry_names.contains(name.as_str()) {
            anyhow::bail!("unknown tool in VOX_MCP_HTTP_ALLOWED_TOOLS: {name}");
        }
    }

    if explicit && !dev {
        let before = set.len();
        set.retain(|n| profile.contains_tool(n));
        if set.len() < before {
            tracing::warn!(
                profile = %profile.id_string(),
                dropped = before - set.len(),
                "VOX_MCP_HTTP_ALLOWED_TOOLS entries outside the active profile are ignored"
            );
        }
    }
    Ok(set)
}

pub(super) fn request_identity(
    state: &GatewayState,
    peer: &SocketAddr,
    headers: &HeaderMap,
) -> String {
    if state.trust_forwarded_for
        && let Some(v) = headers.get("x-forwarded-for").and_then(|h| h.to_str().ok())
    {
        let first = v.split(',').next().map(str::trim).unwrap_or_default();
        if !first.is_empty() {
            return first.to_string();
        }
    }
    peer.ip().to_string()
}

pub(super) fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = (a.len() != b.len()) as u8;
    for i in 0..a.len().max(b.len()) {
        let ai = *a.get(i).unwrap_or(&0);
        let bi = *b.get(i).unwrap_or(&0);
        diff |= ai ^ bi;
    }
    diff == 0
}

fn resolved_string(id: vox_secrets::SecretId) -> Option<String> {
    vox_secrets::resolve_secret(id)
        .expose()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Gather bind-policy inputs from Clavis/env. Shared by gateway startup and `vox doctor`.
// toestub-ignore(skeleton/untested-pub-api) — thin Clavis reads; the policy it feeds is unit-tested in bind_policy.rs and startup refusal in network_policy_tests.rs
pub fn resolve_bind_policy_input() -> bind_policy::BindPolicyInput {
    use vox_secrets::SecretId;
    bind_policy::BindPolicyInput {
        host: resolved_string(SecretId::VoxMcpHttpHost)
            .unwrap_or_else(|| DEFAULT_BIND_HOST.to_string()),
        port: resolved_string(SecretId::VoxMcpHttpPort)
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(DEFAULT_BIND_PORT),
        has_write_token: resolved_string(SecretId::VoxMcpHttpBearerToken).is_some(),
        has_read_token: resolved_string(SecretId::VoxMcpHttpReadBearerToken).is_some(),
        tls: tls::tls_material_from_paths(
            resolved_string(SecretId::VoxMcpHttpTlsCert).map(std::path::PathBuf::from),
            resolved_string(SecretId::VoxMcpHttpTlsKey).map(std::path::PathBuf::from),
        ),
        behind_tunnel: read_bool_env(SecretId::VoxMcpHttpBehindTunnel).unwrap_or(false),
        allow_unauthenticated: read_bool_env(SecretId::VoxMcpHttpAllowUnauthenticated)
            .unwrap_or(false),
    }
}

pub(super) fn read_bool_env(id: vox_secrets::SecretId) -> Option<bool> {
    vox_secrets::resolve_secret(id).expose().map(|v| {
        let t = v.trim();
        t == "1"
            || t.eq_ignore_ascii_case("true")
            || t.eq_ignore_ascii_case("yes")
            || t.eq_ignore_ascii_case("on")
    })
}

pub(super) fn mobile_workspace_html() -> &'static str {
    r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0, viewport-fit=cover" />
  <title>Vox Mobile Workspace</title>
  <style>
    :root { color-scheme: dark light; font-family: Inter, system-ui, sans-serif; }
    body { margin: 0; background: #0f1117; color: #e8eaf0; }
    main { max-width: 860px; margin: 0 auto; padding: 1rem; display: grid; gap: 0.75rem; }
    h1 { margin: 0; font-size: 1.25rem; }
    .card { background: #1a1d27; border: 1px solid #2e3244; border-radius: 10px; padding: 0.75rem; }
    label { display: block; font-size: 0.9rem; margin-bottom: 0.25rem; color: #9ca3b4; }
    input, select, textarea, button {
      width: 100%; box-sizing: border-box; font: inherit;
      border-radius: 8px; border: 1px solid #2e3244; background: #252836; color: #e8eaf0;
      padding: 0.6rem; min-height: 44px;
    }
    textarea { min-height: 140px; }
    button { cursor: pointer; background: #6366f1; border-color: #6366f1; }
    .row { display: grid; gap: 0.5rem; grid-template-columns: 1fr 1fr; }
    pre { white-space: pre-wrap; overflow-wrap: anywhere; margin: 0; font-size: 0.8rem; }
    .hint { color: #9ca3b4; font-size: 0.82rem; }
  </style>
</head>
<body>
  <main>
    <h1>Vox Mobile Workspace (bounded)</h1>
    <p class="hint">This UI is intentionally scoped for safe remote operations: status, planning/chat, and allowlisted tool calls.</p>
    <section class="card">
      <label for="token">Bearer token</label>
      <input id="token" placeholder="VOX_MCP_HTTP_BEARER_TOKEN" />
      <p class="hint">Used for Authorization: Bearer &lt;token&gt; on each call.</p>
    </section>
    <section class="card">
      <div class="row">
        <button id="refresh-status">Refresh status</button>
        <button id="list-tools">List allowlisted tools</button>
      </div>
      <div class="row" style="margin-top:0.5rem;">
        <button id="workspace-modules">Workspace modules</button>
        <button id="git-diff">Git diff</button>
      </div>
    </section>
    <section class="card">
      <label for="tool-name">Tool name</label>
      <input id="tool-name" value="vox_chat_message" />
      <label for="tool-args">Tool args (JSON object)</label>
      <textarea id="tool-args">{}</textarea>
      <button id="call-tool">Call tool</button>
    </section>
    <section class="card">
      <label>Output</label>
      <pre id="output">Ready.</pre>
    </section>
  </main>
  <script>
    const output = document.getElementById("output");
    const API_BASE = (() => {
      const path = window.location.pathname;
      return path.endsWith("/mobile") ? path.slice(0, -"/mobile".length) : "/v1";
    })();
    const tokenInput = document.getElementById("token");
    tokenInput.value = localStorage.getItem("voxMcpHttpToken") || "";
    tokenInput.addEventListener("change", () => {
      localStorage.setItem("voxMcpHttpToken", tokenInput.value.trim());
    });
    function authHeaders() {
      const token = tokenInput.value.trim();
      const headers = { "Content-Type": "application/json" };
      if (token) headers["Authorization"] = `Bearer ${token}`;
      return headers;
    }
    async function showJson(resp) {
      const txt = await resp.text();
      try { output.textContent = JSON.stringify(JSON.parse(txt), null, 2); }
      catch { output.textContent = txt; }
    }
    document.getElementById("refresh-status").addEventListener("click", async () => {
      const resp = await fetch(`${API_BASE}/mobile/status`, { headers: authHeaders() });
      await showJson(resp);
    });
    document.getElementById("list-tools").addEventListener("click", async () => {
      const resp = await fetch(`${API_BASE}/tools`, { headers: authHeaders() });
      await showJson(resp);
    });
    document.getElementById("workspace-modules").addEventListener("click", async () => {
      const resp = await fetch(`${API_BASE}/tools/call`, {
        method: "POST",
        headers: authHeaders(),
        body: JSON.stringify({ name: "vox_workspace_modules", args: {} }),
      });
      await showJson(resp);
    });
    document.getElementById("git-diff").addEventListener("click", async () => {
      const resp = await fetch(`${API_BASE}/tools/call`, {
        method: "POST",
        headers: authHeaders(),
        body: JSON.stringify({ name: "vox_git_diff", args: {} }),
      });
      await showJson(resp);
    });
    document.getElementById("call-tool").addEventListener("click", async () => {
      const name = document.getElementById("tool-name").value.trim();
      let args = {};
      try { args = JSON.parse(document.getElementById("tool-args").value || "{}"); }
      catch (err) {
        output.textContent = `Invalid JSON args: ${err}`;
        return;
      }
      const resp = await fetch(`${API_BASE}/tools/call`, {
        method: "POST",
        headers: authHeaders(),
        body: JSON.stringify({ name, args }),
      });
      await showJson(resp);
    });
  </script>
</body>
</html>
"#
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_read_role_excludes_vox_kb_status() {
        let set = metadata_read_role_eligible_tools();
        // WR-08: status returns absolute corpus_root/index_dir/error paths; reindex writes.
        assert!(!set.contains("vox_kb_status"));
        assert!(!set.contains("vox_kb_reindex"));
        for t in ["vox_kb_search", "vox_kb_get", "vox_kb_cite"] {
            assert!(set.contains(t), "{t} must stay read-role eligible");
        }
    }

    #[test]
    fn constant_time_eq_length_256_multiple_not_equal() {
        // Lengths differ by 256 — before the fix, `(256 ^ 0) as u8 == 0` produces a false positive.
        let a = vec![0u8; 256];
        let b: &[u8] = &[];
        assert!(
            !constant_time_eq(&a, b),
            "empty slice must not equal 256-byte slice"
        );
        let c = vec![0u8; 512];
        assert!(
            !constant_time_eq(&a, &c),
            "256-byte slice must not equal 512-byte slice"
        );
    }

    /// Exercises `build_app` end-to-end: proves the production router factory
    /// wires `crate::services::routes::router()` correctly by hitting the
    /// `/api/v2/health` endpoint (which has no `ConnectInfo` dependency).
    #[tokio::test]
    async fn build_app_wires_api_v2_routes() {
        use axum::body::Body;
        use axum::http::{Request, StatusCode};
        use tower::ServiceExt;
        let state = GatewayState::for_test().await;
        let app = build_app(state);
        let req = Request::builder()
            .uri("/api/v2/health")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    /// The vcs isolation routes are registered on the production router (not 404).
    #[tokio::test]
    async fn build_app_registers_vcs_isolation_route() {
        use axum::body::Body;
        use axum::http::{Request, StatusCode};
        use tower::ServiceExt;
        let state = GatewayState::for_test().await;
        let app = build_app(state);
        let req = Request::builder()
            .uri("/api/v2/vcs/isolation")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        // Route exists: a registered route without ConnectInfo yields 500, an
        // unregistered one yields 404. We only assert it is not 404.
        assert_ne!(resp.status(), StatusCode::NOT_FOUND);
    }

    /// GET /api/v2/vcs/isolation returns the live isolation status envelope.
    #[tokio::test]
    async fn get_vcs_isolation_returns_envelope() {
        use axum::body::to_bytes;
        use axum::extract::ConnectInfo;
        use dashboard_api::get_vcs_isolation;
        let state = GatewayState::for_test().await;
        let peer: SocketAddr = "127.0.0.1:1234".parse().unwrap();
        let resp = get_vcs_isolation(State(state), ConnectInfo(peer), HeaderMap::new()).await;
        let bytes = to_bytes(resp.into_response().into_body(), 64 * 1024)
            .await
            .unwrap();
        let v: Value = serde_json::from_slice(&bytes).unwrap();
        assert!(v.get("v").is_some(), "envelope has version field");
        assert_eq!(v["data"]["strategy_default"], "shared_branch");
        assert!(v["data"]["per_agent"].is_object());
        assert!(v["data"]["active_conflicts"].is_array());
    }

    /// POST /api/v2/vcs/isolation/strategy sets the default + a per-agent override,
    /// and the response envelope reflects both.
    #[tokio::test]
    async fn post_vcs_isolation_strategy_updates_live_plan() {
        use axum::body::to_bytes;
        use axum::extract::ConnectInfo;
        use dashboard_api::{PostIsolationStrategyBody, post_vcs_isolation_strategy};
        let state = GatewayState::for_test().await;
        let peer: SocketAddr = "127.0.0.1:1234".parse().unwrap();
        let body: PostIsolationStrategyBody = serde_json::from_value(serde_json::json!({
            "strategy_default": "separate_branches",
            "agent_id": 7,
            "strategy": "split_changes"
        }))
        .unwrap();
        let resp = post_vcs_isolation_strategy(
            State(state),
            ConnectInfo(peer),
            HeaderMap::new(),
            Json(body),
        )
        .await;
        let bytes = to_bytes(resp.into_response().into_body(), 64 * 1024)
            .await
            .unwrap();
        let v: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(v["data"]["strategy_default"], "separate_branches");
        assert_eq!(v["data"]["per_agent"]["7"], "split_changes");
    }

    /// B3 (Hp-T1): a `POST /api/v2/hopper/submit` admits an item into the shared
    /// in-memory hopper, and a subsequent `GET /api/v2/hopper/inbox` against the
    /// SAME gateway state returns that item by id. Proves the daemon-wired hopper
    /// has a real production HTTP caller (not just `#[cfg(test)]` instantiation).
    #[tokio::test]
    async fn hopper_submit_then_inbox_roundtrips_item() {
        use axum::body::to_bytes;
        use axum::extract::ConnectInfo;
        use dashboard_api::{HopperSubmitBody, get_hopper_inbox, post_hopper_submit};
        let state = GatewayState::for_test().await;
        let peer: SocketAddr = "127.0.0.1:1234".parse().unwrap();

        let body: HopperSubmitBody = serde_json::from_value(serde_json::json!({
            "intent": "fix the flaky http_gateway test",
            "affinity_hints": ["crates/vox-orchestrator-mcp"],
            "priority_hint": "urgent",
            "source": "developer"
        }))
        .unwrap();
        let submit_resp = post_hopper_submit(
            State(state.clone()),
            ConnectInfo(peer),
            HeaderMap::new(),
            Json(body),
        )
        .await;
        let bytes = to_bytes(submit_resp.into_response().into_body(), 64 * 1024)
            .await
            .unwrap();
        let submitted: Value = serde_json::from_slice(&bytes).unwrap();
        let item_id = submitted["data"]["item_id"]
            .as_str()
            .expect("submit returns item_id")
            .to_string();
        assert_eq!(submitted["data"]["state"], "inbox");
        assert_eq!(submitted["data"]["classified_priority"], "Urgent");

        let inbox_resp =
            get_hopper_inbox(State(state.clone()), ConnectInfo(peer), HeaderMap::new()).await;
        let bytes = to_bytes(inbox_resp.into_response().into_body(), 64 * 1024)
            .await
            .unwrap();
        let inbox: Value = serde_json::from_slice(&bytes).unwrap();
        let ids: Vec<&str> = inbox["data"]
            .as_array()
            .expect("inbox data is an array")
            .iter()
            .filter_map(|i| i["item_id"].as_str())
            .collect();
        assert!(
            ids.contains(&item_id.as_str()),
            "submitted item {item_id} must appear in inbox, got {ids:?}"
        );
    }

    #[tokio::test]
    async fn hopper_submit_carries_resource_id() {
        use axum::body::to_bytes;
        use axum::extract::ConnectInfo;
        use dashboard_api::{HopperSubmitBody, get_hopper_inbox, post_hopper_submit};
        let state = GatewayState::for_test().await;
        let peer: SocketAddr = "127.0.0.1:1234".parse().unwrap();

        let body: HopperSubmitBody = serde_json::from_value(serde_json::json!({
            "intent": "resource item",
            "affinity_hints": [],
            "priority_hint": "normal",
            "source": "developer",
            "resource_id": "db://orders/42"
        }))
        .unwrap();
        let submit_resp = post_hopper_submit(
            State(state.clone()),
            ConnectInfo(peer),
            HeaderMap::new(),
            Json(body),
        )
        .await;
        let bytes = to_bytes(submit_resp.into_response().into_body(), 64 * 1024)
            .await
            .unwrap();
        let submitted: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(submitted["data"]["resource_id"], "db://orders/42");
        let item_id = submitted["data"]["item_id"]
            .as_str()
            .expect("submit returns item_id");

        let inbox_resp =
            get_hopper_inbox(State(state.clone()), ConnectInfo(peer), HeaderMap::new()).await;
        let bytes = to_bytes(inbox_resp.into_response().into_body(), 64 * 1024)
            .await
            .unwrap();
        let inbox: Value = serde_json::from_slice(&bytes).unwrap();
        let item = inbox["data"]
            .as_array()
            .expect("inbox data is an array")
            .iter()
            .find(|i| i["item_id"].as_str() == Some(item_id))
            .expect("item in inbox");
        assert_eq!(item["resource_id"], "db://orders/42");
    }

    #[tokio::test]
    async fn hopper_submit_rejects_invalid_resource_id() {
        use axum::body::to_bytes;
        use axum::extract::ConnectInfo;
        use dashboard_api::{HopperSubmitBody, get_hopper_inbox, post_hopper_submit};
        let state = GatewayState::for_test().await;
        let peer: SocketAddr = "127.0.0.1:1234".parse().unwrap();

        // 1. Whitespace-only resource_id
        let body_blank: HopperSubmitBody = serde_json::from_value(serde_json::json!({
            "intent": "bad resource",
            "resource_id": "   "
        }))
        .unwrap();
        let resp_blank = post_hopper_submit(
            State(state.clone()),
            ConnectInfo(peer),
            HeaderMap::new(),
            Json(body_blank),
        )
        .await;
        let bytes = to_bytes(resp_blank.into_response().into_body(), 64 * 1024)
            .await
            .unwrap();
        let val_blank: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(val_blank["error"]["code"], "bad_request");

        // 2. 300-char resource_id (exceeds MAX_RESOURCE_ID_BYTES = 256)
        let long_resource = "a".repeat(300);
        let body_long: HopperSubmitBody = serde_json::from_value(serde_json::json!({
            "intent": "long resource",
            "resource_id": long_resource
        }))
        .unwrap();
        let resp_long = post_hopper_submit(
            State(state.clone()),
            ConnectInfo(peer),
            HeaderMap::new(),
            Json(body_long),
        )
        .await;
        let bytes = to_bytes(resp_long.into_response().into_body(), 64 * 1024)
            .await
            .unwrap();
        let val_long: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(val_long["error"]["code"], "bad_request");

        // Verify nothing was added to the inbox
        let inbox_resp =
            get_hopper_inbox(State(state.clone()), ConnectInfo(peer), HeaderMap::new()).await;
        let bytes = to_bytes(inbox_resp.into_response().into_body(), 64 * 1024)
            .await
            .unwrap();
        let inbox: Value = serde_json::from_slice(&bytes).unwrap();
        let items = inbox["data"].as_array().expect("inbox data is an array");
        assert!(
            items.is_empty(),
            "inbox must be empty after rejected submissions"
        );
    }

    /// T2.4 RED test: gateway single-spawn cross-visibility. A dangerous tool
    /// call routed through the HTTP gateway's `/v1/tools/call` parks a pending
    /// approval; a separate `orch.tool_call`-style consumer (a daemon
    /// `ExtraDispatch` wired against the SAME `ServerState`/orchestrator, the
    /// exact sharing arrangement `vox_orchestrator_d`'s `main()` sets up
    /// between `spawn_http_gateway_if_enabled` and `McpExtraDispatch`) sees
    /// and resolves that SAME approval via `orch.list_pending_approvals` /
    /// `orch.resolve_approval`. This proves the gateway and the daemon's own
    /// dispatch share one `ServerState` (one state owner), not two disjoint
    /// orchestrators — the regression this test guards against is a second,
    /// independent `ServerState` sneaking into the gateway spawn path.
    #[tokio::test]
    async fn gateway_tool_call_approval_is_visible_and_resolvable_via_daemon_extra_dispatch() {
        use axum::body::{Body, to_bytes};
        use axum::extract::ConnectInfo;
        use axum::http::{Request, StatusCode};
        use tower::ServiceExt;
        use vox_foundation::protocol::{DispatchPayload, DispatchRequest};
        use vox_orchestrator::orch_daemon::ExtraDispatch;

        fn req(method: &str, params: serde_json::Value) -> DispatchRequest {
            DispatchRequest {
                id: "1".to_string(),
                method: method.to_string(),
                params,
                auth_token: None,
                permission_mode: None,
            }
        }

        let server_state = ServerState::new_test().await;

        // The daemon-side consumer: `McpExtraDispatch` wraps the SAME
        // `ServerState` clone `vox_orchestrator_d::main` passes both to
        // `spawn_http_gateway_if_enabled` and to its `ExtraDispatch`.
        let extra = crate::daemon_extra::McpExtraDispatch::new(server_state.clone());

        // The gateway-side consumer: a production router built from the SAME
        // `ServerState` clone, with `vox_run_shell` allowed so the call
        // actually reaches the dangerous-tool approval gate.
        let mut allowed = HashSet::new();
        allowed.insert("vox_run_shell".to_string());
        let gateway_state = GatewayState::for_test_with_state(server_state, allowed).await;
        let app = build_app(gateway_state);

        // Fire the gateway tool call in the background — it blocks parked on
        // the approval until resolved below.
        let call = tokio::spawn(async move {
            let peer: SocketAddr = "127.0.0.1:1234".parse().unwrap();
            let mut req = Request::builder()
                .method("POST")
                .uri("/v1/tools/call")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({ "name": "vox_run_shell", "args": { "command": "echo hi" } })
                        .to_string(),
                ))
                .unwrap();
            req.extensions_mut().insert(ConnectInfo(peer));
            let resp = app.oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
            let bytes = to_bytes(resp.into_body(), 64 * 1024).await.unwrap();
            serde_json::from_slice::<Value>(&bytes).unwrap()
        });

        // Poll `orch.list_pending_approvals` via the daemon-side ExtraDispatch
        // until the gateway-parked approval becomes visible there.
        let deadline = tokio::time::Instant::now() + vox_config::timeouts::D_15S;
        #[allow(unused_assignments)]
        let mut approvals = Value::Null;
        loop {
            let resp = extra
                .try_handle(&req(
                    vox_foundation::protocol::orch_daemon_method::LIST_PENDING_APPROVALS,
                    serde_json::json!({}),
                ))
                .await
                .expect("orch.list_pending_approvals dispatched by ExtraDispatch");
            approvals = match resp.payload {
                DispatchPayload::Result { value } => value,
                other => panic!("expected Result payload, got {other:?}"),
            };
            if approvals
                .get("approvals")
                .and_then(|a| a.as_array())
                .map(|a| !a.is_empty())
                .unwrap_or(false)
            {
                break;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "gateway-routed vox_run_shell call never became visible via a separate \
                 daemon ExtraDispatch's orch.list_pending_approvals — gateway and daemon \
                 do not share one ServerState"
            );
            tokio::time::sleep(vox_config::timeouts::D_20MS).await;
        }

        let approval_id = approvals["approvals"][0]["approval_id"]
            .as_str()
            .expect("approval_id present")
            .to_string();
        assert_eq!(
            approvals["approvals"][0]["tool"].as_str(),
            Some("vox_run_shell")
        );

        // Resolve it from the daemon-side ExtraDispatch — proving the
        // approval is genuinely resolvable cross-consumer, not just visible.
        let resolve_resp = extra
            .try_handle(&req(
                vox_foundation::protocol::orch_daemon_method::RESOLVE_APPROVAL,
                serde_json::json!({ "approval_id": approval_id, "outcome": "rejected" }),
            ))
            .await
            .expect("orch.resolve_approval dispatched by ExtraDispatch");
        let resolved = match resolve_resp.payload {
            DispatchPayload::Result { value } => value,
            other => panic!("expected Result payload, got {other:?}"),
        };
        assert_eq!(
            resolved.get("resolved"),
            Some(&serde_json::Value::Bool(true))
        );

        // The originally gateway-routed call must have woken up and completed.
        let outcome = call.await.expect("join");
        assert_eq!(
            outcome["success"], false,
            "rejected approval must surface as a failed call"
        );
    }

    fn models_profile() -> crate::profiles::ActiveProfile {
        crate::profiles::ActiveProfile::resolve(&["models"]).expect("models")
    }

    #[test]
    fn dev_allowlist_default_is_unchanged() {
        let got = parse_allowed_tools_from_value(None, &crate::profiles::ActiveProfile::dev())
            .expect("parse");
        let want: HashSet<String> = DEFAULT_ALLOWED_TOOLS
            .iter()
            .map(|n| canonical_tool_name(n).to_string())
            .collect();
        assert_eq!(got, want);
    }

    #[test]
    fn named_profile_allowlist_defaults_to_profile_tools() {
        let p = models_profile();
        let got = parse_allowed_tools_from_value(None, &p).expect("parse");
        let want: HashSet<String> = p
            .tools
            .iter()
            .filter(|n| crate::registry::dispatchable_under_features(n))
            .map(|n| n.to_string())
            .collect();
        assert_eq!(got, want);
    }

    #[test]
    fn explicit_allowlist_is_intersected_with_profile() {
        let got = parse_allowed_tools_from_value(
            Some("vox_list_models,vox_git_status"),
            &models_profile(),
        )
        .expect("parse");
        assert_eq!(got, ["vox_list_models".to_string()].into_iter().collect());
    }

    #[test]
    fn explicit_allowlist_still_rejects_unknown_names() {
        let err =
            parse_allowed_tools_from_value(Some("definitely_not_a_real_tool"), &models_profile())
                .expect_err("unknown");
        assert!(err.to_string().contains("unknown tool"));
    }

    #[tokio::test]
    async fn visible_tools_are_profile_filtered() {
        let server_state = ServerState::new_test().await.with_profile(models_profile());
        let allowed: HashSet<String> = ["vox_list_models", "vox_git_status"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let state = GatewayState::for_test_with_state(server_state, allowed).await;
        let visible = visible_tools_for(&state, crate::profiles::CallContext::LOCAL_WRITE);
        assert!(visible.contains("vox_list_models"));
        assert!(!visible.contains("vox_git_status"));
    }

    #[tokio::test]
    async fn dev_visible_tools_keep_non_registry_allowlisted_names() {
        let allowed: HashSet<String> = ["vox_run_shell", "vox_git_status"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let state =
            GatewayState::for_test_with_state(ServerState::new_test().await, allowed.clone()).await;
        assert_eq!(
            visible_tools_for(&state, crate::profiles::CallContext::LOCAL_WRITE),
            allowed
        );
    }

    #[tokio::test]
    async fn http_call_outside_profile_is_404_tool_not_in_profile() {
        use axum::body::{Body, to_bytes};
        use axum::http::Request;
        use tower::ServiceExt;
        let server_state = ServerState::new_test().await.with_profile(models_profile());
        let allowed: HashSet<String> = ["vox_git_status".to_string()].into_iter().collect();
        let app = build_app(GatewayState::for_test_with_state(server_state, allowed).await);
        let peer: SocketAddr = "127.0.0.1:1234".parse().unwrap();
        let mut req = Request::builder()
            .method("POST")
            .uri("/v1/tools/call")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({ "name": "vox_git_status", "args": {} }).to_string(),
            ))
            .unwrap();
        req.extensions_mut().insert(ConnectInfo(peer));
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
        let bytes = to_bytes(resp.into_body(), 64 * 1024).await.unwrap();
        let v: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(v["error"]["code"], "tool_not_in_profile");
    }

    #[tokio::test]
    async fn ws_call_outside_profile_returns_denial_json() {
        let server_state = ServerState::new_test().await.with_profile(models_profile());
        let state = GatewayState::for_test_with_state(server_state, HashSet::new()).await;
        let msg = WsMessageIn {
            id: Some("1".to_string()),
            msg_type: "call_tool".to_string(),
            name: Some("vox_git_status".to_string()),
            args: None,
        };
        let peer: SocketAddr = "127.0.0.1:1234".parse().unwrap();
        let out =
            ws_handle_message(&state, msg, peer, crate::profiles::CallContext::LOCAL_WRITE).await;
        assert!(!out.success && out.is_error);
        assert_eq!(out.data["error"]["code"], "tool_not_in_profile");
    }
}

#[cfg(test)]
mod network_policy_tests;
