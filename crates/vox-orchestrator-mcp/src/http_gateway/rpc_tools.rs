use super::*;
pub(super) async fn http_tools(
    State(state): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = enforce_request_guards(&state, &connect.0, &headers).await {
        return *resp;
    }
    let role = match resolve_access_role(&state, &headers, Some(&connect.0)) {
        Ok(r) => r,
        Err(msg) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({ "error": msg })),
            )
                .into_response();
        }
    };
    let visible_tools = visible_tools_for(&state, call_context(&state, &connect.0, role));
    let mut docs: Vec<ToolDescriptor> = Vec::new();
    for t in tool_registry() {
        let name = t.name.to_string();
        if !visible_tools.contains(&name) {
            continue;
        }
        let lane = t
            .meta
            .as_ref()
            .and_then(|m| m.0.get("vox_product_lane"))
            .and_then(|v| v.as_str())
            .map(ToString::to_string);
        docs.push(ToolDescriptor {
            name,
            description: t.description.map(|d| d.to_string()).unwrap_or_default(),
            input_schema: Value::Object((*t.input_schema).clone()),
            product_lane: lane,
        });
    }
    docs.sort_by(|a, b| a.name.cmp(&b.name));
    Json(serde_json::json!({ "success": true, "tools": docs })).into_response()
}
pub(super) async fn http_call_tool(
    State(state): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<ToolCallRequest>,
) -> Response {
    if let Err(resp) = enforce_request_guards(&state, &connect.0, &headers).await {
        return *resp;
    }
    let role = match resolve_access_role(&state, &headers, Some(&connect.0)) {
        Ok(r) => r,
        Err(msg) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({ "error": msg })),
            )
                .into_response();
        }
    };
    let ctx = call_context(&state, &connect.0, role);
    call_tool_response(&state, req.name, req.args, Some(connect.0), ctx).await
}
pub(super) async fn call_tool_response(
    state: &GatewayState,
    name: String,
    args: Value,
    peer: Option<SocketAddr>,
    ctx: CallContext,
) -> Response {
    let canonical = canonical_tool_name(name.as_str()).to_string();
    if let Some(d) = gateway_denial(state, ctx, &canonical) {
        let status = StatusCode::from_u16(d.http_status()).unwrap_or(StatusCode::FORBIDDEN);
        let body =
            crate::profiles::denial_error_json(&canonical, &d, &state.server_state.active_profile);
        return (status, Json(body)).into_response();
    }
    Json(call_tool_response_value(state, canonical, args, peer, ctx).await).into_response()
}
pub(super) fn gateway_denial(
    state: &GatewayState,
    ctx: CallContext,
    tool: &str,
) -> Option<ProfileDenial> {
    crate::profiles::guard_tool(&state.server_state, ctx, tool).err()
}
/// Call a fixed tool for an aggregate endpoint, still subject to the caller's context.
pub(super) async fn gated_tool_json(state: &GatewayState, ctx: CallContext, tool: &str) -> Value {
    match gateway_denial(state, ctx, tool) {
        Some(d) => crate::profiles::denial_error_json(tool, &d, &state.server_state.active_profile),
        None => {
            call_tool_json(
                &state.server_state,
                tool,
                Value::Object(serde_json::Map::new()),
            )
            .await
        }
    }
}
pub(super) async fn call_tool_response_value(
    state: &GatewayState,
    name: String,
    args: Value,
    peer: Option<SocketAddr>,
    ctx: CallContext,
) -> ToolCallResponse {
    let canonical = canonical_tool_name(name.as_str()).to_string();
    if let Err(denial) = crate::profiles::guard_tool(&state.server_state, ctx, &canonical) {
        return ToolCallResponse {
            success: false,
            is_error: true,
            result: crate::profiles::denial_error_json(
                &canonical,
                &denial,
                &state.server_state.active_profile,
            ),
        };
    }
    let role = match ctx.role {
        CallerRole::Read => AccessRole::Read,
        CallerRole::Write => AccessRole::Write,
    };
    if !visible_tools_for_role(state, role).contains(&canonical) {
        return ToolCallResponse {
            success: false,
            is_error: true,
            result: serde_json::json!({
                "success": false,
                "error": format!("tool is not allowed for current gateway role: {canonical}")
            }),
        };
    }

    if let Some(p) = peer {
        tracing::info!(tool = %canonical, peer = %p, "mcp-http call_tool");
    } else {
        tracing::info!(tool = %canonical, "mcp-http call_tool");
    }

    let authenticated = !state.allow_unauthenticated;
    let result =
        call_tool_json_with_role(&state.server_state, &canonical, args, role, authenticated).await;
    let is_error = result
        .as_str()
        .map(tool_json_envelope_is_error)
        .unwrap_or(false);
    let rendered = match result {
        Value::String(s) => serde_json::from_str::<Value>(&s).unwrap_or(Value::String(s)),
        other => other,
    };
    ToolCallResponse {
        success: !is_error,
        is_error,
        result: rendered,
    }
}

