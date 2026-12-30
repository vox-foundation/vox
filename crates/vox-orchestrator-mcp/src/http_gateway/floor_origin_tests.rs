//! Safety floor origin enforcement for HTTP gateway.

use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use serde_json::Value;
use std::collections::HashSet;
use std::net::SocketAddr;
use tower::ServiceExt;
use vox_foundation::protocol::{DispatchPayload, DispatchRequest};
use vox_orchestrator::orch_daemon::ExtraDispatch;

use super::{GatewayState, build_app};
use crate::ServerState;
use crate::daemon_extra::McpExtraDispatch;

fn req(method: &str, params: serde_json::Value) -> DispatchRequest {
    DispatchRequest {
        id: "1".to_string(),
        method: method.to_string(),
        params,
        auth_token: None,
        permission_mode: None,
    }
}

#[test]
fn gateway_cannot_approve_floored_park() {
    std::thread::Builder::new()
        .name("gateway_cannot_approve_floored_park".into())
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("runtime")
                .block_on(async {
                    let server_state = ServerState::new_test().await;
                    let extra = McpExtraDispatch::new(server_state.clone());

                    let mut allowed = HashSet::new();
                    allowed.insert("vox_mesh_dispatch".to_string());
                    allowed.insert("vox_resolve_approval".to_string());
                    let gateway_state =
                        GatewayState::for_test_with_state(server_state, allowed).await;
                    let app = build_app(gateway_state.clone());

                    // 1. Spawn POST /v1/tools/call vox_mesh_dispatch {}
                    let app_clone = app.clone();
                    let call = tokio::spawn(async move {
                        let peer: SocketAddr = "127.0.0.1:1234".parse().unwrap();
                        let mut req = Request::builder()
                            .method("POST")
                            .uri("/v1/tools/call")
                            .header("content-type", "application/json")
                            .body(Body::from(
                                serde_json::json!({
                                    "name": "vox_mesh_dispatch",
                                    "args": {"source": "fn main() {}"}
                                })
                                .to_string(),
                            ))
                            .unwrap();
                        req.extensions_mut().insert(ConnectInfo(peer));
                        let resp = app_clone.oneshot(req).await.unwrap();
                        assert_eq!(resp.status(), StatusCode::OK);
                        let bytes = to_bytes(resp.into_body(), 64 * 1024).await.unwrap();
                        serde_json::from_slice::<Value>(&bytes).unwrap()
                    });

                    // Poll ExtraDispatch LIST_PENDING_APPROVALS until it parks
                    let deadline = tokio::time::Instant::now() + vox_config::timeouts::D_15S;
                    let approval_id = loop {
                        let resp = extra
            .try_handle(&req(
                vox_foundation::protocol::orch_daemon_method::LIST_PENDING_APPROVALS,
                serde_json::json!({}),
            ))
            .await
            .expect("list pending approvals");
                        let approvals = match resp.payload {
                            DispatchPayload::Result { value } => value,
                            other => panic!("expected Result payload, got {other:?}"),
                        };
                        if let Some(entry) = approvals
                            .get("approvals")
                            .and_then(|a| a.as_array())
                            .and_then(|arr| arr.iter().find(|e| e["tool"] == "vox_mesh_dispatch"))
                        {
                            let summary = entry["summary"].as_str().expect("summary string");
                            assert!(
                                summary.starts_with("[floor:external_effect]"),
                                "expected [floor:external_effect], got {summary}"
                            );
                            break entry["approval_id"]
                                .as_str()
                                .expect("approval_id")
                                .to_string();
                        }
                        assert!(
                            tokio::time::Instant::now() < deadline,
                            "vox_mesh_dispatch never parked via gateway"
                        );
                        tokio::time::sleep(vox_config::timeouts::D_20MS).await;
                    };

                    // 2. Send POST /v1/tools/call vox_resolve_approval approve
                    let peer: SocketAddr = "127.0.0.1:1234".parse().unwrap();
                    let mut req_approve = Request::builder()
                        .method("POST")
                        .uri("/v1/tools/call")
                        .header("content-type", "application/json")
                        .body(Body::from(
                            serde_json::json!({
                                "name": "vox_resolve_approval",
                                "args": {
                                    "approval_id": approval_id,
                                    "outcome": "approve"
                                }
                            })
                            .to_string(),
                        ))
                        .unwrap();
                    req_approve.extensions_mut().insert(ConnectInfo(peer));
                    let app_approve = app.clone();
                    let resp_approve =
                        tokio::spawn(
                            async move { app_approve.oneshot(req_approve).await.unwrap() },
                        )
                        .await
                        .unwrap();
                    assert_eq!(resp_approve.status(), StatusCode::OK);
                    let bytes = to_bytes(resp_approve.into_body(), 64 * 1024).await.unwrap();
                    let res_val: Value = serde_json::from_slice(&bytes).unwrap();
                    let res_text = res_val.to_string();
                    assert!(
                        res_text.contains("FLOOR_SELF_APPROVAL_REFUSED"),
                        "expected FLOOR_SELF_APPROVAL_REFUSED, got: {res_text}"
                    );

                    // Parked approval is still listed
                    let list_resp = extra
                        .try_handle(&req(
                            vox_foundation::protocol::orch_daemon_method::LIST_PENDING_APPROVALS,
                            serde_json::json!({}),
                        ))
                        .await
                        .expect("list pending approvals");
                    let after_approvals = match list_resp.payload {
                        DispatchPayload::Result { value } => value,
                        other => panic!("expected Result payload, got {other:?}"),
                    };
                    assert!(
                        after_approvals["approvals"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|e| e["approval_id"] == approval_id),
                        "parked approval must still be listed"
                    );

                    // 3. Clean up through ExtraDispatch orch.resolve_approval rejected
                    let resolve_resp = extra
        .try_handle(&req(
            vox_foundation::protocol::orch_daemon_method::RESOLVE_APPROVAL,
            serde_json::json!({ "approval_id": approval_id, "outcome": "rejected" }),
        ))
        .await
        .expect("resolve approval");
                    let resolved = match resolve_resp.payload {
                        DispatchPayload::Result { value } => value,
                        other => panic!("expected Result payload, got {other:?}"),
                    };
                    assert_eq!(
                        resolved.get("resolved"),
                        Some(&serde_json::Value::Bool(true))
                    );

                    let raw = call.await.expect("join");
                    let is_err = raw["is_error"].as_bool().unwrap_or(false)
                        || !raw["success"].as_bool().unwrap_or(true)
                        || crate::server_state::tool_json_envelope_is_error(&raw.to_string());
                    assert!(is_err, "spawned call should fail after reject, got: {raw}");
                })
        })
        .expect("spawn")
        .join()
        .expect("join");
}

