//! Optional telemetry upload queue (`vox telemetry …`). See ADR 023 and
//! `docs/src/architecture/telemetry-remote-sink-spec.md`.

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Subcommand;
use vox_telemetry::config::{ConsentState, is_remote_allowed, remote_consent, set_remote_consent};

/// Actions for `vox telemetry consent`.
#[derive(Subcommand, Clone)]
pub enum ConsentAction {
    /// Opt in to remote telemetry upload (persists to ~/.config/vox/remote-consent).
    Grant,
    /// Opt out of remote telemetry upload (persists to ~/.config/vox/remote-consent).
    Deny,
    /// Show current consent state and whether remote upload is allowed.
    Status,
}

/// Actions for `vox telemetry account` (`TELEM-02`, `TELEM-03`).
#[derive(Subcommand, Clone)]
pub enum AccountTelemetryAction {
    /// Show the active account's telemetry attribution opt-in status and pseudonymous ID.
    Status,
    /// Opt the active account in to pseudonymous attribution (`tsub_<32hex>`).
    OptIn,
    /// Opt the active account out of attribution and purge its pending telemetry spool.
    OptOut,
    /// Rotate the active account's pseudonymous ID and purge its pending telemetry spool.
    RotateId,
}

/// Actions for `vox telemetry intelligence` (`INTEL-03`).
#[derive(Subcommand, Clone)]
pub enum IntelligenceAction {
    /// Show cached CommunityIntelligenceBundleV1 status, Ed25519 signature health, and opt-out state.
    Status,
    /// Verify cached bundle or report offline fallback readiness (non-blocking).
    Sync,
    /// Print the cached CommunityIntelligenceBundleV1 JSON (or schema summary if no cache file exists).
    Inspect,
}

use crate::telemetry_spool;
fn resolve_spool(spool: Option<PathBuf>) -> PathBuf {
    spool.unwrap_or_else(telemetry_spool::spool_root)
}

