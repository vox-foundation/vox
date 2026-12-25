//! ORCID v3.0 Works write client: token exchange, create (POST) and update (PUT).
//!
//! Defaults to the ORCID **sandbox**; production is an explicit opt-in
//! ([`OrcidEnv::Production`]). The put-code is the idempotency handle: callers persist it as the
//! receipt's `external_submission_id` (adapter `orcid`, the external-job ledger) and pass it back
//! on the next publish so the work is updated instead of duplicated.

use serde_json::{Value, json};

use super::ScholarlySubmissionReceipt;
use super::error::{ScholarlyError, classify_scholarly_http};
use super::orcid_oauth::{OrcidToken, TokenExchangeRequest};

/// Which ORCID deployment to talk to. Sandbox unless production is chosen explicitly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OrcidEnv {
    #[default]
    Sandbox,
    Production,
}

/// API (`/v3.0/...`) and OAuth (`/oauth/token`) base URLs.
#[derive(Debug, Clone)]
pub struct OrcidEndpoints {
    pub api_base: String,
    pub oauth_base: String,
}

impl OrcidEndpoints {
    #[must_use]
    pub fn from_env(env: OrcidEnv) -> Self {
        match env {
            OrcidEnv::Sandbox => Self {
                api_base: "https://api.sandbox.orcid.org".into(),
                oauth_base: "https://sandbox.orcid.org".into(),
            },
            OrcidEnv::Production => Self {
                api_base: "https://api.orcid.org".into(),
                oauth_base: "https://orcid.org".into(),
            },
        }
    }
}

/// Resolve the ORCID client id/secret via Clavis.
pub fn resolve_client_credentials() -> Result<(String, String), ScholarlyError> {
    let get = |id: vox_secrets::SecretId, what: &str| {
        vox_secrets::resolve_secret(id)
            .expose()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ScholarlyError::Config {
                message: format!("ORCID {what} is not configured"),
            })
    };
    Ok((
        get(vox_secrets::SecretId::VoxOrcidClientId, "client id")?,
        get(vox_secrets::SecretId::VoxOrcidClientSecret, "client secret")?,
    ))
}

#[derive(Debug, Clone)]
pub struct OrcidExternalId {
    /// e.g. `doi`, `uri`.
    pub id_type: String,
    pub value: String,
}

#[derive(Debug, Clone)]
pub struct OrcidContributor {
    pub name: String,
    /// e.g. `author`.
    pub role: String,
}

/// Typed subset of the ORCID v3.0 work record.
#[derive(Debug, Clone)]
pub struct OrcidWork {
    pub title: String,
    pub short_description: Option<String>,
    /// ORCID v3.0 work type, e.g. `journal-article`, `preprint`, `data-set`.
    pub work_type: String,
    pub publication_year: Option<u16>,
    pub publication_month: Option<u8>,
    pub publication_day: Option<u8>,
    pub external_ids: Vec<OrcidExternalId>,
    pub url: Option<String>,
    pub contributors: Vec<OrcidContributor>,
}

impl OrcidWork {
    pub(super) fn to_json(&self, put_code: Option<u64>) -> Value {
        let val = |s: String| json!({ "value": s });
        let mut w = json!({
            "title": { "title": val(self.title.clone()) },
            "type": self.work_type,
            "external-ids": { "external-id": self.external_ids.iter().map(|e| json!({
                "external-id-type": e.id_type,
                "external-id-value": e.value,
                "external-id-relationship": "self",
            })).collect::<Vec<_>>() },
            "contributors": { "contributor": self.contributors.iter().map(|c| json!({
                "credit-name": val(c.name.clone()),
                "contributor-attributes": { "contributor-role": c.role },
            })).collect::<Vec<_>>() },
        });
        if let Some(y) = self.publication_year {
            let mut date = json!({ "year": val(y.to_string()) });
            if let Some(m) = self.publication_month {
                date["month"] = val(format!("{m:02}"));
                if let Some(d) = self.publication_day {
                    date["day"] = val(format!("{d:02}"));
                }
            }
            w["publication-date"] = date;
        }
        if let Some(d) = &self.short_description {
            w["short-description"] = json!(d);
        }
        if let Some(u) = &self.url {
            w["url"] = val(u.clone());
        }
        if let Some(pc) = put_code {
            w["put-code"] = json!(pc);
        }
        w
    }
}

/// ORCID rejects plain `application/json` on writes.
const ORCID_JSON: &str = "application/vnd.orcid+json";

fn http() -> Result<reqwest::Client, ScholarlyError> {
    vox_http_client::client_builder()
        .user_agent("vox-publisher/orcid")
        .build()
        .map_err(|e| ScholarlyError::Config {
            message: format!("http client: {e}"),
        })
}

/// Exchange an authorization code for a token (`POST {oauth_base}/oauth/token`).
pub async fn exchange_token(
    oauth_base: &str,
    req: &TokenExchangeRequest,
) -> Result<OrcidToken, ScholarlyError> {
    let resp = http()?
        .post(format!("{}/oauth/token", oauth_base.trim_end_matches('/')))
        .header("Accept", "application/json")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(req.to_form_body())
        .send()
        .await?;
    let status = resp.status().as_u16();
    let text = resp.text().await.unwrap_or_default();
    if !(200..300).contains(&status) {
        return Err(classify_scholarly_http(status, &text));
    }
    serde_json::from_str(&text).map_err(|e| ScholarlyError::Fatal {
        code: "orcid_token_parse".into(),
        message: format!("invalid ORCID token JSON: {e}"),
    })
}