#[test]
fn call_tool_json_with_role_grants_human_remote_operator_only_for_authed_write() {
    use super::AccessRole;
    use super::rpc_tools::call_tool_json_with_role;

    std::thread::Builder::new()
        .name("call_tool_json_with_role_operator_boundary".into())
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("runtime")
                .block_on(async {
                    let state = ServerState::new_test().await;

                    // 1. vox_resolve_approval: only authenticated AccessRole::Write resolves a floored park.
                    let (approval_id, rx) = state.pending_approvals.register(
                        "vox_mesh_dispatch".to_string(),
                        "[floor:external_effect] vox_mesh_dispatch {}".to_string(),
                        1_700_000_000_000,
                    );
                    let resolve_args = serde_json::json!({
                        "approval_id": approval_id,
                        "outcome": "approved",
                    });
                    for (role, authenticated, label) in [
                        (AccessRole::Write, false, "unauthenticated write"),
                        (AccessRole::Read, true, "authenticated read"),
                        (AccessRole::Read, false, "unauthenticated read"),
                    ] {
                        let resp = call_tool_json_with_role(
                            &state,
                            "vox_resolve_approval",
                            resolve_args.clone(),
                            role,
                            authenticated,
                        )
                        .await;
                        assert!(
                            resp.to_string().contains("FLOOR_SELF_APPROVAL_REFUSED"),
                            "{label} caller must be refused for vox_resolve_approval, got: {resp}"
                        );
                    }
                    let authed_resolve = call_tool_json_with_role(
                        &state,
                        "vox_resolve_approval",
                        resolve_args,
                        AccessRole::Write,
                        true,
                    )
                    .await;
                    assert!(
                        !authed_resolve
                            .to_string()
                            .contains("FLOOR_SELF_APPROVAL_REFUSED"),
                        "authenticated write caller must resolve floored approval, got: {authed_resolve}"
                    );
                    assert_eq!(
                        rx.await.expect("approval channel resolved"),
                        vox_orchestrator::ApprovalOutcome::Approved
                    );

                    // 2. vox_project_capsule_upsert: unauthenticated and Read callers park (no human bypass),
                    // while authenticated Write bypasses the park and reaches binding validation without writing.
                    let capsule_args = serde_json::json!({
                        "project_id": "m2-test-proj",
                        "slug": "m2-test-proj",
                        "display_name": "M2 Test Project",
                        "priority_tier": "foreground_interactive",
                        "repo_bindings": [{
                            "repository_id": "m2-repo",
                            "root_path": "/nonexistent-m2-floor-origin-test-repo",
                            "access_mode": "workspace_isolated",
                            "integration_bookmark": "main"
                        }],
                        "scoped_instructions": "",
                        "pinned_kb_shards": [],
                        "protected_bookmarks": ["main"],
                        "created_at_ms": 1_700_000_000_000u64,
                    });
                    for (role, authenticated, label) in [
                        (AccessRole::Write, false, "unauthenticated write"),
                        (AccessRole::Read, true, "authenticated read"),
                        (AccessRole::Read, false, "unauthenticated read"),
                    ] {
                        let st = state.clone();
                        let args = capsule_args.clone();
                        let handle = tokio::spawn(async move {
                            call_tool_json_with_role(
                                &st,
                                "vox_project_capsule_upsert",
                                args,
                                role,
                                authenticated,
                            )
                            .await
                        });
                        let deadline = tokio::time::Instant::now() + vox_config::timeouts::D_15S;
                        let parked_id = loop {
                            if let Some(info) = state
                                .pending_approvals
                                .list()
                                .into_iter()
                                .find(|e| e.tool == "vox_project_capsule_upsert")
                            {
                                break info.approval_id;
                            }
                            assert!(
                                tokio::time::Instant::now() < deadline,
                                "{label} vox_project_capsule_upsert must park for approval"
                            );
                            tokio::time::sleep(vox_config::timeouts::D_20MS).await;
                        };
                        assert!(
                            state.pending_approvals.resolve(
                                &parked_id,
                                vox_orchestrator::ApprovalOutcome::Rejected,
                            ),
                            "{label} parked capsule approval should resolve cleanly"
                        );
                        let resp = handle.await.expect("join parked capsule call");
                        let resp_str = resp.as_str().unwrap_or_default();
                        assert!(
                            crate::server_state::tool_json_envelope_is_error(resp_str),
                            "{label} rejected capsule call should fail, got: {resp}"
                        );
                    }

                    let authed_capsule = tokio::time::timeout(
                        vox_config::timeouts::D_15S,
                        call_tool_json_with_role(
                            &state,
                            "vox_project_capsule_upsert",
                            capsule_args,
                            AccessRole::Write,
                            true,
                        ),
                    )
                    .await
                    .expect("authenticated write capsule upsert must bypass approval park");
                    assert!(
                        !state
                            .pending_approvals
                            .list()
                            .iter()
                            .any(|e| e.tool == "vox_project_capsule_upsert"),
                        "authenticated write capsule upsert must not park"
                    );
                    assert!(
                        crate::server_state::tool_json_envelope_is_error(
                            authed_capsule.as_str().unwrap_or_default()
                        ),
                        "nonexistent test repo binding should fail validation without writing: {authed_capsule}"
                    );
                })
        })
        .expect("spawn")
        .join()
        .expect("join");
}
