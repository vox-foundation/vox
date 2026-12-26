//! Publish one prepared manifest as a work on the authorizing user's ORCID record.
//!
//! Safety: sandbox unless [`OrcidEnv::Production`] is chosen, nothing is sent without `confirm`,
//! and a confirmed send is refused while [`refusal_reasons`] is non-empty.

use serde_json::{Value, json};

use super::ScholarlySubmissionReceipt;
use super::error::ScholarlyError;
use super::orcid_oauth::{AuthorizationRequest, OrcidToken, PkceVerifier};
use super::orcid_works::{
    OrcidContributor, OrcidEndpoints, OrcidEnv, OrcidExternalId, OrcidWork, OrcidWorksClient,
};
use crate::publication::PublicationManifest;
use crate::publication_preflight::PreflightReport;
use crate::publication_worthiness::WorthinessDecision;

/// Scope required to add or update works (Member API only).
pub const ORCID_SCOPE: &str = "/activities/update";

fn config(message: impl Into<String>) -> ScholarlyError {
    ScholarlyError::Config {
        message: message.into(),
    }
}

/// Ledger adapter name; sandbox and production put-codes never mix.
#[must_use]
pub fn adapter_name(env: OrcidEnv) -> &'static str {
    match env {
        OrcidEnv::Sandbox => "orcid_sandbox",
        OrcidEnv::Production => "orcid",
    }
}

/// What is persisted in Clavis after the authorization-code step.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct StoredToken {
    pub access_token: String,
    pub orcid: String,
    pub sandbox: bool,
}

impl std::fmt::Debug for StoredToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoredToken")
            .field("orcid", &self.orcid)
            .field("sandbox", &self.sandbox)
            .finish_non_exhaustive()
    }
}

