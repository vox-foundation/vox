//! `vox db publication-orcid`: authorize, preview, and (with `--confirm-send`) publish an ORCID work.

use super::*;
use anyhow::{Context, Result};
use std::io::Write as _;
use vox_publisher::scholarly::orcid_oauth::{PkceVerifier, TokenExchangeRequest};
use vox_publisher::scholarly::orcid_publish::{self as orcid, StoredToken, WorkOverrides};
use vox_publisher::scholarly::orcid_works::{
    OrcidEndpoints, OrcidEnv, exchange_token, resolve_client_credentials,
};
use vox_secrets::SecretId;

fn env_for(production: bool) -> OrcidEnv {
    if production {
        OrcidEnv::Production
    } else {
        OrcidEnv::Sandbox
    }
}

fn secret(id: SecretId) -> Option<String> {
    vox_secrets::resolve_secret(id)
        .expose()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Three-legged OAuth, run by the record owner; the token is stored in Clavis, never printed.
pub async fn publication_orcid_login(redirect_uri: &str, production: bool) -> Result<()> {
    let env = env_for(production);
    let (client_id, client_secret) = resolve_client_credentials()
        .context("set VOX_ORCID_CLIENT_ID and VOX_ORCID_CLIENT_SECRET (`vox secrets set`)")?;
    let state = uuid::Uuid::new_v4().simple().to_string();
    let verifier = PkceVerifier(format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    ));
    println!(
        "Open this URL, grant access, then paste the address you are redirected to (or its code):\n\n{}\n",
        orcid::authorization_url(env, &client_id, redirect_uri, &state, &verifier)
    );
    print!("> ");
    std::io::stdout().flush()?;
    let mut input = String::new();
    std::io::stdin().read_line(&mut input)?;
    let code = orcid::code_from_input(&input, &state)?;
    let token = exchange_token(
        &OrcidEndpoints::from_env(env).oauth_base,
        &TokenExchangeRequest {
            client_id,
            client_secret,
            code,
            redirect_uri: redirect_uri.to_string(),
            code_verifier: verifier,
        },
    )
    .await?;
    let stored = StoredToken::from_response(env, &token)?;
    vox_secrets::store_secret(
        SecretId::VoxOrcidToken,
        &serde_json::to_string(&stored)?,
        None,
    )?;
    println!(
        "Stored the {} token for ORCID iD {}.",
        if production { "production" } else { "sandbox" },
        stored.orcid
    );
    Ok(())
}

/// Print the exact request; send it only with `confirm_send` and a clean set of checks.
pub async fn publication_orcid(
    publication_id: &str,
    over: WorkOverrides,
    production: bool,
    confirm_send: bool,
) -> Result<()> {
    let env = env_for(production);
    let db = vox_db::VoxDb::connect_default().await?;
    let Some(row) = db.get_publication_manifest(publication_id).await? else {
        anyhow::bail!("publication not found: {publication_id}");
    };
    let manifest = publication_manifest_from_row(&row);
    let report = publication_preflight_report_for_row(
        &db,
        &row,
        &manifest,
        vox_publisher::publication_preflight::PreflightProfile::Default,
        true,
    )
    .await?;
    let dual = db
        .has_dual_publication_approval_for_digest(publication_id, &row.content_sha3_256)
        .await?;
    let reasons = orcid::refusal_reasons(&manifest, &report, dual);
    let work = orcid::work_from_manifest(&manifest, &over)?;
    let token: Option<StoredToken> = secret(SecretId::VoxOrcidToken)
        // Not `?` on the parse error: it could echo the secret.
        .and_then(|s| serde_json::from_str::<StoredToken>(&s).ok())
        .filter(|t| t.sandbox != production);
    let prior = match &token {
        Some(t) => db
            .list_scholarly_submissions(publication_id)
            .await?
            .into_iter()
            .find(|s| {
                s.adapter == orcid::adapter_name(env)
                    && s.metadata_json
                        .as_deref()
                        .and_then(|m| serde_json::from_str::<serde_json::Value>(m).ok())
                        .is_some_and(|m| m["orcid"] == t.orcid.as_str())
            })
            .map(|s| s.external_submission_id),
        None => None,
    };

    if !confirm_send {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "dry_run": true,
                "request": orcid::preview(
                    env,
                    token.as_ref().map(|t| t.orcid.as_str()),
                    &work,
                    prior.as_deref(),
                ),
                "would_be_refused_because": reasons,
            }))?
        );
        return Ok(());
    }

    let token =
        token.context("no ORCID token for this environment; run `publication-orcid --login`")?;
    let receipt = orcid::send(
        OrcidEndpoints::from_env(env).api_base,
        env,
        &token,
        &work,
        prior.as_deref(),
        &reasons,
    )
    .await?;
    // Print before the DB write so a put-code is never lost.
    println!("{}", serde_json::to_string_pretty(&receipt)?);
    db.upsert_scholarly_submission(
        publication_id,
        &row.content_sha3_256,
        &receipt.adapter,
        &receipt.external_submission_id,
        &receipt.status,
        None,
        receipt.metadata_json.as_deref(),
    )
    .await?;
    Ok(())
}