#[derive(Clone)]
pub struct OrcidWorksClient {
    api_base: String,
    token: String,
    http: reqwest::Client,
}

impl std::fmt::Debug for OrcidWorksClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OrcidWorksClient")
            .field("api_base", &self.api_base)
            .field("token", &"<redacted>")
            .finish()
    }
}

/// Reject anything but `dddd-dddd-dddd-dddX`; the iD is interpolated into the URL path.
fn check_orcid_id(orcid: &str) -> Result<(), ScholarlyError> {
    let ok = orcid.len() == 19
        && orcid.bytes().enumerate().all(|(i, b)| match i {
            4 | 9 | 14 => b == b'-',
            18 => b.is_ascii_digit() || b == b'X',
            _ => b.is_ascii_digit(),
        });
    if ok {
        Ok(())
    } else {
        Err(ScholarlyError::Config {
            message: format!("invalid ORCID iD {orcid:?}"),
        })
    }
}

impl OrcidWorksClient {
    pub fn new(api_base: String, token: String) -> Result<Self, ScholarlyError> {
        let token = token.trim().to_string();
        if token.is_empty() {
            return Err(ScholarlyError::Config {
                message: "ORCID access token is empty".into(),
            });
        }
        Ok(Self {
            api_base: api_base.trim_end_matches('/').to_string(),
            token,
            http: http()?,
        })
    }

    /// Create the work, or update it when `existing_put_code` is known. Returns the put-code.
    pub async fn upsert_work(
        &self,
        orcid: &str,
        work: &OrcidWork,
        existing_put_code: Option<&str>,
    ) -> Result<String, ScholarlyError> {
        match existing_put_code.map(str::trim).filter(|s| !s.is_empty()) {
            Some(pc) => self.update_work(orcid, pc, work).await,
            None => self.create_work(orcid, work).await,
        }
    }

    /// `POST /v3.0/{orcid}/work`; the put-code comes from the `Location` header.
    pub async fn create_work(
        &self,
        orcid: &str,
        work: &OrcidWork,
    ) -> Result<String, ScholarlyError> {
        check_orcid_id(orcid)?;
        let resp = self
            .http
            .post(format!("{}/v3.0/{orcid}/work", self.api_base))
            .bearer_auth(&self.token)
            .header(reqwest::header::CONTENT_TYPE, ORCID_JSON)
            .body(work.to_json(None).to_string())
            .send()
            .await?;
        let status = resp.status().as_u16();
        let loc = resp
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let text = resp.text().await.unwrap_or_default();
        if !(200..300).contains(&status) {
            return Err(classify_scholarly_http(status, &text));
        }
        loc.as_deref()
            .and_then(|l| l.trim_end_matches('/').rsplit('/').next())
            .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            .map(str::to_string)
            .ok_or_else(|| ScholarlyError::Fatal {
                code: "orcid_missing_put_code".into(),
                message: format!(
                    "ORCID create returned HTTP {status} without a usable Location header"
                ),
            })
    }

    /// `PUT /v3.0/{orcid}/work/{put-code}` with the put-code repeated in the body.
    pub async fn update_work(
        &self,
        orcid: &str,
        put_code: &str,
        work: &OrcidWork,
    ) -> Result<String, ScholarlyError> {
        check_orcid_id(orcid)?;
        let pc: u64 = put_code.parse().map_err(|_| ScholarlyError::Config {
            message: format!("ORCID put-code must be numeric, got {put_code:?}"),
        })?;
        let resp = self
            .http
            .put(format!("{}/v3.0/{orcid}/work/{pc}", self.api_base))
            .bearer_auth(&self.token)
            .header(reqwest::header::CONTENT_TYPE, ORCID_JSON)
            .body(work.to_json(Some(pc)).to_string())
            .send()
            .await?;
        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        if !(200..300).contains(&status) {
            return Err(classify_scholarly_http(status, &text));
        }
        Ok(pc.to_string())
    }

    /// [`Self::upsert_work`] as a receipt; `external_submission_id` is the put-code, which the
    /// external-job ledger persists so the next call can pass it back.
    pub async fn upsert_receipt(
        &self,
        orcid: &str,
        work: &OrcidWork,
        existing_put_code: Option<&str>,
    ) -> Result<ScholarlySubmissionReceipt, ScholarlyError> {
        let pc = self.upsert_work(orcid, work, existing_put_code).await?;
        Ok(ScholarlySubmissionReceipt {
            adapter: "orcid".into(),
            external_submission_id: pc.clone(),
            status: if existing_put_code.is_some_and(|s| !s.trim().is_empty()) {
                "updated"
            } else {
                "created"
            }
            .into(),
            response_fingerprint: None,
            metadata_json: Some(json!({ "orcid": orcid, "put_code": pc }).to_string()),
        })
    }
}
