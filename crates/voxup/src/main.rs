use clap::{Parser, Subcommand};
use tracing::{Level, info};

mod channel;
mod desktop;
mod download;
mod home;
mod install;
mod install_plan;
mod profiles;
mod proxy;
mod shell;
mod uninstall;
mod update;

#[derive(Parser)]
#[command(
    name = "voxup",
    about = "The Vox toolchain installer and multiplexer",
    version
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Install or update the Vox toolchain from GitHub Releases.
    Install {
        #[arg(default_value = "default")]
        profile: String,
        /// Install a specific release tag instead of resolving from `--channel`
        /// (e.g. `v0.7.0-rc.5` or `nightly-20261216`).
        #[arg(long)]
        tag: Option<String>,
        /// Release channel to resolve when `--tag` is omitted (`stable`, `rc`, `nightly`).
        #[arg(long, value_enum)]
        channel: Option<channel::Channel>,
        /// Shorthand for `--channel nightly` (resolves the newest `nightly-*` release).
        #[arg(long, conflicts_with = "channel")]
        nightly: bool,
        /// Also install opt-in ML binaries (`vox-ml-cli`) and platform ML/speech plugin bundles.
        #[arg(long)]
        ml: bool,
        /// Do not edit shell profiles. Expected by packaging systems and CI images.
        #[arg(long)]
        no_modify_path: bool,
    },
    /// Remove installer-owned paths (`~/.vox/bin`, `toolchains`, `run`) only.
    ///
    /// Never deletes `~/.vox` itself or `.vox-master-key`. `--dry-run` is the
    /// default when stdin is not a TTY; pass `--apply` to actually remove.
    Uninstall {
        /// Print the planned removals and profile diff; do not write.
        #[arg(long)]
        dry_run: bool,
        /// Perform the uninstall even when stdin is not a TTY.
        #[arg(long)]
        apply: bool,
    },
    /// Point `toolchains/active` at the next-oldest remaining toolchain.
    Rollback,
    /// Check for a newer Vox release and upgrade if one is available.
    Update,
    /// Proxy a vox command through the hermetic environment.
    Proxy {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_max_level(Level::INFO).init();

    let args: Vec<String> = std::env::args().collect();
    let current_exe = std::env::current_exe().ok();
    let binary_name = current_exe
        .as_ref()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("");
    let is_proxied =
        binary_name.eq_ignore_ascii_case("vox") || binary_name.eq_ignore_ascii_case("vox.exe");

    if is_proxied {
        let proxy_args = if args.is_empty() {
            Vec::new()
        } else {
            args[1..].to_vec()
        };
        proxy::run_proxy(&proxy_args).await?;
        return Ok(());
    }

    let cli = Cli::parse();
    match &cli.command {
        Commands::Install {
            profile,
            tag,
            channel,
            nightly,
            ml,
            no_modify_path,
        } => {
            let effective_channel = if *nightly {
                channel::Channel::Nightly
            } else {
                channel.unwrap_or(channel::Channel::Stable)
            };
            info!(
                "Installing Vox (profile: {profile}, channel: {:?}, ml: {ml})",
                effective_channel
            );
            install::run_install(
                profile,
                tag.as_deref(),
                install::InstallOpts {
                    channel: effective_channel,
                    ml: *ml,
                    no_modify_path: *no_modify_path,
                },
            )
            .await?;
        }
        Commands::Uninstall { dry_run, apply } => {
            let opts = uninstall::UninstallOpts::from_cli(*dry_run, *apply);
            uninstall::run_uninstall(opts)?;
        }
        Commands::Rollback => {
            let version = uninstall::run_rollback()?;
            println!("Rolled back active toolchain to {version}");
        }
        Commands::Update => {
            info!("Checking for Vox updates…");
            update::run_update().await?;
        }
        Commands::Proxy { args } => {
            proxy::run_proxy(args).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_cli_defaults_and_channel_flags() {
        let cli = Cli::try_parse_from(["voxup", "install"]).unwrap();
        match cli.command {
            Commands::Install {
                profile,
                channel,
                nightly,
                ml,
                ..
            } => {
                assert_eq!(profile, "default");
                assert_eq!(channel, None);
                assert!(!nightly);
                assert!(!ml);
            }
            _ => panic!("expected Install"),
        }

        let rc = Cli::try_parse_from(["voxup", "install", "--channel", "rc", "--ml"]).unwrap();
        match rc.command {
            Commands::Install {
                channel,
                nightly,
                ml,
                ..
            } => {
                assert_eq!(channel, Some(channel::Channel::Rc));
                assert!(!nightly);
                assert!(ml);
            }
            _ => panic!("expected Install"),
        }

        let nightly_flag = Cli::try_parse_from(["voxup", "install", "--nightly"]).unwrap();
        match nightly_flag.command {
            Commands::Install {
                channel, nightly, ..
            } => {
                assert_eq!(channel, None);
                assert!(nightly);
            }
            _ => panic!("expected Install"),
        }

        assert!(
            Cli::try_parse_from(["voxup", "install", "--channel", "stable", "--nightly"]).is_err()
        );
    }
}
