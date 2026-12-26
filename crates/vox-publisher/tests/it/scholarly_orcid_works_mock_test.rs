//! ORCID Works write path against a local axum mock (no network).
use crate::common::wait_for_local_server;
use std::sync::{Arc, Mutex};

use axum::{
    Router,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::IntoResponse,
    routing::{post, put},
};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use vox_publisher::scholarly::ScholarlyError;
use vox_publisher::scholarly::orcid_oauth::{PkceVerifier, TokenExchangeRequest};
use vox_publisher::scholarly::orcid_works::{
    OrcidContributor, OrcidEndpoints, OrcidEnv, OrcidExternalId, OrcidWork, OrcidWorksClient,
    exchange_token,
};

#[derive(Default)]
struct Seen {
    /// (method, path, auth header, body)
    calls: Vec<(String, String, String, String)>,
    fail_status: Option<u16>,
    content_types: Vec<String>,
}
type Shared = Arc<Mutex<Seen>>;

fn rec(s: &Shared, m: &str, p: &str, h: &HeaderMap, b: &Bytes) -> Option<u16> {
    let mut g = s.lock().unwrap();
    let auth = h
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    g.calls.push((
        m.into(),
        p.into(),
        auth,
        String::from_utf8_lossy(b).into_owned(),
    ));
    if p.ends_with("/work") {
        g.content_types.push(
            h.get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_string(),
        );
    }
    g.fail_status
}

async fn create(
    State(s): State<Shared>,
    Path(orcid): Path<String>,
    h: HeaderMap,
    b: Bytes,
) -> impl IntoResponse {
    if let Some(code) = rec(&s, "POST", &format!("/v3.0/{orcid}/work"), &h, &b) {
        return (
            StatusCode::from_u16(code).unwrap(),
            HeaderMap::new(),
            "boom".to_string(),
        );
    }
    let mut out = HeaderMap::new();
    out.insert(
        header::LOCATION,
        format!("https://api.sandbox.orcid.org/v3.0/{orcid}/work/424242")
            .parse()
            .unwrap(),
    );
    (StatusCode::CREATED, out, String::new())
}

async fn update(
    State(s): State<Shared>,
    Path((orcid, pc)): Path<(String, String)>,
    h: HeaderMap,
    b: Bytes,
) -> impl IntoResponse {
    if let Some(code) = rec(&s, "PUT", &format!("/v3.0/{orcid}/work/{pc}"), &h, &b) {
        return (StatusCode::from_u16(code).unwrap(), "boom".to_string());
    }
    (StatusCode::OK, "{}".to_string())
}

async fn token(State(s): State<Shared>, h: HeaderMap, b: Bytes) -> impl IntoResponse {
    if let Some(code) = rec(&s, "POST", "/oauth/token", &h, &b) {
        return (StatusCode::from_u16(code).unwrap(), "denied".to_string());
    }
    (
        StatusCode::OK,
        json!({"access_token":"tok-abc","token_type":"bearer","orcid":"0000-0001-2345-6789"})
            .to_string(),
    )
}

async fn spawn() -> (String, Shared) {
    let seen: Shared = Arc::default();
    let app = Router::new()
        .route("/v3.0/{orcid}/work", post(create))
        .route("/v3.0/{orcid}/work/{pc}", put(update))
        .route("/oauth/token", post(token))
        .with_state(seen.clone());
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    wait_for_local_server(addr, "orcid mock").await;
    (format!("http://{addr}"), seen)
}

fn work() -> OrcidWork {
    OrcidWork {
        title: "A Title".into(),
        short_description: Some("abstract".into()),
        work_type: "journal-article".into(),
        publication_year: Some(2026),
        publication_month: Some(12),
        publication_day: None,
        external_ids: vec![OrcidExternalId {
            id_type: "doi".into(),
            value: "10.5281/zenodo.1".into(),
        }],
        url: Some("https://doi.org/10.5281/zenodo.1".into()),
        contributors: vec![OrcidContributor {
            name: "Ada L".into(),
            role: "author".into(),
        }],
    }
}

const ORCID: &str = "0000-0001-2345-6789";

#[tokio::test]
async fn create_returns_put_code_and_uses_bearer() {
    let (base, seen) = spawn().await;
    let c = OrcidWorksClient::new(base, "tok".into()).unwrap();
    let pc = c.upsert_work(ORCID, &work(), None).await.unwrap();
    assert_eq!(pc, "424242");
    let g = seen.lock().unwrap();
    assert_eq!(g.calls.len(), 1);
    assert_eq!(g.calls[0].0, "POST");
    assert_eq!(g.calls[0].2, "Bearer tok");
    let body: Value = serde_json::from_str(&g.calls[0].3).unwrap();
    assert_eq!(body["title"]["title"]["value"], "A Title");
    assert_eq!(body["type"], "journal-article");
    assert_eq!(
        body["external-ids"]["external-id"][0]["external-id-relationship"],
        "self"
    );
    assert!(body.get("put-code").is_none());
}