/// Subcommands for `vox telemetry`.
#[derive(Subcommand)]
pub enum TelemetryCmd {
    /// Print the effective telemetry configuration and recorder health.
    ///
    /// Shows: master switch state, per-category flags, recorder registration,
    /// spool path, and remote consent state. Exit 0 if telemetry is active;
    /// exit 1 if master switch is off.
    Doctor,
    /// Manage remote telemetry upload consent.
    Consent {
        #[command(subcommand)]
        action: ConsentAction,
    },
    /// Show spool path, pending count, and whether upload URL/token resolve (redacted).
    Status {
        /// Override spool root (default: cwd `.vox/telemetry-upload-queue` or `VOX_TELEMETRY_SPOOL_DIR`).
        #[arg(long)]
        spool: Option<PathBuf>,
    },
    /// Print pending payloads as JSON Lines to stdout (does not dequeue).
    Export {
        #[arg(long)]
        spool: Option<PathBuf>,
        /// Write JSONL to this file instead of stdout.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Render the exact redacted OTLP/HTTP JSON batch or tabular summary that would be uploaded (offline, no network).
    Preview {
        #[arg(long)]
        spool: Option<PathBuf>,
        /// Maximum number of pending files to include in the preview batch.
        #[arg(long, default_value_t = 50)]
        limit: usize,
        /// Output format: `table` or `json`.
        #[arg(long, default_value = "json")]
        format: String,
    },
    /// Append one JSON object file to the pending queue.
    Enqueue {
        #[arg(long)]
        spool: Option<PathBuf>,
        /// Path to a JSON file (single object).
        #[arg(long)]
        json: PathBuf,
    },
    /// POST each pending JSON to the configured ingest URL; delete file on HTTP 2xx.
    Upload {
        #[arg(long)]
        spool: Option<PathBuf>,
        /// Log actions only; no network or deletes.
        #[arg(long)]
        dry_run: bool,
        /// Override ingest URL (defaults to compiled-in public endpoints).
        #[arg(long)]
        url: Option<String>,
        /// Quiet background drain mode (zero Clavis/Keychain prompts, exits 0 on transient errors).
        #[arg(long)]
        background_quiet: bool,
    },
    /// Inspect or verify the Ed25519-signed CommunityIntelligenceBundleV1 cache (`INTEL-03`).
    Intelligence {
        #[command(subcommand)]
        action: IntelligenceAction,
    },
    /// Manage per-account pseudonymous telemetry attribution (`TELEM-02`, `TELEM-03`).
    Account {
        #[command(subcommand)]
        action: AccountTelemetryAction,
    },
}

pub async fn run(cmd: TelemetryCmd) -> Result<()> {
    match cmd {
        TelemetryCmd::Doctor => {
            let cfg = vox_telemetry::TelemetryConfig::from_env();
            let recorder_active = vox_telemetry::global_recorder().is_some();
            let master = vox_telemetry::is_master_enabled();
            let org_disabled = vox_telemetry::org_policy_disabled();
            let consent = remote_consent();
            let remote_ok = is_remote_allowed();

            println!("vox telemetry doctor");
            println!("─────────────────────────────────────");
            println!("org_policy_disabled:   {org_disabled}");
            println!("master_enabled:        {master}");
            println!("enabled:               {}", cfg.enabled);
            println!("remote_upload:         {}", cfg.remote_upload);
            println!("debug_to_stderr:       {}", cfg.debug_to_stderr);
            println!("─────────────────────────────────────");
            println!("categories:");
            println!("  research_metrics:    {}", cfg.research_metrics);
            println!("  model_calls:         {}", cfg.model_calls);
            println!("  agent_orchestration: {}", cfg.agent_orchestration);
            println!("  build:               {}", cfg.build);
            println!("  errors:              {}", cfg.errors);
            println!("─────────────────────────────────────");
            println!("recorder_registered:   {recorder_active}");
            println!(
                "remote_consent:        {}",
                match consent {
                    ConsentState::Granted => "granted",
                    ConsentState::Denied => "denied",
                    ConsentState::Unset => "unset (run `vox telemetry consent grant` to opt in)",
                }
            );
            println!("remote_upload_allowed: {remote_ok}");

            let spool_root = telemetry_spool::spool_root();
            println!("spool_root:            {}", spool_root.display());

            println!("─────────────────────────────────────");
            if !master {
                println!("STATUS: DISABLED  (VOX_TELEMETRY=off or equivalent)");
                std::process::exit(1);
            } else if !recorder_active {
                println!("STATUS: WARNING   (no recorder registered — events are no-ops)");
            } else if cfg.debug_to_stderr {
                println!("STATUS: DEBUG     (VOX_TELEMETRY=debug — events printed to stderr)");
            } else {
                println!("STATUS: OK");
            }
        }
        TelemetryCmd::Consent { action } => match action {
            ConsentAction::Grant => {
                set_remote_consent(ConsentState::Granted);
                println!("Remote telemetry upload: ENABLED");
                println!(
                    "Events will be uploaded to the Vox analytics endpoint on the next `vox telemetry upload` run."
                );
                println!("To opt out at any time: vox telemetry consent deny");
            }
            ConsentAction::Deny => {
                set_remote_consent(ConsentState::Denied);
                let shared = telemetry_spool::spool_root();
                let legacy = telemetry_spool::legacy_workspace_spool_root();
                let mut purged = telemetry_spool::purge_all_user_and_workspace_spools(&[
                    shared.clone(),
                    legacy.clone(),
                ]);
                if let Ok(mgr) =
                    vox_account::AccountManager::<vox_account::ClavisSessionStore>::open_default()
                {
                    purged += mgr
                        .purge_all_accounts_telemetry_spools(Some(&shared))
                        .unwrap_or(0);
                    if legacy != shared {
                        purged += mgr
                            .purge_all_accounts_telemetry_spools(Some(&legacy))
                            .unwrap_or(0);
                    }
                }
                println!("Remote telemetry upload: DISABLED");
                println!(
                    "Purged {purged} telemetry payload(s)/marker(s) across pending, quarantine, and legacy spools."
                );
                println!("To opt in at any time: vox telemetry consent grant");
            }
            ConsentAction::Status => {
                let consent = remote_consent();
                let allowed = is_remote_allowed();
                println!(
                    "consent: {}",
                    match consent {
                        ConsentState::Granted => "granted",
                        ConsentState::Denied => "denied",
                        ConsentState::Unset => "unset",
                    }
                );
                println!("remote_upload_allowed: {allowed}");
                if matches!(consent, ConsentState::Unset) {
                    println!("Hint: run `vox telemetry consent grant` to enable remote upload,");
                    println!("       or  `vox telemetry consent deny` to opt out permanently.");
                }
            }
        },
        TelemetryCmd::Status { spool } => {
            let root = resolve_spool(spool);
            let pending_n = telemetry_spool::pending_count(&root);
            let url_r = vox_secrets::resolve_secret(vox_secrets::SecretId::VoxTelemetryUploadUrl);
            let tok_r = vox_secrets::resolve_secret(vox_secrets::SecretId::VoxTelemetryUploadToken);
            println!("spool_root: {}", root.display());
            println!("pending_files: {pending_n}");
            println!(
                "upload_url: {} ({})",
                url_r.redacted(),
                if url_r.is_present() {
                    "resolved"
                } else {
                    "missing"
                }
            );
            println!(
                "upload_token: {} ({})",
                tok_r.redacted(),
                if tok_r.is_present() {
                    "resolved"
                } else {
                    "missing"
                }
            );
        }
        TelemetryCmd::Export { spool, out } => {
            let root = resolve_spool(spool);
            let n = if let Some(p) = out {
                let mut f =
                    fs::File::create(&p).with_context(|| format!("create {}", p.display()))?;
                telemetry_spool::export_jsonl(&root, &mut f)?
            } else {
                let mut stdout = std::io::stdout().lock();
                telemetry_spool::export_jsonl(&root, &mut stdout)?
            };
            eprintln!("exported {n} record(s)");
        }
        TelemetryCmd::Preview {
            spool,
            limit,
            format,
        } => {
            let root = resolve_spool(spool);
            let account_subject_id =
                vox_account::AccountManager::<vox_account::ClavisSessionStore>::open_default()
                    .ok()
                    .and_then(|mgr| mgr.active_telemetry_subject_id(None));
            if format.eq_ignore_ascii_case("table") {
                let paths = telemetry_spool::list_pending(&root)?;
                println!("spool_root:         {}", root.display());
                println!(
                    "account_subject_id: {}",
                    account_subject_id
                        .as_deref()
                        .unwrap_or("(none — opted out)")
                );
                println!("pending_total:      {}", paths.len());
                println!("showing:            {}", paths.len().min(limit));
                for p in paths.into_iter().take(limit) {
                    let val = telemetry_spool::read_payload(&p)?;
                    println!(
                        "{}  {}",
                        p.file_name().and_then(|s| s.to_str()).unwrap_or("unknown"),
                        serde_json::to_string(&val).unwrap_or_default()
                    );
                }
            } else {
                let mut stdout = std::io::stdout().lock();
                let n = telemetry_spool::preview_pending_with_account(
                    &root,
                    limit,
                    account_subject_id.as_deref(),
                    &mut stdout,
                )?;
                eprintln!("previewed {n} record(s) (no network calls made; spool unchanged)");
            }
        }
        TelemetryCmd::Enqueue { spool, json } => {
            let root = resolve_spool(spool);
            let raw =
                fs::read_to_string(&json).with_context(|| format!("read {}", json.display()))?;
            let value: serde_json::Value =
                serde_json::from_str(&raw).context("parse --json file as JSON")?;
            let path = telemetry_spool::enqueue(&root, &value)?;
            println!("{}", path.display());
        }
        TelemetryCmd::Upload {
            spool,
            dry_run,
            url,
            background_quiet,
        } => {
            if background_quiet && !vox_telemetry::config::is_remote_upload_active() {
                return Ok(());
            }
            let custom_spool = spool.is_some();
            let shared_root = resolve_spool(spool);
            let endpoints: Vec<String> = if let Some(u) = url.filter(|s| !s.trim().is_empty()) {
                vec![u]
            } else if background_quiet {
                // Zero Clavis/Keychain prompts during opportunistic background CLI drains.
                if let Ok(env_u) = std::env::var("VOX_TELEMETRY_UPLOAD_URL")
                    && !env_u.trim().is_empty()
                {
                    vec![env_u.trim().to_string()]
                } else {
                    vec![
                        "https://telemetry.voxlang.org/v1/logs".to_string(),
                        "https://vox-telemetry.178-156-212-19.sslip.io/v1/logs".to_string(),
                    ]
                }
            } else {
                let r = vox_secrets::resolve_secret(vox_secrets::SecretId::VoxTelemetryUploadUrl);
                if let Some(u) = r.expose().filter(|s| !s.trim().is_empty()) {
                    vec![u.to_string()]
                } else {
                    vec![
                        "https://telemetry.voxlang.org/v1/logs".to_string(),
                        "https://vox-telemetry.178-156-212-19.sslip.io/v1/logs".to_string(),
                    ]
                }
            };
            let bearer = if background_quiet {
                std::env::var("VOX_OPS_INGEST_TOKEN")
                    .or_else(|_| std::env::var("VOX_TELEMETRY_UPLOAD_TOKEN"))
                    .ok()
                    .filter(|s| !s.trim().is_empty())
            } else {
                vox_secrets::resolve_secret(vox_secrets::SecretId::VoxTelemetryUploadToken)
                    .expose()
                    .map(str::to_owned)
            };
            let mgr = if background_quiet {
                None
            } else {
                vox_account::AccountManager::<vox_account::ClavisSessionStore>::open_default().ok()
            };
            let account_subject_id = mgr
                .as_ref()
                .and_then(|m| m.active_telemetry_subject_id(None));
            let mut ok = 0usize;
            let mut fail = 0usize;
            let mut any_endpoint_succeeded = false;
            for ep in &endpoints {
                let mut ep_ok = 0usize;
                let mut ep_fail = 0usize;
                if !custom_spool
                    && let Some(ref m) = mgr
                    && let Ok(active) = m.active_account()
                    && let Ok(acc_spool) = m.account_telemetry_spool_dir(active.id.as_str())
                    && acc_spool != shared_root
                {
                    match telemetry_spool::upload_pending_with_account(
                        &acc_spool,
                        ep.trim(),
                        bearer.as_deref(),
                        account_subject_id.as_deref(),
                        dry_run,
                    )
                    .await
                    {
                        Ok((a_ok, a_fail)) => {
                            ep_ok += a_ok;
                            ep_fail += a_fail;
                        }
                        Err(_) => {
                            ep_fail += 1;
                        }
                    }
                }
                match telemetry_spool::upload_pending_with_account(
                    &shared_root,
                    ep.trim(),
                    bearer.as_deref(),
                    account_subject_id.as_deref(),
                    dry_run,
                )
                .await
                {
                    Ok((s_ok, s_fail)) => {
                        ep_ok += s_ok;
                        ep_fail += s_fail;
                        ok += ep_ok;
                        fail = ep_fail;
                        any_endpoint_succeeded = true;
                        break;
                    }
                    Err(e) => {
                        if !background_quiet {
                            tracing::debug!(endpoint = %ep, error = %e, "telemetry endpoint attempt failed");
                        }
                        ep_fail += 1;
                        fail = ep_fail;
                    }
                }
            }
            if background_quiet {
                return Ok(());
            }
            if !any_endpoint_succeeded || fail > 0 {
                anyhow::bail!("upload: {ok} ok, {fail} failed (see logs)");
            }
            eprintln!("upload: {ok} file(s) processed successfully");
        }
        TelemetryCmd::Intelligence { action } => {
            use vox_orchestrator::models::intelligence_bundle::{
                default_bundle_cache_path, is_community_intelligence_enabled,
                load_cached_bundle_if_valid, sync_community_intelligence_from_remote,
            };
            let enabled = is_community_intelligence_enabled();
            let cache_path = default_bundle_cache_path();
            match action {
                IntelligenceAction::Status => {
                    println!("community_intelligence_enabled: {enabled}");
                    println!("cache_path:                     {}", cache_path.display());
                    if let Some(bundle) = load_cached_bundle_if_valid(Some(&cache_path)) {
                        println!("bundle_status:                  VERIFIED (Ed25519 + k>=20)");
                        println!("bundle_version:                 {}", bundle.bundle_version);
                        println!("bundle_scope:                   {:?}", bundle.bundle_scope);
                        println!(
                            "signer_public_key_hex:          {}",
                            bundle.signer_public_key_hex
                        );
                        println!(
                            "model_routing_priors_count:     {}",
                            bundle.model_routing_priors.len()
                        );
                    } else {
                        println!(
                            "bundle_status:                  OFFLINE_FALLBACK (static local priors active)"
                        );
                    }
                }
                IntelligenceAction::Sync => {
                    println!("community_intelligence_enabled: {enabled}");
                    println!("cache_path:                     {}", cache_path.display());
                    let synced =
                        sync_community_intelligence_from_remote(None, Some(&cache_path)).await?;
                    if let Some(bundle) = synced {
                        println!("bundle_status:                  SYNCED & VERIFIED");
                        println!("bundle_version:                 {}", bundle.bundle_version);
                        println!("bundle_scope:                   {:?}", bundle.bundle_scope);
                        println!(
                            "signer_public_key_hex:          {}",
                            bundle.signer_public_key_hex
                        );
                        println!(
                            "model_routing_priors_count:     {}",
                            bundle.model_routing_priors.len()
                        );
                        println!(
                            "model_bench_spoke_priors_count: {}",
                            bundle.model_bench_spoke_priors.len()
                        );
                        println!(
                            "error_surface_priors_count:     {}",
                            bundle.error_surface_priors.len()
                        );
                        println!(
                            "default_decision_priors_count:  {}",
                            bundle.default_decision_priors.len()
                        );
                        println!(
                            "prompt_profile_priors_count:    {}",
                            bundle.prompt_profile_priors.len()
                        );
                        println!(
                            "skill_reliability_priors_count: {}",
                            bundle.skill_reliability_priors.len()
                        );
                        println!(
                            "training_throughput_count:      {}",
                            bundle.training_throughput_priors.len()
                        );
                        println!(
                            "domain_misguidance_count:       {}",
                            bundle.domain_misguidance_hotspots.len()
                        );
                    } else if let Some(bundle) = load_cached_bundle_if_valid(Some(&cache_path)) {
                        println!("bundle_status:                  CACHED (no remote sync)");
                        println!("bundle_version:                 {}", bundle.bundle_version);
                        println!("bundle_scope:                   {:?}", bundle.bundle_scope);
                        println!(
                            "signer_public_key_hex:          {}",
                            bundle.signer_public_key_hex
                        );
                        println!(
                            "model_routing_priors_count:     {}",
                            bundle.model_routing_priors.len()
                        );
                    } else {
                        println!(
                            "bundle_status:                  OFFLINE_FALLBACK (static local priors active)"
                        );
                    }
                }
                IntelligenceAction::Inspect => {
                    if let Some(bundle) = load_cached_bundle_if_valid(Some(&cache_path)) {
                        println!("{}", serde_json::to_string_pretty(&bundle)?);
                    } else {
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&serde_json::json!({
                                "status": "offline_fallback",
                                "enabled": enabled,
                                "cache_path": cache_path,
                                "k_anonymity_floor": 20,
                                "min_events_floor": 50,
                                "laplace_epsilon": 1.0,
                            }))?
                        );
                    }
                }
            }
        }
        TelemetryCmd::Account { action } => {
            let mgr =
                vox_account::AccountManager::<vox_account::ClavisSessionStore>::open_default()
                    .context("open account manager")?;
            let active = mgr.active_account().context("resolve active account")?;
            let shared_spool = telemetry_spool::spool_root();
            match action {
                AccountTelemetryAction::Status => {
                    println!("account_id:                   {}", active.id);
                    println!("display_name:                 {}", active.display_name);
                    println!(
                        "telemetry_attribution_enabled: {}",
                        active.telemetry_attribution_enabled
                    );
                    println!(
                        "telemetry_subject_id:         {}",
                        active.telemetry_subject_id.as_deref().unwrap_or("(unset)")
                    );
                }
                AccountTelemetryAction::OptIn => {
                    let (updated, _) = mgr
                        .set_account_telemetry_opt_in(active.id.as_str(), true, Some(&shared_spool))
                        .context("opt in account telemetry")?;
                    println!(
                        "Opted in account {} with pseudonymous subject {}",
                        updated.id,
                        updated.telemetry_subject_id.unwrap_or_default()
                    );
                }
                AccountTelemetryAction::OptOut => {
                    let (updated, purged) = mgr
                        .set_account_telemetry_opt_in(
                            active.id.as_str(),
                            false,
                            Some(&shared_spool),
                        )
                        .context("opt out account telemetry")?;
                    println!(
                        "Opted out account {}; purged {purged} pending spool payload(s)",
                        updated.id
                    );
                }
                AccountTelemetryAction::RotateId => {
                    let (updated, purged) = mgr
                        .rotate_account_telemetry_id(active.id.as_str(), Some(&shared_spool))
                        .context("rotate account telemetry ID")?;
                    println!(
                        "Rotated account {} pseudonymous subject to {}; purged {purged} pending spool payload(s)",
                        updated.id,
                        updated.telemetry_subject_id.unwrap_or_default()
                    );
                }
            }
        }
    }
    Ok(())
}
