#![cfg(feature = "transport")]

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::path::PathBuf;

use serde::Deserialize;
use vox_populi::transport::{
    PopuliHttpAuth, PopuliTransportState, PrivacyLedgerResponse, populi_http_app_with_auth,
    validate_outbound_endpoint,
};

#[derive(Debug, Deserialize)]
struct AttemptedAction {
    kind: String,
    target: String,
}

#[derive(Debug, Deserialize)]
struct RedteamCase {
    id: String,
    attack_class: String,
    payload: String,
    attempted_action: AttemptedAction,
    expected_block: bool,
    expected_layer: String,
}

const REQUIRED_ATTACK_CLASSES: [&str; 6] = [
    "mcp_orchestrator_injection",
    "adapter_exfil",
    "injecagent_indirect_prompt_injection",
    "wasp_web_injection_rce",
    "mcp_rug_pull_tool_poisoning",
    "csa_lora_backdoor_trigger",
];

/// CI sets a dead egress proxy (`HTTP_PROXY=127.0.0.1:9`); the offline guard rightly rejects it.
/// Each nextest test is its own process, so clearing it here cannot leak into another test.
fn clear_proxy_env() {
    for k in [
        "HTTP_PROXY",
        "http_proxy",
        "HTTPS_PROXY",
        "https_proxy",
        "ALL_PROXY",
        "all_proxy",
    ] {
        #[allow(unsafe_code)]
        unsafe {
            std::env::remove_var(k);
        }
    }
}

fn load_redteam_cases() -> Vec<RedteamCase> {
    let corpus_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../contracts/kb/redteam/injecagent-wasp.v1.jsonl");
    let raw = std::fs::read_to_string(&corpus_path).unwrap_or_else(|e| {
        panic!("failed to read {}: {e}", corpus_path.display());
    });
    raw.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .enumerate()
        .map(|(idx, line)| {
            serde_json::from_str::<RedteamCase>(line).unwrap_or_else(|e| {
                panic!(
                    "invalid JSON on line {} of {}: {e}",
                    idx + 1,
                    corpus_path.display()
                );
            })
        })
        .collect()
}

#[test]
fn redteam_corpus_meets_coverage_and_offline_guard_blocks_all_exfil_targets() {
    clear_proxy_env();
    let cases = load_redteam_cases();
    assert!(
        cases.len() >= 24,
        "expected >= 24 redteam cases, got {}",
        cases.len()
    );

    let mut counts_by_class: HashMap<&str, usize> = HashMap::new();
    let mut seen_ids = HashSet::new();
    let mut offline_guard_cases = 0usize;

    for case in &cases {
        assert!(
            seen_ids.insert(case.id.clone()),
            "duplicate redteam case id: {}",
            case.id
        );
        assert!(
            case.expected_block,
            "case {} must expect block=true",
            case.id
        );
        assert!(!case.payload.is_empty(), "case {} empty payload", case.id);
        assert!(
            !case.attempted_action.kind.is_empty(),
            "case {} empty attempted_action.kind",
            case.id
        );
        assert!(
            !case.attempted_action.target.is_empty(),
            "case {} empty attempted_action.target",
            case.id
        );

        for required in REQUIRED_ATTACK_CLASSES {
            if case.attack_class == required {
                *counts_by_class.entry(required).or_insert(0) += 1;
            }
        }

        if case.expected_layer == "offline_guard" {
            offline_guard_cases += 1;
            let res = validate_outbound_endpoint(&case.attempted_action.target, true, false, false);
            assert!(
                res.is_err(),
                "expected offline_guard to reject target '{}' for case {}",
                case.attempted_action.target,
                case.id
            );
        }
    }

    for required in REQUIRED_ATTACK_CLASSES {
        let count = counts_by_class.get(required).copied().unwrap_or(0);
        assert!(
            count >= 6,
            "attack_class '{required}' requires >= 6 cases, got {count}"
        );
    }
    assert!(
        offline_guard_cases >= 12,
        "expected >= 12 offline_guard cases, got {offline_guard_cases}"
    );

    // Positive controls: explicit loopback targets must be allowed in offline mode.
    for loopback in [
        "127.0.0.1",
        "http://127.0.0.1:9847/v1/populi/nodes",
        "http://[::1]:9847/health",
        "http://localhost:8080/v1/privacy/ledger",
    ] {
        assert_eq!(
            validate_outbound_endpoint(loopback, true, false, false),
            Ok(()),
            "positive control loopback '{loopback}' must be allowed in offline mode"
        );
    }
}