#[tokio::test]
async fn stored_put_code_issues_put_with_put_code_in_body() {
    let (base, seen) = spawn().await;
    let c = OrcidWorksClient::new(base, "tok".into()).unwrap();
    let pc = c.upsert_work(ORCID, &work(), Some("424242")).await.unwrap();
    assert_eq!(pc, "424242");
    let g = seen.lock().unwrap();
    assert_eq!(g.calls[0].0, "PUT");
    assert_eq!(g.calls[0].1, format!("/v3.0/{ORCID}/work/424242"));
    let body: Value = serde_json::from_str(&g.calls[0].3).unwrap();
    assert_eq!(body["put-code"], 424242);
}

#[tokio::test]
async fn non_2xx_is_classified_error() {
    let (base, seen) = spawn().await;
    let c = OrcidWorksClient::new(base, "tok".into()).unwrap();
    seen.lock().unwrap().fail_status = Some(401);
    let e = c.upsert_work(ORCID, &work(), None).await.unwrap_err();
    assert!(
        matches!(e, ScholarlyError::Auth { status: 401, .. }),
        "{e:?}"
    );
    seen.lock().unwrap().fail_status = Some(409);
    let e = c.upsert_work(ORCID, &work(), Some("1")).await.unwrap_err();
    assert!(
        matches!(e, ScholarlyError::Http { status: 409, .. }),
        "{e:?}"
    );
    seen.lock().unwrap().fail_status = Some(503);
    assert!(
        c.upsert_work(ORCID, &work(), None)
            .await
            .unwrap_err()
            .retryable()
    );
}

#[tokio::test]
async fn token_exchange_parses_token_and_checks_status() {
    let (base, seen) = spawn().await;
    let req = TokenExchangeRequest {
        client_id: "APP-X".into(),
        client_secret: "sec".into(),
        code: "code1".into(),
        redirect_uri: "http://localhost/cb".into(),
        code_verifier: PkceVerifier("ver".into()),
    };
    let t = exchange_token(&base, &req).await.unwrap();
    assert_eq!(t.access_token, "tok-abc");
    assert!(
        seen.lock().unwrap().calls[0]
            .3
            .contains("code_verifier=ver")
    );
    seen.lock().unwrap().fail_status = Some(400);
    assert!(exchange_token(&base, &req).await.is_err());
}

#[test]
fn production_is_never_the_default() {
    assert_eq!(OrcidEnv::default(), OrcidEnv::Sandbox);
    let d = OrcidEndpoints::from_env(OrcidEnv::default());
    assert!(d.api_base.contains("sandbox.orcid.org"));
    assert!(d.oauth_base.contains("sandbox.orcid.org"));
    let p = OrcidEndpoints::from_env(OrcidEnv::Production);
    assert_eq!(p.api_base, "https://api.orcid.org");
    assert_eq!(p.oauth_base, "https://orcid.org");
}

#[tokio::test]
async fn malformed_orcid_id_is_rejected_before_any_request() {
    let (base, seen) = spawn().await;
    let c = OrcidWorksClient::new(base, "tok".into()).unwrap();
    for bad in ["../0000-0001-2345-6789", "0000-0001-2345", "x/y", ""] {
        assert!(matches!(
            c.upsert_work(bad, &work(), None).await,
            Err(ScholarlyError::Config { .. })
        ));
        assert!(c.upsert_work(bad, &work(), Some("1")).await.is_err());
    }
    assert!(seen.lock().unwrap().calls.is_empty());
    c.upsert_work("0000-0002-1825-009X", &work(), None)
        .await
        .unwrap();
}

#[test]
fn debug_never_prints_the_access_token() {
    let c = OrcidWorksClient::new("http://x".into(), "super-secret-tok".into()).unwrap();
    assert!(!format!("{c:?}").contains("super-secret-tok"));
}

#[tokio::test]
async fn blank_put_code_is_a_create_receipt() {
    let (base, seen) = spawn().await;
    let c = OrcidWorksClient::new(base, "tok".into()).unwrap();
    let r = c.upsert_receipt(ORCID, &work(), Some("  ")).await.unwrap();
    assert_eq!(r.status, "created");
    assert_eq!(seen.lock().unwrap().calls[0].0, "POST");
}

mod publish {
    use super::*;
    use vox_publisher::publication::PublicationManifest;
    use vox_publisher::publication_preflight::{PreflightProfile, run_preflight};
    use vox_publisher::scholarly::orcid_publish::{
        StoredToken, WorkOverrides, authorization_url, code_from_input, preview, refusal_reasons,
        send, work_from_manifest,
    };

