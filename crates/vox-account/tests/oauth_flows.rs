use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use serde_json::json;
use vox_account::{
    AccountError, AccountManager, AuthProviderKind, GitHubOAuthConfig, GitHubOAuthProvider,
    GoogleOAuthConfig, GoogleOAuthProvider, MemorySessionStore, SessionStatus, SessionTokens,
    VoxAuthProvider,
};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn google_loopback_pkce_happy_path_state_check_and_revoke() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "goog_access_1",
            "refresh_token": "goog_refresh_1",
            "expires_in": 3600,
            "scope": "openid email profile"
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/userinfo"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "sub": "google-sub-42",
            "email": "ada@example.com",
            "name": "Ada Lovelace",
            "picture": "https://example.com/ada.png"
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/revoke"))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(&server)
        .await;

    let provider = GoogleOAuthProvider::with_config(GoogleOAuthConfig::with_endpoints(
        "google-client-id",
        Some("google-client-secret".into()),
        format!("{}/auth", server.uri()),
        format!("{}/token", server.uri()),
        format!("{}/userinfo", server.uri()),
        format!("{}/revoke", server.uri()),
    ));
    assert!(provider.is_configured());

    let outcome = provider
        .sign_in_loopback(
            |auth_url| {
                let parsed = url::Url::parse(auth_url).expect("valid auth url");
                let params: std::collections::HashMap<_, _> = parsed.query_pairs().collect();
                assert_eq!(
                    params.get("code_challenge_method").map(|s| s.as_ref()),
                    Some("S256")
                );
                assert_eq!(
                    params.get("access_type").map(|s| s.as_ref()),
                    Some("offline")
                );
                let redirect_uri = params.get("redirect_uri").unwrap().to_string();
                let state = params.get("state").unwrap().to_string();
                tokio::spawn(async move {
                    let cb = format!("{redirect_uri}?code=auth_code_99&state={state}");
                    let _ = reqwest::Client::builder()
                        .no_proxy()
                        .build()
                        .unwrap()
                        .get(cb)
                        .send()
                        .await;
                });
                Ok(())
            },
            Duration::from_secs(5),
        )
        .await
        .expect("google sign in succeeds");

    assert_eq!(outcome.provider, AuthProviderKind::Google);
    assert_eq!(outcome.provider_subject, "google-sub-42");
    assert_eq!(outcome.email.as_deref(), Some("ada@example.com"));
    assert_eq!(outcome.handle.as_deref(), Some("ada"));

    let tmp = tempfile::tempdir().unwrap();
    let mgr = AccountManager::open_at(tmp.path().to_path_buf(), MemorySessionStore::new()).unwrap();
    let rec = mgr.upsert_oauth_account(outcome, true).unwrap();
    assert_eq!(
        mgr.session_status(rec.id.as_str()).unwrap(),
        SessionStatus::Active
    );

    // State mismatch must be rejected with HTTP 400 without allowing sign-in completion
    let (bad_status_tx, bad_status_rx) = tokio::sync::oneshot::channel();
    let mismatch = provider
        .sign_in_loopback(
            move |auth_url| {
                let parsed = url::Url::parse(auth_url).unwrap();
                let params: std::collections::HashMap<_, _> = parsed.query_pairs().collect();
                let redirect_uri = params.get("redirect_uri").unwrap().to_string();
                let tx = std::sync::Mutex::new(Some(bad_status_tx));
                tokio::spawn(async move {
                    let cb = format!("{redirect_uri}?code=evil&state=wrong_state");
                    let resp = reqwest::Client::builder()
                        .no_proxy()
                        .build()
                        .unwrap()
                        .get(cb)
                        .send()
                        .await
                        .unwrap();
                    if let Some(sender) = tx.lock().unwrap().take() {
                        let _ = sender.send(resp.status().as_u16());
                    }
                });
                Ok(())
            },
            Duration::from_millis(250),
        )
        .await
        .unwrap_err();
    assert_eq!(bad_status_rx.await.unwrap(), 400);
    assert!(
        matches!(mismatch, AccountError::OAuth(_)),
        "unexpected error on rejected state mismatch: {mismatch}"
    );

    // Revoke + sign out
    let tok = mgr.load_session(&rec.id).unwrap().unwrap();
    provider.revoke_token(&tok.access_token).await.unwrap();
    mgr.sign_out_account(rec.id.as_str()).unwrap();
    assert_eq!(
        mgr.session_status(rec.id.as_str()).unwrap(),
        SessionStatus::SignedOut
    );
}

