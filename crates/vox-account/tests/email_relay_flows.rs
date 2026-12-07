use std::time::Duration;

use serde_json::json;
use vox_account::{
    AccountError, AccountManager, AuthProviderKind, EmailRelayConfig, EmailRelayProvider,
    MemorySessionStore, SessionStatus, VoxAuthProvider, available_auth_providers_with,
};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn email_otp_start_verify_refresh_and_revoke_flow() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/auth/email/start"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "challenge_id": "chal_12345678",
            "delivery": "otp",
            "expires_in_secs": 300
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/v1/auth/email/verify"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "subject": "email_subj_grace",
            "email": "grace@example.com",
            "display_name": "Grace Hopper",
            "access_token": "email_acc_1",
            "refresh_token": "email_ref_1",
            "expires_in": 3600
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/v1/auth/email/refresh"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({
            "error": "invalid_grant",
            "error_description": "refresh token expired"
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/v1/auth/email/revoke"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "revoked": true })))
        .expect(1)
        .mount(&server)
        .await;

    let provider = EmailRelayProvider::with_config(EmailRelayConfig::with_base_url(server.uri()));
    assert!(provider.is_configured());

    let chal = provider.start_otp("Grace@Example.com").await.unwrap();
    assert_eq!(chal.challenge_id, "chal_12345678");
    assert_eq!(chal.delivery, "otp");

    let outcome = provider
        .verify_code(&chal.challenge_id, "123456")
        .await
        .unwrap();
    assert_eq!(outcome.provider, AuthProviderKind::EmailRelay);
    assert_eq!(outcome.email.as_deref(), Some("grace@example.com"));
    assert_eq!(outcome.display_name, "Grace Hopper");

    let tmp = tempfile::tempdir().unwrap();
    let mgr = AccountManager::open_at(tmp.path().to_path_buf(), MemorySessionStore::new()).unwrap();
    let rec = mgr.upsert_oauth_account(outcome, true).unwrap();
    assert_eq!(
        mgr.session_status(rec.id.as_str()).unwrap(),
        SessionStatus::Active
    );

    let err = provider
        .refresh_session(rec.id.as_str(), "email_ref_1")
        .await
        .unwrap_err();
    assert!(matches!(err, AccountError::ReauthRequired { .. }));

    provider.revoke_token("email_acc_1").await.unwrap();
}

#[tokio::test]
async fn email_magic_link_uses_loopback_exchange_code_without_tokens_in_url() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/auth/email/start"))
        .respond_with(move |req: &wiremock::Request| {
            let body: serde_json::Value = req.body_json().unwrap();
            let redirect_uri = body["redirect_uri"].as_str().unwrap().to_string();
            let state = body["state"].as_str().unwrap().to_string();
            assert!(redirect_uri.starts_with("http://127.0.0.1:"));
            ResponseTemplate::new(200).set_body_json(json!({
                "challenge_id": "chal_magic_99",
                "delivery": "magic_link",
                "expires_in_secs": 300,
                "magic_link_url": format!("{redirect_uri}?code=opaque_once_code&state={state}")
            }))
        })
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/v1/auth/email/verify"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "subject": "email_subj_magic",
            "email": "magic@example.com",
            "access_token": "email_magic_access",
            "expires_in": 900
        })))
        .mount(&server)
        .await;

    let provider = EmailRelayProvider::with_config(EmailRelayConfig::with_base_url(server.uri()));
    let outcome = provider
        .sign_in_magic_link(
            "magic@example.com",
            |magic_url| {
                assert!(!magic_url.starts_with("vox://"));
                assert!(!magic_url.contains("email_magic_access"));
                let url_owned = magic_url.to_string();
                tokio::spawn(async move {
                    let _ = reqwest::Client::builder()
                        .no_proxy()
                        .build()
                        .unwrap()
                        .get(url_owned)
                        .send()
                        .await;
                });
                Ok(())
            },
            Duration::from_secs(5),
        )
        .await
        .expect("magic link loopback exchange succeeds");

    assert_eq!(outcome.provider_subject, "email_subj_magic");
    assert_eq!(outcome.tokens.access_token, "email_magic_access");
}

#[tokio::test]
async fn unconfigured_email_relay_returns_provider_not_configured_and_is_hidden_when_unset() {
    let unconfigured = EmailRelayProvider::unconfigured();
    assert!(!unconfigured.is_configured());
    let err = unconfigured.start_otp("a@example.com").await.unwrap_err();
    assert!(matches!(err, AccountError::ProviderNotConfigured { .. }));

    if vox_secrets::resolve_env_only(vox_secrets::SecretId::VoxAuthRelayUrl)
        .expose()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_none()
    {
        assert!(
            !available_auth_providers_with(|id| {
                vox_secrets::resolve_env_only(id)
                    .expose()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            })
            .iter()
            .any(|p| p.id == "email_relay"),
            "email_relay must be omitted when VOX_AUTH_RELAY_URL is not configured"
        );
    }
}