impl StoredToken {
    /// Build from a token response; requires an iD and the write scope.
    pub fn from_response(env: OrcidEnv, token: &OrcidToken) -> Result<Self, ScholarlyError> {
        if !token
            .scope
            .as_deref()
            .is_some_and(|s| s.split_whitespace().any(|s| s == ORCID_SCOPE))
        {
            return Err(config(format!("ORCID did not grant {ORCID_SCOPE}")));
        }
        Ok(Self {
            access_token: token.access_token.clone(),
            orcid: token
                .orcid
                .clone()
                .ok_or_else(|| config("ORCID token response has no iD"))?,
            sandbox: env == OrcidEnv::Sandbox,
        })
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

/// URL the record owner opens to grant access.
#[must_use]
pub fn authorization_url(
    env: OrcidEnv,
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    verifier: &PkceVerifier,
) -> String {
    AuthorizationRequest {
        client_id: client_id.into(),
        redirect_uri: redirect_uri.into(),
        scope: ORCID_SCOPE.into(),
        state: state.into(),
        code_challenge: verifier.to_challenge(),
    }
    .authorization_url(&format!(
        "{}/oauth/authorize",
        OrcidEndpoints::from_env(env).oauth_base
    ))
}

/// Accept the bare code, or the whole redirected URL (then `state` must match).
pub fn code_from_input(input: &str, state: &str) -> Result<String, ScholarlyError> {
    let input = input.trim();
    let code = match input.split_once('?') {
        Some((_, query)) => {
            let param = |name: &str| {
                query
                    .split('#')
                    .next()
                    .unwrap_or_default()
                    .split('&')
                    .find_map(|kv| kv.strip_prefix(name)?.strip_prefix('='))
            };
            if param("state") != Some(state) {
                return Err(config(
                    "state mismatch in redirect URL; start --login again",
                ));
            }
            param("code").ok_or_else(|| config("redirect URL has no code"))?
        }
        None => input,
    };
    if code.is_empty() {
        return Err(config("no authorization code entered"));
    }
    Ok(code.to_string())
}

/// Operator choices that the manifest does not carry.
#[derive(Debug, Clone, Default)]
pub struct WorkOverrides {
    /// ORCID v3.0 work type; `preprint` when unset.
    pub work_type: Option<String>,
    pub doi: Option<String>,
    pub url: Option<String>,
    pub year: Option<u16>,
}

/// Map a manifest to an ORCID work. Needs a DOI or a URL (ORCID requires an external id).
pub fn work_from_manifest(
    manifest: &PublicationManifest,
    over: &WorkOverrides,
) -> Result<OrcidWork, ScholarlyError> {
    let meta: Value = manifest
        .metadata_json
        .as_deref()
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or(Value::Null);
    let sci = crate::publication_preflight::parse_scientific_from_metadata_json(
        manifest.metadata_json.as_deref(),
    )
    .map_err(config)?;
    let non_empty = |s: Option<&str>| {
        s.map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    let doi = non_empty(over.doi.as_deref()).or_else(|| non_empty(meta["doi"].as_str()));
    let url = non_empty(over.url.as_deref())
        .or_else(|| doi.as_ref().map(|d| format!("https://doi.org/{d}")))
        .or_else(|| {
            let repo = sci.as_ref()?.reproducibility.as_ref()?;
            non_empty(repo.code_repository_url.as_deref())
        })
        .or_else(|| {
            non_empty(manifest.source_ref.as_deref()).filter(|s| s.starts_with("https://"))
        });
    let external_id = match (&doi, &url) {
        (Some(d), _) => OrcidExternalId {
            id_type: "doi".into(),
            value: d.clone(),
        },
        (None, Some(u)) => OrcidExternalId {
            id_type: "uri".into(),
            value: u.clone(),
        },
        (None, None) => return Err(config("ORCID needs an identifier: pass --doi or --url")),
    };
    let mut names: Vec<String> = sci
        .map(|s| s.authors.into_iter().map(|a| a.name).collect())
        .unwrap_or_default();
    if names.is_empty() {
        names.push(manifest.author.clone());
    }
    Ok(OrcidWork {
        title: manifest.title.clone(),
        // ORCID caps short-description at 5000 characters.
        short_description: non_empty(manifest.abstract_text.as_deref())
            .map(|s| s.chars().take(5000).collect()),
        work_type: non_empty(over.work_type.as_deref()).unwrap_or_else(|| "preprint".into()),
        publication_year: over.year,
        publication_month: None,
        publication_day: None,
        external_ids: vec![external_id],
        url,
        contributors: names
            .into_iter()
            .map(|name| OrcidContributor {
                name,
                role: "author".into(),
            })
            .collect(),
    })
}

/// Why a live send must not happen. Missing evidence counts as failure.
#[must_use]
pub fn refusal_reasons(
    manifest: &PublicationManifest,
    report: &PreflightReport,
    dual_approved: bool,
) -> Vec<String> {
    let mut out: Vec<String> = report
        .findings
        .iter()
        .filter(|f| f.severity == crate::publication_preflight::PreflightSeverity::Error)
        .map(|f| format!("preflight {}: {}", f.code, f.message))
        .collect();
    if !report.ok && out.is_empty() {
        out.push("preflight failed".into());
    }
    if crate::scientia_prior_art::parse_novelty_bundle_from_metadata_json(
        manifest.metadata_json.as_deref(),
    )
    .is_none()
    {
        out.push("novelty: no prior-art bundle on the manifest".into());
    }
    match &report.worthiness {
        Some(w) if w.decision == WorthinessDecision::Publish => {}
        Some(w) => out.push(format!(
            "worthiness/Socrates: {} ({})",
            w.decision_label,
            w.reasons.join("; ")
        )),
        None => out.push("worthiness/Socrates: not evaluated".into()),
    }
    if !dual_approved {
        out.push("two distinct approvers for this digest are required".into());
    }
    out
}

/// The exact request a send would make. `orcid` is `None` before `--login`.
#[must_use]
pub fn preview(
    env: OrcidEnv,
    orcid: Option<&str>,
    work: &OrcidWork,
    prior_put_code: Option<&str>,
) -> Value {
    let base = OrcidEndpoints::from_env(env).api_base;
    let id = orcid.unwrap_or("{orcid-id}");
    let put_code = prior_put_code.and_then(|p| p.parse::<u64>().ok());
    let (method, path) = match put_code {
        Some(pc) => ("PUT", format!("/v3.0/{id}/work/{pc}")),
        None => ("POST", format!("/v3.0/{id}/work")),
    };
    json!({
        "method": method,
        "url": format!("{base}{path}"),
        "content_type": "application/vnd.orcid+json",
        "body": work.to_json(put_code),
    })
}

/// Create or update the work. Refuses before any request when `reasons` is non-empty or the
/// token belongs to the other environment.
pub async fn send(
    api_base: String,
    env: OrcidEnv,
    token: &StoredToken,
    work: &OrcidWork,
    prior_put_code: Option<&str>,
    reasons: &[String],
) -> Result<ScholarlySubmissionReceipt, ScholarlyError> {
    if !reasons.is_empty() {
        return Err(config(format!("refused:\n- {}", reasons.join("\n- "))));
    }
    if token.sandbox != (env == OrcidEnv::Sandbox) {
        return Err(config(
            "stored ORCID token is for the other environment; run --login again",
        ));
    }
    let client = OrcidWorksClient::new(api_base, token.access_token.clone())?;
    let mut receipt = client
        .upsert_receipt(&token.orcid, work, prior_put_code)
        .await?;
    receipt.adapter = adapter_name(env).into();
    Ok(receipt)
}