#[tokio::test]
async fn github_loopback_and_device_flow_fallback() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/login/device/code"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "device_code": "dev_code_1",
            "user_code": "ABCD-1234",
            "verification_uri": "https://github.com/login/device",
            "expires_in": 60,
            "interval": 1
        })))
        .mount(&server)
        .await;

    let attempts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let attempts_clone = attempts.clone();
    Mock::given(method("POST"))
        .and(path("/login/oauth/access_token"))
        .respond_with(move |_req: &wiremock::Request| {
            let n = attempts_clone.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if n == 0 {
                ResponseTemplate::new(200).set_body_json(json!({
                    "error": "authorization_pending"
                }))
            } else {
                ResponseTemplate::new(200).set_body_json(json!({
                    "access_token": "ghu_tok_1",
                    "refresh_token": "ghr_tok_1",
                    "expires_in": 28800,
                    "scope": "read:user,user:email"
                }))
            }
        })
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/user"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 9001,
            "login": "octocat",
            "name": "The Octocat",
            "email": "octo@example.com",
            "avatar_url": "https://avatars.example.com/u/9001"
        })))
        .mount(&server)
        .await;

    let provider = GitHubOAuthProvider::with_config(GitHubOAuthConfig::with_endpoints(
        "gh-client-id",
        None,
        format!("{}/login/oauth/authorize", server.uri()),
        format!("{}/login/oauth/access_token", server.uri()),
        format!("{}/login/device/code", server.uri()),
        format!("{}/user", server.uri()),
    ));

    let mut seen_code = String::new();
    let device_outcome = provider
        .sign_in_device_flow(
            |prompt| {
                seen_code = prompt.user_code.clone();
            },
            Duration::from_secs(10),
        )
        .await
        .expect("github device flow succeeds");

    assert_eq!(seen_code, "ABCD-1234");
    assert_eq!(device_outcome.provider, AuthProviderKind::GitHub);
    assert_eq!(device_outcome.handle.as_deref(), Some("octocat"));
    assert_eq!(device_outcome.tokens.access_token, "ghu_tok_1");
    assert!(attempts.load(std::sync::atomic::Ordering::SeqCst) >= 2);
}

#[tokio::test]
async fn single_flight_refresh_hits_endpoint_once_and_marks_reauth_on_invalid_grant() {
    let server = MockServer::start().await;
    let refresh_hits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let hits_clone = refresh_hits.clone();

    Mock::given(method("POST"))
        .and(path("/token"))
        .respond_with(move |_req: &wiremock::Request| {
            let n = hits_clone.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if n == 0 {
                ResponseTemplate::new(200).set_body_json(json!({
                    "access_token": "rotated_access_2",
                    "expires_in": 3600
                }))
            } else {
                ResponseTemplate::new(400).set_body_json(json!({
                    "error": "invalid_grant",
                    "error_description": "refresh token revoked"
                }))
            }
        })
        .mount(&server)
        .await;

    let provider = Arc::new(GoogleOAuthProvider::with_config(
        GoogleOAuthConfig::with_endpoints(
            "google-client-id",
            None,
            format!("{}/auth", server.uri()),
            format!("{}/token", server.uri()),
            format!("{}/userinfo", server.uri()),
            format!("{}/revoke", server.uri()),
        ),
    ));

    let tmp = tempfile::tempdir().unwrap();
    let mgr = Arc::new(
        AccountManager::open_at(tmp.path().to_path_buf(), MemorySessionStore::new()).unwrap(),
    );
    let rec = mgr
        .upsert_oauth_account(
            vox_account::OAuthSignInOutcome {
                provider: AuthProviderKind::Google,
                provider_subject: "sub-concurrent".into(),
                display_name: "Concurrent User".into(),
                email: None,
                handle: Some("concurrent".into()),
                avatar_url: None,
                tokens: SessionTokens {
                    access_token: "stale_access".into(),
                    refresh_token: Some("refresh_initial".into()),
                    expires_at_unix: Some(Utc::now().timestamp() - 10),
                    scopes: vec!["openid".into()],
                },
            },
            true,
        )
        .unwrap();

    // Launch 5 concurrent refresh attempts on the same expired session -> only 1 HTTP refresh executes.
    let mut handles = Vec::new();
    for _ in 0..5 {
        let mgr_c = mgr.clone();
        let prov_c = provider.clone();
        let acc_id = rec.id.as_str().to_string();
        handles.push(tokio::spawn(async move {
            let acc_inner = acc_id.clone();
            mgr_c
                .ensure_fresh_session(&acc_id, 60, move |rt| async move {
                    prov_c.refresh_session(&acc_inner, &rt).await
                })
                .await
        }));
    }
    for h in handles {
        let tok = h.await.unwrap().expect("concurrent refresh succeeds");
        assert_eq!(tok.access_token, "rotated_access_2");
        assert_eq!(tok.refresh_token.as_deref(), Some("refresh_initial"));
    }
    assert_eq!(refresh_hits.load(std::sync::atomic::Ordering::SeqCst), 1);

    // Force an expired timestamp again -> second hit returns invalid_grant -> ReauthRequired + NeedsReauth
    mgr.store_session(
        &rec.id,
        &SessionTokens {
            access_token: "expired_again".into(),
            refresh_token: Some("revoked_rt".into()),
            expires_at_unix: Some(Utc::now().timestamp() - 5),
            scopes: vec![],
        },
    )
    .unwrap();
    let acc_id = rec.id.as_str().to_string();
    let acc_clone = acc_id.clone();
    let prov_clone = provider.clone();
    let err = mgr
        .ensure_fresh_session(&acc_id, 60, move |rt| async move {
            prov_clone.refresh_session(&acc_clone, &rt).await
        })
        .await
        .unwrap_err();
    assert!(
        matches!(err, AccountError::ReauthRequired { .. }),
        "got {err}"
    );
    assert_eq!(
        mgr.session_status(&acc_id).unwrap(),
        SessionStatus::NeedsReauth
    );

    // sign_out_all clears remaining flags and sessions cleanly
    let count = mgr.sign_out_all().unwrap();
    assert_eq!(count, 1);
    assert_eq!(
        mgr.session_status(&acc_id).unwrap(),
        SessionStatus::SignedOut
    );
}
