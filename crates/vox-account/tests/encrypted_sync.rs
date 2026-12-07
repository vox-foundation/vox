use serde_json::json;
use vox_account::{
    AccountManager, AuthProviderKind, MemorySessionStore, NewAccountParams, SyncOutboxEnvelope,
    seal_sync_envelope, unseal_sync_envelope,
};
use vox_crypto::generate_sym_key;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn encrypted_sync_off_by_default_enqueues_ciphertext_and_stops_when_disabled() {
    let server = MockServer::start().await;
    let tmp = tempfile::tempdir().unwrap();
    let mgr = AccountManager::open_at(tmp.path().to_path_buf(), MemorySessionStore::new()).unwrap();
    let rec = mgr
        .create_account(
            NewAccountParams {
                provider: AuthProviderKind::LocalOffline,
                display_name: "Sync Tester".into(),
                email: None,
                handle: Some("synctester".into()),
                avatar_url: None,
                provider_subject: None,
            },
            None,
        )
        .unwrap();

    assert!(!rec.sync_enabled);
    let sym_key = generate_sym_key();
    let secret_payload = br#"{"private_note":"top-secret-user-data"}"#;

    // 1. Off by default -> enqueue is a no-op and flush makes 0 HTTP requests
    let staged_disabled = mgr
        .enqueue_encrypted_sync(rec.id.as_str(), "preferences", secret_payload, &sym_key)
        .unwrap();
    assert!(staged_disabled.is_none());

    Mock::given(method("POST"))
        .and(path("/v1/sync/outbox"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "accepted": true })))
        .expect(1)
        .mount(&server)
        .await;

    let report_disabled = mgr.flush_sync_outbox(rec.id.as_str(), None).await.unwrap();
    assert!(report_disabled.stopped_because_disabled);
    assert_eq!(report_disabled.delivered, 0);

    // 2. Opt in -> staged file contains ONLY ChaCha20-Poly1305 ciphertext (never plaintext)
    mgr.set_account_sync_enabled(rec.id.as_str(), true, Some(server.uri()))
        .unwrap();
    let staged_path = mgr
        .enqueue_encrypted_sync(rec.id.as_str(), "preferences", secret_payload, &sym_key)
        .unwrap()
        .expect("enqueued when sync enabled");
    let raw_on_disk = std::fs::read_to_string(&staged_path).unwrap();
    assert!(!raw_on_disk.contains("top-secret-user-data"));
    let parsed_env: SyncOutboxEnvelope = serde_json::from_str(&raw_on_disk).unwrap();
    assert_eq!(parsed_env.cipher, "chacha20poly1305-v1");
    assert_eq!(
        unseal_sync_envelope(&parsed_env, &sym_key).unwrap(),
        secret_payload
    );

    // 3. Flush delivers 1 envelope to mock sync endpoint and clears outbox
    let report_ok = mgr
        .flush_sync_outbox(rec.id.as_str(), Some("bearer-tok"))
        .await
        .unwrap();
    assert!(!report_ok.stopped_because_disabled);
    assert_eq!(report_ok.delivered, 1);
    assert_eq!(report_ok.remaining, 0);

    // 4. Disabling sync stops outbound delivery immediately even if another item is staged manually
    mgr.set_account_sync_enabled(rec.id.as_str(), false, None)
        .unwrap();
    assert!(
        mgr.enqueue_encrypted_sync(rec.id.as_str(), "metadata", b"{}", &sym_key)
            .unwrap()
            .is_none()
    );
    let report_stopped = mgr.flush_sync_outbox(rec.id.as_str(), None).await.unwrap();
    assert!(report_stopped.stopped_because_disabled);
    assert_eq!(report_stopped.delivered, 0);
}

#[test]
fn unseal_rejects_tampered_envelope_metadata_aad() {
    let key = generate_sym_key();
    let payload = br#"{"theme":"dark"}"#;
    let env = seal_sync_envelope("acc_alpha", "preferences", payload, &key).unwrap();
    assert_eq!(unseal_sync_envelope(&env, &key).unwrap(), payload);

    let mut bad_kind = env.clone();
    bad_kind.kind = "metadata".to_string();
    assert!(
        unseal_sync_envelope(&bad_kind, &key).is_err(),
        "tampering env.kind must fail AEAD authentication"
    );

    let mut bad_account = env.clone();
    bad_account.account_id = "acc_beta".to_string();
    assert!(
        unseal_sync_envelope(&bad_account, &key).is_err(),
        "tampering env.account_id must fail AEAD authentication"
    );

    let mut bad_entry = env.clone();
    bad_entry.entry_id = "sync_tampered".to_string();
    assert!(
        unseal_sync_envelope(&bad_entry, &key).is_err(),
        "tampering env.entry_id must fail AEAD authentication"
    );

    let mut bad_created_at = env.clone();
    bad_created_at.created_at = "2000-01-01T00:00:00Z".to_string();
    assert!(
        unseal_sync_envelope(&bad_created_at, &key).is_err(),
        "tampering env.created_at must fail AEAD authentication"
    );
}