/// Return whether a gateway tool call may run under [`CallerOrigin::HumanRemoteOperator`].
/// Only authenticated write-role callers invoking the two operator approval/capsule tools
/// qualify; every other call remains untrusted external MCP + agent origin (`OBS-05`).
pub(super) fn should_grant_human_remote_operator(
    name: &str,
    role: AccessRole,
    authenticated: bool,
) -> bool {
    authenticated
        && role == AccessRole::Write
        && matches!(name, "vox_resolve_approval" | "vox_project_capsule_upsert")
}

async fn with_gateway_caller_origin<F: std::future::Future>(
    name: &str,
    role: AccessRole,
    authenticated: bool,
    fut: F,
) -> F::Output {
    if should_grant_human_remote_operator(name, role, authenticated) {
        crate::caller_role::with_human_remote_operator(fut).await
    } else {
        crate::caller_role::with_untrusted_external_mcp(crate::floor_gate::with_agent_origin(fut))
            .await
    }
}

/// Dispatches a tool call as JSON with explicit caller role and authentication status (`OBS-05`).
///
/// Only authenticated `AccessRole::Write` callers executing `vox_resolve_approval` or
/// `vox_project_capsule_upsert` receive [`crate::caller_role::with_human_remote_operator`].
/// All other calls remain wrapped in `with_untrusted_external_mcp(with_agent_origin(...))`.
pub(super) async fn call_tool_json_with_role(
    state: &ServerState,
    name: &str,
    args: Value,
    role: AccessRole,
    authenticated: bool,
) -> Value {
    match with_gateway_caller_origin(
        name,
        role,
        authenticated,
        handle_tool_call(state, name, args),
    )
    .await
    {
        Ok(json) => Value::String(json),
        Err(e) => {
            let msg = format!("{e}");
            serde_json::to_value(ToolResult::<Value>::err_with_remediation(
                msg,
                "Verify tool args against /v1/tools schema and retry.",
            ))
            .unwrap_or_else(|_| {
                serde_json::json!({
                    "success": false,
                    "error": "failed to serialize tool error envelope"
                })
            })
        }
    }
}