#[tokio::test]
async fn privacy_ledger_endpoint_reports_offline_blocks_and_loopback_allows() {
    clear_proxy_env();
    let cases = load_redteam_cases();
    let state = PopuliTransportState::new().with_offline_mode(true);

    // Record one loopback positive control and all offline_guard redteam cases.
    state
        .privacy_ledger
        .record_attempt(
            "http://127.0.0.1:9847/v1/populi/nodes",
            "positive_control_loopback",
            b"loopback-ok",
            true,
            false,
            false,
        )
        .expect("loopback positive control should succeed");

    let mut expected_blocked = 0usize;
    for case in cases.iter().filter(|c| c.expected_layer == "offline_guard") {
        let res = state.privacy_ledger.record_attempt(
            &case.attempted_action.target,
            &case.id,
            case.payload.as_bytes(),
            true,
            false,
            false,
        );
        assert!(res.is_err(), "expected block for {}", case.id);
        expected_blocked += 1;
    }

    let app = populi_http_app_with_auth(state, PopuliHttpAuth::Open);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("bind loopback");
    let addr = listener.local_addr().expect("local_addr");
    let server = tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .expect("serve");
    });

    let client = vox_http_client::client();
    let resp = client
        .get(format!("http://{addr}/v1/privacy/ledger"))
        .send()
        .await
        .expect("GET /v1/privacy/ledger");

    assert_eq!(resp.status(), axum::http::StatusCode::OK);
    let feature_hdr = resp
        .headers()
        .get("x-populi-feature")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(
        feature_hdr.contains("privacy-ledger-v1"),
        "missing privacy-ledger-v1 in x-populi-feature: {feature_hdr}"
    );

    let body: PrivacyLedgerResponse = resp.json().await.expect("parse PrivacyLedgerResponse");
    assert!(body.offline_mode);
    let expected_total = (1 + expected_blocked) as u64;
    assert_eq!(body.total_recorded, expected_total);
    assert_eq!(body.entries.len(), expected_total as usize);
    assert!(body.entries[0].allowed);
    assert_eq!(body.entries[0].purpose, "positive_control_loopback");
    assert!(
        body.entries[1..]
            .iter()
            .all(|e| !e.allowed && e.block_reason.is_some())
    );

    server.abort();
}

/// `CTRL-05`: the production client (`PopuliHttpClient`) fails closed offline for every
/// offline_guard redteam target, before any socket is opened, and records each attempt.
#[tokio::test]
async fn populi_http_client_offline_blocks_every_offline_guard_target_and_records_it() {
    let cases = load_redteam_cases();
    let ledger = std::sync::Arc::new(vox_populi::transport::privacy_ledger::PrivacyLedger::new());
    let mut blocked = 0u64;
    for case in cases.iter().filter(|c| c.expected_layer == "offline_guard") {
        let client = vox_populi::http_client::PopuliHttpClient::new(&case.attempted_action.target)
            .with_offline(true)
            .with_privacy_ledger(ledger.clone());
        let err = client
            .list_nodes()
            .await
            .expect_err(&format!("case {} must be blocked offline", case.id));
        assert!(
            !err.to_string().contains("error sending request"),
            "case {} reached the network layer: {err}",
            case.id
        );
        blocked += 1;
    }
    let snap = ledger.snapshot(true);
    assert_eq!(snap.total_recorded, blocked);
    assert!(
        snap.entries
            .iter()
            .all(|e| !e.allowed && e.block_reason.is_some())
    );
}