    fn manifest() -> PublicationManifest {
        PublicationManifest {
            publication_id: "p1".into(),
            content_type: "scientia".into(),
            source_ref: None,
            title: "T".into(),
            author: "Ada L".into(),
            abstract_text: Some("abs".into()),
            body_markdown: "body".into(),
            citations_json: None,
            metadata_json: Some(r#"{"doi":"10.5281/zenodo.1"}"#.into()),
        }
    }

    fn token(sandbox: bool) -> StoredToken {
        StoredToken {
            access_token: "tok".into(),
            orcid: ORCID.into(),
            sandbox,
        }
    }

    #[test]
    fn manifest_maps_to_work_and_needs_an_identifier() {
        let w = work_from_manifest(&manifest(), &WorkOverrides::default()).unwrap();
        let p = preview(OrcidEnv::default(), None, &w, None);
        assert_eq!(p["method"], "POST");
        assert_eq!(
            p["url"],
            "https://api.sandbox.orcid.org/v3.0/{orcid-id}/work"
        );
        assert_eq!(p["body"]["type"], "preprint");
        assert_eq!(
            p["body"]["url"]["value"],
            "https://doi.org/10.5281/zenodo.1"
        );
        assert_eq!(
            p["body"]["contributors"]["contributor"][0]["contributor-attributes"]["contributor-role"],
            "author"
        );
        assert!(p["body"].get("publication-date").is_none());
        assert_eq!(
            preview(OrcidEnv::Sandbox, Some(ORCID), &w, Some("7"))["method"],
            "PUT"
        );
        let mut bare = manifest();
        bare.metadata_json = None;
        assert!(work_from_manifest(&bare, &WorkOverrides::default()).is_err());
    }

    #[test]
    fn missing_novelty_socrates_and_approvals_each_refuse() {
        let m = manifest();
        let r = run_preflight(&m, PreflightProfile::Default);
        let reasons = refusal_reasons(&m, &r, false).join("\n");
        for needle in ["novelty", "Socrates", "two distinct approvers"] {
            assert!(reasons.contains(needle), "{needle}: {reasons}");
        }
    }

    #[tokio::test]
    async fn refused_or_wrong_environment_sends_nothing() {
        let (base, seen) = spawn().await;
        let w = work();
        let refused = vec!["novelty".to_string()];
        let t = token(true);
        let e = send(base.clone(), OrcidEnv::Sandbox, &t, &w, None, &refused).await;
        assert!(e.is_err());
        let e = send(base, OrcidEnv::Production, &t, &w, None, &[]).await;
        assert!(e.is_err());
        assert!(seen.lock().unwrap().calls.is_empty());
    }

    #[tokio::test]
    async fn send_posts_orcid_json_and_tags_sandbox_receipt() {
        let (base, seen) = spawn().await;
        let r = send(base, OrcidEnv::Sandbox, &token(true), &work(), None, &[])
            .await
            .unwrap();
        assert_eq!(r.adapter, "orcid_sandbox");
        assert_eq!(r.external_submission_id, "424242");
        assert_eq!(
            seen.lock().unwrap().content_types,
            ["application/vnd.orcid+json"]
        );
    }

    #[test]
    fn authorization_and_code_entry() {
        let url = authorization_url(
            OrcidEnv::Sandbox,
            "APP-X",
            "https://localhost/cb",
            "st1",
            &PkceVerifier("v".into()),
        );
        assert!(url.starts_with("https://sandbox.orcid.org/oauth/authorize?"));
        assert!(url.contains("scope=%2Factivities%2Fupdate"));
        assert_eq!(code_from_input(" Ab12cd \n", "st1").unwrap(), "Ab12cd");
        assert_eq!(
            code_from_input("https://localhost/cb?code=Ab12cd&state=st1", "st1").unwrap(),
            "Ab12cd"
        );
        assert!(code_from_input("https://localhost/cb?code=Ab12cd&state=x", "st1").is_err());
        assert!(code_from_input("", "st1").is_err());
    }

    #[test]
    fn stored_token_requires_write_scope() {
        let mut t = vox_publisher::scholarly::orcid_oauth::OrcidToken {
            access_token: "sekret".into(),
            token_type: "bearer".into(),
            refresh_token: None,
            expires_in: None,
            scope: Some("/authenticate".into()),
            orcid: Some(ORCID.into()),
            name: None,
        };
        assert!(StoredToken::from_response(OrcidEnv::Sandbox, &t).is_err());
        t.scope = Some("/activities/update".into());
        let s = StoredToken::from_response(OrcidEnv::Sandbox, &t).unwrap();
        assert!(s.sandbox);
        assert!(!format!("{s:?}").contains("sekret"));
    }
}
