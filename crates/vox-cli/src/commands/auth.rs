use anyhow::{Context, Result};
use clap::Subcommand;
use serde_json::{Value, json};
use std::io::{self, Write};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use vox_account::{
    AccountError, AccountManager, AccountRecord, AuthProviderKind, ClavisSessionStore,
    EmailRelayProvider, GitHubOAuthProvider, GoogleOAuthProvider, NewAccountParams,
    SessionSecretStore, SessionStatus, VoxAuthProvider, available_auth_providers_with,
    open_browser,
};
use vox_identity::storage::{load_identity, save_identity};
use vox_identity::{NodeIdentity, TrustedNodeRegistry};

#[derive(Subcommand, Debug)]
pub enum AuthCmd {
    /// Sign in or create/activate a Vox account profile (local offline, google, github, email).
    Login {
        /// Provider: local (default offline), google, github, or email.
        #[arg(long)]
        provider: Option<String>,
        /// Display name for a newly created local profile.
        #[arg(long)]
        name: Option<String>,
        /// Short handle (used with `vox auth switch <handle>`).
        #[arg(long)]
        handle: Option<String>,
        /// Optional email metadata for the profile.
        #[arg(long)]
        email: Option<String>,
        /// Do not launch a system browser (uses device/code flow when remote providers are enabled).
        #[arg(long)]
        no_browser: bool,
        /// One-time code for email relay sign-in (`--provider email`).
        #[arg(long)]
        code: Option<String>,
        /// Use magic-link loopback callback instead of OTP (`--provider email`).
        #[arg(long)]
        magic_link: bool,
        /// Emit machine-readable JSON output.
        #[arg(long)]
        json: bool,
        /// Legacy vault/Turso connection flags (preserved for `vox auth login --vault-url ...`).
        #[command(flatten)]
        vault: super::login_shared::LoginArgs,
    },
    /// Sign out of an account (clears keychain session tokens; local data stays intact).
    Logout {
        /// Account id or handle to sign out (defaults to the active account).
        #[arg(long)]
        account: Option<String>,
        /// Sign out all accounts on this machine.
        #[arg(long)]
        all: bool,
        /// Emit machine-readable JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Show the active Vox user account (or node identity with `--node`).
    Whoami {
        /// Show the Ed25519 node identity instead of the active user account.
        #[arg(long)]
        node: bool,
        /// Emit machine-readable JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Switch the active account on this machine (shared by CLI and GUI).
    Switch {
        /// Account id or handle.
        target: String,
        /// Emit machine-readable JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Show all registered accounts and highlight the active one.
    Status {
        /// Emit machine-readable JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Generate a new Ed25519 node identity (first-time setup).
    Init,
    /// Unlock the local node identity with master password.
    Unlock,
    /// Trust another node by adding its public key to the local registry.
    Trust {
        /// The public key of the node to trust (hex string)
        pubkey_hex: String,
        /// Optional human-readable label for the node
        #[arg(long, short)]
        label: Option<String>,
    },
    /// List all trusted nodes.
    TrustList,
    /// Remove a node from the trust registry.
    Untrust {
        /// The node ID to remove
        node_id: String,
    },
    /// Connect a remote VoxDB (Turso) for cloud sync (canonical with `vox login`).
    Connect {
        #[command(flatten)]
        args: super::login_shared::LoginArgs,
    },
}

static ACTIVE_IDENTITY: OnceLock<Arc<Mutex<NodeIdentity>>> = OnceLock::new();

pub async fn run(cmd: AuthCmd) -> Result<()> {
    match cmd {
        AuthCmd::Init => run_init().await,
        AuthCmd::Unlock => run_unlock().await,
        AuthCmd::Whoami { node: true, .. } => run_node_whoami().await,
        AuthCmd::Trust { pubkey_hex, label } => run_trust(pubkey_hex, label).await,
        AuthCmd::TrustList => run_trust_list().await,
        AuthCmd::Untrust { node_id } => run_untrust(node_id).await,
        AuthCmd::Connect { args } => super::login_shared::run_login(args.into()).await,
        AuthCmd::Login { ref vault, .. }
            if vault.vault_url.is_some() || vault.vault_token.is_some() =>
        {
            if let AuthCmd::Login { vault, .. } = cmd {
                super::login_shared::run_login(vault.into()).await
            } else {
                unreachable!()
            }
        }
        AuthCmd::Login {
            provider: Some(ref prov),
            ref email,
            ref code,
            magic_link,
            no_browser,
            json: json_flag,
            ..
        } if matches!(
            prov.trim().to_ascii_lowercase().as_str(),
            "google" | "github" | "email" | "email_relay"
        ) =>
        {
            let mgr = AccountManager::<ClavisSessionStore>::open_default()
                .context("open account manager")?;
            let provider_key = prov.trim().to_ascii_lowercase();
            let outcome = match provider_key.as_str() {
                "google" => {
                    if no_browser {
                        anyhow::bail!(
                            "Google OAuth requires a system browser (use without `--no-browser`, or sign in with `--provider github --no-browser`)."
                        );
                    }
                    let google = GoogleOAuthProvider::from_clavis();
                    google
                        .sign_in_loopback(
                            |url| {
                                eprintln!("Opening browser for Google sign-in:\n  {url}");
                                open_browser(url).map_err(|e| AccountError::OAuth(e.to_string()))
                            },
                            Duration::from_secs(180),
                        )
                        .await?
                }
                "github" => {
                    let github = GitHubOAuthProvider::from_clavis();
                    if no_browser {
                        github
                            .sign_in_device_flow(
                                |prompt| {
                                    eprintln!(
                                        "GitHub device authorization:\n  Open: {}\n  Code: {}",
                                        prompt.verification_uri, prompt.user_code
                                    );
                                },
                                Duration::from_secs(180),
                            )
                            .await?
                    } else {
                        github
                            .sign_in_loopback(
                                |url| {
                                    eprintln!("Opening browser for GitHub sign-in:\n  {url}");
                                    open_browser(url)
                                        .map_err(|e| AccountError::OAuth(e.to_string()))
                                },
                                Duration::from_secs(180),
                            )
                            .await?
                    }
                }
                "email" | "email_relay" => {
                    let relay = EmailRelayProvider::from_clavis();
                    if !relay.is_configured() {
                        anyhow::bail!(
                            "Email sign-in is unavailable because VOX_AUTH_RELAY_URL is not configured in Clavis."
                        );
                    }
                    let email_addr = match email.as_deref().map(str::trim).filter(|s| !s.is_empty())
                    {
                        Some(e) => e.to_string(),
                        None => {
                            print!("Email address: ");
                            io::stdout().flush()?;
                            let mut line = String::new();
                            io::stdin().read_line(&mut line)?;
                            line.trim().to_string()
                        }
                    };
                    if magic_link {
                        if no_browser {
                            anyhow::bail!(
                                "Magic-link sign-in requires a browser (omit `--magic-link` to use OTP)."
                            );
                        }
                        relay
                            .sign_in_magic_link(
                                &email_addr,
                                |url| {
                                    eprintln!("Opening magic-link verification URL:\n  {url}");
                                    open_browser(url)
                                        .map_err(|e| AccountError::OAuth(e.to_string()))
                                },
                                Duration::from_secs(180),
                            )
                            .await?
                    } else {
                        let challenge = relay.start_otp(&email_addr).await?;
                        let otp_code =
                            match code.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                                Some(c) => c.to_string(),
                                None => {
                                    eprintln!(
                                        "Sent verification code to {email_addr} (expires in {}s).",
                                        challenge.expires_in_secs
                                    );
                                    print!("Verification code: ");
                                    io::stdout().flush()?;
                                    let mut line = String::new();
                                    io::stdin().read_line(&mut line)?;
                                    line.trim().to_string()
                                }
                            };
                        relay
                            .verify_code(&challenge.challenge_id, &otp_code)
                            .await?
                    }
                }
                _ => unreachable!(),
            };
            let rec = mgr.upsert_oauth_account(outcome, true)?;
            let value = account_to_json(&mgr, &rec, rec.id.as_str());
            if json_flag {
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                print_human_account_output(&cmd, &value);
            }
            Ok(())
        }
        AuthCmd::Logout {
            ref account,
            all,
            json: json_flag,
        } => {
            let mgr = AccountManager::<ClavisSessionStore>::open_default()
                .context("open account manager")?;
            let env_override = std::env::var("VOX_ACCOUNT").ok();
            revoke_remote_tokens_best_effort(
                &mgr,
                account.as_deref(),
                all,
                env_override.as_deref(),
            )
            .await;
            let value = execute_account_cmd(&mgr, &cmd, env_override.as_deref())?;
            if json_flag {
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                print_human_account_output(&cmd, &value);
            }
            Ok(())
        }
        other => {
            let mgr = AccountManager::<ClavisSessionStore>::open_default()
                .context("open account manager")?;
            let env_override = std::env::var("VOX_ACCOUNT").ok();
            let json_flag = matches!(
                other,
                AuthCmd::Login { json: true, .. }
                    | AuthCmd::Logout { json: true, .. }
                    | AuthCmd::Whoami { json: true, .. }
                    | AuthCmd::Switch { json: true, .. }
                    | AuthCmd::Status { json: true }
            );
            let value = execute_account_cmd(&mgr, &other, env_override.as_deref())?;
            if json_flag {
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                print_human_account_output(&other, &value);
            }
            Ok(())
        }
    }
}

fn account_to_json<S: SessionSecretStore>(
    mgr: &AccountManager<S>,
    rec: &AccountRecord,
    active_id: &str,
) -> Value {
    let tokens = mgr.load_session(&rec.id).ok().flatten();
    let has_session = tokens.is_some();
    let session_status = if rec.provider == AuthProviderKind::LocalOffline {
        SessionStatus::LocalOffline
    } else if rec.reauth_required {
        SessionStatus::NeedsReauth
    } else if let Some(ref tok) = tokens {
        if let Some(exp) = tok.expires_at_unix
            && exp <= chrono::Utc::now().timestamp()
            && tok.refresh_token.is_none()
        {
            SessionStatus::NeedsReauth
        } else {
            SessionStatus::Active
        }
    } else {
        SessionStatus::SignedOut
    };
    let db_path = vox_config::account_db_path_in(mgr.data_dir(), rec.id.as_str(), rec.in_place_db)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    json!({
        "id": rec.id.as_str(),
        "provider": rec.provider.as_str(),
        "display_name": rec.display_name,
        "email": rec.email,
        "handle": rec.handle,
        "in_place_db": rec.in_place_db,
        "has_session": has_session,
        "session_status": session_status.as_str(),
        "active": rec.id.as_str() == active_id,
        "db_path": db_path,
    })
}

async fn revoke_remote_tokens_best_effort<S: SessionSecretStore>(
    mgr: &AccountManager<S>,
    account: Option<&str>,
    all: bool,
    env_override: Option<&str>,
) {
    let google = GoogleOAuthProvider::from_clavis();
    let github = GitHubOAuthProvider::from_clavis();
    let email_relay = EmailRelayProvider::from_clavis();
    let Ok(accounts) = mgr.list_accounts() else {
        return;
    };
    let targets: Vec<AccountRecord> = if all {
        accounts
            .into_iter()
            .filter(|a| {
                matches!(
                    a.provider,
                    AuthProviderKind::Google
                        | AuthProviderKind::GitHub
                        | AuthProviderKind::EmailRelay
                )
            })
            .collect()
    } else if let Some(raw) = account.map(str::trim).filter(|s| !s.is_empty()) {
        accounts
            .into_iter()
            .filter(|a| {
                matches!(
                    a.provider,
                    AuthProviderKind::Google
                        | AuthProviderKind::GitHub
                        | AuthProviderKind::EmailRelay
                ) && (a.id.as_str() == raw
                    || a.handle
                        .as_deref()
                        .is_some_and(|h| h.eq_ignore_ascii_case(raw)))
            })
            .collect()
    } else if let Ok(active) = mgr.active_account_with_override(env_override)
        && matches!(
            active.provider,
            AuthProviderKind::Google | AuthProviderKind::GitHub | AuthProviderKind::EmailRelay
        )
    {
        vec![active]
    } else {
        Vec::new()
    };

    for acc in targets {
        if let Ok(Some(tok)) = mgr.load_session(&acc.id) {
            let token_to_revoke = tok
                .refresh_token
                .as_deref()
                .unwrap_or(tok.access_token.as_str());
            match acc.provider {
                AuthProviderKind::Google if google.is_configured() => {
                    if let Err(err) = google.revoke_token(token_to_revoke).await {
                        tracing::debug!(
                            target: "vox_cli::auth",
                            account_id = %acc.id,
                            error = %err,
                            "best-effort Google token revocation failed"
                        );
                    }
                }
                AuthProviderKind::GitHub if github.is_configured() => {
                    if let Err(err) = github.revoke_token(&tok.access_token).await {
                        tracing::debug!(
                            target: "vox_cli::auth",
                            account_id = %acc.id,
                            error = %err,
                            "best-effort GitHub token revocation failed"
                        );
                    }
                }
                AuthProviderKind::EmailRelay if email_relay.is_configured() => {
                    if let Err(err) = email_relay.revoke_token(token_to_revoke).await {
                        tracing::debug!(
                            target: "vox_cli::auth",
                            account_id = %acc.id,
                            error = %err,
                            "best-effort Email relay token revocation failed"
                        );
                    }
                }
                _ => {}
            }
        }
    }
}

/// Pure, deterministic executor for `vox auth` account subcommands (used by CLI and integration tests).
pub fn execute_account_cmd<S: SessionSecretStore>(
    mgr: &AccountManager<S>,
    cmd: &AuthCmd,
    env_override: Option<&str>,
) -> Result<Value> {
    execute_account_cmd_with(mgr, cmd, env_override, |id| {
        vox_secrets::resolve_secret(id)
            .expose()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    })
}

/// Executor for `vox auth` account subcommands using a custom secret resolver (avoids host Keychain probes in tests).
pub fn execute_account_cmd_with<S, F>(
    mgr: &AccountManager<S>,
    cmd: &AuthCmd,
    env_override: Option<&str>,
    resolve_secret: F,
) -> Result<Value>
where
    S: SessionSecretStore,
    F: FnMut(vox_secrets::SecretId) -> Option<String>,
{
    match cmd {
        AuthCmd::Login {
            provider,
            name,
            handle,
            email,
            no_browser,
            ..
        } => {
            let prov = provider
                .as_deref()
                .unwrap_or("local")
                .trim()
                .to_ascii_lowercase();
            match prov.as_str() {
                "local" | "local_offline" | "offline" => {
                    let record = if name.is_some() || handle.is_some() {
                        let display_name = name
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(str::to_string)
                            .or_else(|| handle.clone())
                            .unwrap_or_else(|| "Local Profile".to_string());
                        let created = mgr.create_account(
                            NewAccountParams {
                                provider: AuthProviderKind::LocalOffline,
                                display_name,
                                email: email.clone().filter(|s| !s.trim().is_empty()),
                                handle: handle.clone().filter(|s| !s.trim().is_empty()),
                                avatar_url: None,
                                provider_subject: None,
                            },
                            None,
                        )?;
                        mgr.switch_account(created.id.as_str())?
                    } else {
                        let local = mgr.ensure_local_profile()?;
                        mgr.switch_account(local.id.as_str())?
                    };
                    Ok(account_to_json(mgr, &record, record.id.as_str()))
                }
                "google" => {
                    anyhow::bail!(
                        "Google OAuth sign-in requires the async CLI runner (`vox auth login --provider google`; no_browser={no_browser}); use `--provider local` for offline profiles."
                    )
                }
                "github" => {
                    anyhow::bail!(
                        "GitHub OAuth / device-flow sign-in requires the async CLI runner (`vox auth login --provider github`; no_browser={no_browser}); use `--provider local` for offline profiles."
                    )
                }
                "email" | "email_relay" => {
                    anyhow::bail!(
                        "Email auth-relay sign-in requires the async CLI runner (`vox auth login --provider email`); use `--provider local` for offline profiles."
                    )
                }
                other => anyhow::bail!(
                    "Unknown auth provider '{other}' (expected local, google, github, or email)"
                ),
            }
        }
        AuthCmd::Logout { account, all, .. } => {
            if *all {
                let signed_out: Vec<String> = mgr
                    .list_accounts()?
                    .into_iter()
                    .map(|a| a.id.as_str().to_string())
                    .collect();
                let count = mgr.sign_out_all()?;
                Ok(json!({ "signed_out": signed_out, "count": count, "all": true }))
            } else {
                let target_id = match account.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    Some(target) => {
                        let all = mgr.list_accounts()?;
                        all.into_iter()
                            .find(|a| {
                                a.id.as_str() == target
                                    || a.handle
                                        .as_deref()
                                        .is_some_and(|h| h.eq_ignore_ascii_case(target))
                            })
                            .map(|a| a.id.as_str().to_string())
                            .unwrap_or_else(|| target.to_string())
                    }
                    None => mgr
                        .active_account_with_override(env_override)?
                        .id
                        .as_str()
                        .to_string(),
                };
                mgr.sign_out_account(&target_id)?;
                Ok(json!({ "signed_out": [target_id], "all": false }))
            }
        }
        AuthCmd::Whoami { .. } => {
            let active = mgr.active_account_with_override(env_override)?;
            let mut val = account_to_json(mgr, &active, active.id.as_str());
            if let Some(ov) = env_override.filter(|s| !s.trim().is_empty()) {
                val["override"] = json!(ov);
            }
            Ok(val)
        }
        AuthCmd::Switch { target, .. } => {
            let switched = mgr.switch_account(target)?;
            Ok(account_to_json(mgr, &switched, switched.id.as_str()))
        }
        AuthCmd::Status { .. } => {
            let active = mgr.active_account_with_override(env_override)?;
            let active_id = active.id.as_str().to_string();
            let accounts = mgr.list_accounts()?;
            let rows: Vec<Value> = accounts
                .iter()
                .map(|rec| account_to_json(mgr, rec, &active_id))
                .collect();
            Ok(json!({
                "active_account_id": active_id,
                "accounts": rows,
                "providers": available_auth_providers_with(resolve_secret),
            }))
        }
        _ => anyhow::bail!("Command does not use AccountManager"),
    }
}

fn print_human_account_output(cmd: &AuthCmd, v: &Value) {
    match cmd {
        AuthCmd::Whoami { .. } | AuthCmd::Login { .. } | AuthCmd::Switch { .. } => {
            let name = v["display_name"].as_str().unwrap_or("operator");
            let id = v["id"].as_str().unwrap_or("");
            let prov = v["provider"].as_str().unwrap_or("local_offline");
            let handle = v["handle"].as_str();
            let db = v["db_path"].as_str().unwrap_or("");
            println!("Account: {name} ({id})");
            if let Some(h) = handle {
                println!("Handle:  {h}");
            }
            println!("Provider: {prov}");
            println!("DB:      {db}");
        }
        AuthCmd::Logout { .. } => {
            println!("Signed out: {}", v["signed_out"]);
        }
        AuthCmd::Status { .. } => {
            if let Some(arr) = v["accounts"].as_array() {
                for row in arr {
                    let marker = if row["active"].as_bool() == Some(true) {
                        "*"
                    } else {
                        " "
                    };
                    let id = row["id"].as_str().unwrap_or("");
                    let name = row["display_name"].as_str().unwrap_or("");
                    let prov = row["provider"].as_str().unwrap_or("");
                    let status = row["session_status"].as_str().unwrap_or("unknown");
                    let handle = row["handle"].as_str().unwrap_or("-");
                    println!("{marker} {name} [{handle}] ({prov} · {status}) — {id}");
                }
            }
        }
        _ => {}
    }
}

async fn run_init() -> Result<()> {
    println!("Initializing new Vox Node Identity...");

    print!("Choose a strong master password: ");
    io::stdout().flush()?;
    let mut pwd1 = String::new();
    io::stdin().read_line(&mut pwd1)?;
    let pwd1 = pwd1.trim();

    print!("Confirm master password: ");
    io::stdout().flush()?;
    let mut pwd2 = String::new();
    io::stdin().read_line(&mut pwd2)?;
    let pwd2 = pwd2.trim();

    if pwd1 != pwd2 {
        anyhow::bail!("Passwords do not match. Aborting initialization.");
    }
    if pwd1.is_empty() {
        anyhow::bail!("Password cannot be empty.");
    }

    let identity = NodeIdentity::generate();
    save_identity(&identity, pwd1)?;

    println!("\nSuccess! Node identity generated and encrypted at ~/.vox/identity.key.enc");
    println!("Node ID: {}", identity.node_id());

    let pubkey_bytes = vox_crypto::verifying_key_to_bytes(&identity.verifying_key);
    println!("Public Key: {}", hex::encode(pubkey_bytes));

    ACTIVE_IDENTITY
        .set(Arc::new(Mutex::new(identity)))
        .map_err(|_| anyhow::anyhow!("Failed to set active identity"))?;

    Ok(())
}

async fn run_unlock() -> Result<()> {
    print!("Master Password: ");
    io::stdout().flush()?;
    let mut pwd = String::new();
    io::stdin().read_line(&mut pwd)?;
    let pwd = pwd.trim();

    let identity = load_identity(pwd)?;
    println!("Vault successfully unlocked via Argon2-derived master key.");

    let _ = ACTIVE_IDENTITY.set(Arc::new(Mutex::new(identity)));
    Ok(())
}

async fn run_node_whoami() -> Result<()> {
    let identity = match ACTIVE_IDENTITY.get() {
        Some(locked) => locked.lock().unwrap(),
        None => {
            anyhow::bail!("Node identity is locked. Run `vox auth unlock` first.");
        }
    };

    println!("Node ID: {}", identity.node_id());
    let pubkey_bytes = vox_crypto::verifying_key_to_bytes(&identity.verifying_key);
    println!("Public Key: {}", hex::encode(pubkey_bytes));

    Ok(())
}

async fn run_trust(pubkey_hex: String, label: Option<String>) -> Result<()> {
    if pubkey_hex.len() != 64 {
        anyhow::bail!("Public key must be exactly 64 hex characters.");
    }

    let pubkey_bytes = hex::decode(&pubkey_hex).context("Invalid hex encoding")?;
    let hash = vox_crypto::secure_hash(&pubkey_bytes);
    let node_id = hex::encode(&hash[0..16]);

    let registry = TrustedNodeRegistry::new();
    registry.add(node_id.clone(), pubkey_hex, label.clone())?;

    println!("Successfully trusted node: {}", node_id);
    if let Some(l) = label {
        println!("Label: {}", l);
    }

    Ok(())
}

async fn run_trust_list() -> Result<()> {
    let registry = TrustedNodeRegistry::new();
    let nodes = registry.list()?;

    if nodes.is_empty() {
        println!("No trusted nodes found.");
        return Ok(());
    }

    println!("{:<32} | {:<20} | {:<32}", "Node ID", "Label", "Added At");
    println!("{:-<32}-+-{:-<20}-+-{:-<32}", "", "", "");
    for node in nodes {
        let label = node.label.unwrap_or_else(|| "<none>".to_string());
        println!(
            "{:<32} | {:<20} | {:<32}",
            node.node_id, label, node.added_at
        );
    }

    Ok(())
}

async fn run_untrust(node_id: String) -> Result<()> {
    let registry = TrustedNodeRegistry::new();
    if registry.remove(&node_id)? {
        println!("Successfully removed node {} from trust registry.", node_id);
    } else {
        println!("Node {} was not found in the trust registry.", node_id);
    }
    Ok(())
}
