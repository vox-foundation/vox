#![cfg(feature = "transport")]
#![allow(missing_docs)]

use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use vox_mesh_types::{ExecutionOutcome, IdempotencyClaim, IdempotencyLedger};
use vox_populi::http_client::PopuliHttpClient;
use vox_populi::node_record_for_current_process;
use vox_populi::transport::{
    PopuliHttpAuth, PopuliTransportState, RemoteExecLeaseGrantRequest,
    RemoteExecLeaseReleaseRequest, RemoteExecLeaseRenewRequest, content_idempotency_key,
    populi_http_app_with_auth,
};

async fn spawn_control_plane() -> (String, tokio::task::JoinHandle<()>) {
    let state = PopuliTransportState::new();
    let listener = tokio::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
        .await
        .expect("bind control plane");
    let bound = listener.local_addr().expect("local addr");
    let app = populi_http_app_with_auth(state, PopuliHttpAuth::Open);
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let base = format!("http://{bound}");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        if reqwest::get(format!("{base}/health"))
            .await
            .is_ok_and(|r| r.status().is_success())
        {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "control plane ready timeout"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    (base, handle)
}

#[tokio::test]
async fn real_socket_lease_fencing_epoch_rejects_stale_worker_renew_and_commit() {
    let (base, server) = spawn_control_plane().await;
    let client = PopuliHttpClient::new(&base);

    // Register two distinct worker nodes over real loopback HTTP sockets.
    let node_a = node_record_for_current_process("node-a".into(), Some("127.0.0.1:41001".into()));
    let node_b = node_record_for_current_process("node-b".into(), Some("127.0.0.1:41002".into()));
    client.join(&node_a).await.expect("join node-a");
    client.join(&node_b).await.expect("join node-b");

    let scope_key = content_idempotency_key("task", b"compute-shard-7");
    let ledger = IdempotencyLedger::new();

    // Node A acquires the lease (epoch E1) and idempotency claim.
    let g1 = client
        .exec_lease_grant(&RemoteExecLeaseGrantRequest {
            claimer_node_id: "node-a".into(),
            scope_key: scope_key.clone(),
        })
        .await
        .expect("grant node-a");
    let IdempotencyClaim::Acquired { fencing_epoch: c1 } = ledger.try_claim(&scope_key, "node-a")
    else {
        panic!("expected initial claim acquisition");
    };
    assert!(g1.fencing_epoch >= 1);

    // Release Node A's lease to simulate expiry/eviction, then Node B takes over (epoch E2 > E1).
    client
        .exec_lease_release(&RemoteExecLeaseReleaseRequest {
            lease_id: g1.lease_id.clone(),
            claimer_node_id: "node-a".into(),
        })
        .await
        .expect("release node-a");
    let g2 = client
        .exec_lease_grant(&RemoteExecLeaseGrantRequest {
            claimer_node_id: "node-b".into(),
            scope_key: scope_key.clone(),
        })
        .await
        .expect("grant node-b");
    assert!(
        g2.fencing_epoch > g1.fencing_epoch,
        "takeover epoch must strictly advance: g1={}, g2={}",
        g1.fencing_epoch,
        g2.fencing_epoch
    );
    let c2 = ledger
        .force_takeover(&scope_key, "node-b")
        .expect("ledger takeover");
    assert!(c2 > c1);

    // Doubt assertion: Node A attempts stale renew using Node B's lease_id with old epoch E1 -> 409.
    let stale_renew = client
        .exec_lease_renew(&RemoteExecLeaseRenewRequest {
            lease_id: g2.lease_id.clone(),
            claimer_node_id: "node-b".into(),
            fencing_epoch: g1.fencing_epoch,
        })
        .await;
    let err = stale_renew.expect_err("stale fencing_epoch renew must be rejected");
    assert!(
        err.is_http_status(409),
        "expected HTTP 409 Conflict for stale fencing_epoch, got {err}"
    );

    // Doubt assertion: delayed Node A commit with old epoch c1 is fenced.
    assert_eq!(
        ledger.commit_fenced(
            &scope_key,
            c1,
            ExecutionOutcome::Completed {
                output: "zombie-node-a".into(),
            },
        ),
        Err(ExecutionOutcome::Fenced {
            expected_epoch: c2,
            received_epoch: c1,
        })
    );

    // Surviving Node B commits with c2 and succeeds exactly once.
    let winner = ExecutionOutcome::Completed {
        output: "valid-node-b".into(),
    };
    ledger
        .commit_fenced(&scope_key, c2, winner.clone())
        .expect("fresh commit succeeds");
    assert_eq!(ledger.get_outcome(&scope_key), Some(winner.clone()));

    // Duplicate retry receives cached terminal outcome without re-execution.
    assert_eq!(
        ledger.try_claim(&scope_key, "node-c"),
        IdempotencyClaim::AlreadyCompleted {
            fencing_epoch: c2,
            outcome: winner,
        }
    );

    server.abort();
}