/// Dispatches tool call as JSON with fail-closed untrusted external MCP origin.
pub(super) async fn call_tool_json(state: &ServerState, name: &str, args: Value) -> Value {
    call_tool_json_with_role(state, name, args, AccessRole::Read, false).await
}
pub(super) async fn enforce_request_guards(
    state: &GatewayState,
    peer: &SocketAddr,
    headers: &HeaderMap,
) -> std::result::Result<(), Box<Response>> {
    let identity = request_identity(state, peer, headers);
    if let Err(msg) = enforce_auth(state, headers, Some(peer)) {
        return Err(Box::new(
            (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({ "error": msg })),
            )
                .into_response(),
        ));
    }
    if let Err(msg) = enforce_https_requirement(state, headers) {
        return Err(Box::new(
            (
                StatusCode::FORBIDDEN,
                Json(serde_json::json!({ "error": msg })),
            )
                .into_response(),
        ));
    }
    if let Err(msg) = enforce_rate_limit(state, &identity) {
        return Err(Box::new(
            (
                StatusCode::TOO_MANY_REQUESTS,
                Json(serde_json::json!({ "error": msg })),
            )
                .into_response(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::caller_role::{CallerOrigin, CallerRole as TrustedRole};

    #[tokio::test]
    async fn gateway_caller_origin_scopes_only_authenticated_write_operator_tools() {
        let auth_write_resolve =
            with_gateway_caller_origin("vox_resolve_approval", AccessRole::Write, true, async {
                CallerOrigin::resolve_with(TrustedRole::Agent, crate::floor_gate::in_agent_origin())
            })
            .await;
        assert_eq!(auth_write_resolve, CallerOrigin::HumanRemoteOperator);

        let auth_write_capsule = with_gateway_caller_origin(
            "vox_project_capsule_upsert",
            AccessRole::Write,
            true,
            async {
                CallerOrigin::resolve_with(TrustedRole::Agent, crate::floor_gate::in_agent_origin())
            },
        )
        .await;
        assert_eq!(auth_write_capsule, CallerOrigin::HumanRemoteOperator);

        let unauth_write_resolve =
            with_gateway_caller_origin("vox_resolve_approval", AccessRole::Write, false, async {
                (
                    crate::caller_role::in_untrusted_external_mcp(),
                    crate::floor_gate::in_agent_origin(),
                    CallerOrigin::resolve_with(
                        TrustedRole::Human,
                        crate::floor_gate::in_agent_origin(),
                    ),
                )
            })
            .await;
        assert!(unauth_write_resolve.0);
        assert!(unauth_write_resolve.1);
        assert_eq!(unauth_write_resolve.2, CallerOrigin::AgentToolLoop);

        let auth_read_resolve =
            with_gateway_caller_origin("vox_resolve_approval", AccessRole::Read, true, async {
                (
                    crate::caller_role::in_untrusted_external_mcp(),
                    crate::floor_gate::in_agent_origin(),
                    CallerOrigin::resolve_with(
                        TrustedRole::Human,
                        crate::floor_gate::in_agent_origin(),
                    ),
                )
            })
            .await;
        assert!(auth_read_resolve.0);
        assert!(auth_read_resolve.1);
        assert_eq!(auth_read_resolve.2, CallerOrigin::AgentToolLoop);

        let auth_write_other =
            with_gateway_caller_origin("vox_git_status", AccessRole::Write, true, async {
                (
                    crate::caller_role::in_untrusted_external_mcp(),
                    crate::floor_gate::in_agent_origin(),
                )
            })
            .await;
        assert!(auth_write_other.0);
        assert!(auth_write_other.1);
    }

    #[tokio::test]
    async fn call_tool_json_with_role_enforces_floor_resolution_auth_boundary() {
        let state = ServerState::new_test().await;
        let (approval_id, rx) = state.pending_approvals.register(
            "vox_mesh_dispatch".to_string(),
            "[floor:external_effect] vox_mesh_dispatch {}".to_string(),
            1_700_000_000_000,
        );
        let args = serde_json::json!({
            "approval_id": approval_id,
            "outcome": "approved"
        });

        let unauth = call_tool_json_with_role(
            &state,
            "vox_resolve_approval",
            args.clone(),
            AccessRole::Write,
            false,
        )
        .await;
        assert!(
            unauth.to_string().contains("FLOOR_SELF_APPROVAL_REFUSED"),
            "unauthenticated caller must be refused: {unauth}"
        );

        let read_only = call_tool_json_with_role(
            &state,
            "vox_resolve_approval",
            args.clone(),
            AccessRole::Read,
            true,
        )
        .await;
        assert!(
            read_only
                .to_string()
                .contains("FLOOR_SELF_APPROVAL_REFUSED"),
            "read-role caller must be refused: {read_only}"
        );

        let authed_write = call_tool_json_with_role(
            &state,
            "vox_resolve_approval",
            args,
            AccessRole::Write,
            true,
        )
        .await;
        assert!(
            !authed_write
                .to_string()
                .contains("FLOOR_SELF_APPROVAL_REFUSED"),
            "authenticated write-role caller must resolve floored approval: {authed_write}"
        );
        let outcome = rx.await.expect("approval channel resolved");
        assert_eq!(outcome, vox_orchestrator::ApprovalOutcome::Approved);
    }
}
