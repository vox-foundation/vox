use clap::{Parser, Subcommand};

/// This build's id (short git hash), compared against `vox`'s at startup.
const BUILD_ID: &str = env!("VOX_GIT_HASH");

#[derive(Parser)]
#[command(
    name = "vox-ml-cli",
    version = concat!(env!("CARGO_PKG_VERSION"), " (", env!("VOX_GIT_HASH"), ")"),
    about = "Vox ML, AI, and Telemetry CLI")]
pub struct VoxMensRoot {
    #[command(flatten)]
    pub global: vox_cli_core::GlobalOpts,

    #[command(subcommand)]
    pub command: MensSubcommand,
}

#[derive(Subcommand)]
pub enum MensSubcommand {
    #[cfg(any(feature = "mens-base", feature = "gpu"))]
    #[command(name = "mens")]
    Mens {
        #[command(subcommand)]
        action: Box<vox_ml_cli::commands::mens::PopuliAction>,
    },
    #[cfg(feature = "oratio")]
    #[command(name = "oratio", visible_alias = "speech")]
    Oratio {
        #[command(subcommand)]
        action: Box<vox_ml_cli::commands::oratio_cmd::OratioAction>,
    },
    /// Pair machines and manage the mesh trust allowlist (ADR-047).
    #[cfg(feature = "populi")]
    #[command(name = "mesh")]
    Mesh {
        #[command(subcommand)]
        cmd: Box<vox_ml_cli::commands::mesh_cli::MeshCli>,
    },
    #[cfg(feature = "populi")]
    #[command(name = "populi")]
    Populi {
        /// Strict offline mode (loopback-only, no proxies); same as `VOX_POPULI_OFFLINE=1`.
        #[arg(long, global = true)]
        offline: bool,
        #[command(subcommand)]
        cmd: Box<vox_ml_cli::commands::populi_cli::PopuliCli>,
    },
    /// Quantize a local SafeTensors model (data-free k-quants). Requires `--features quantize`.
    #[cfg(feature = "quantize")]
    #[command(name = "quantize")]
    Quantize(vox_ml_cli::commands::quantize::QuantizeArgs),
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    vox_cli_core::init_tracing_for_cli();
    vox_cli_core::ml_cli_handshake::enforce_from_env(BUILD_ID);
    let root = VoxMensRoot::parse();
    vox_cli_core::apply_global_opts(&root.global);

    match root.command {
        #[cfg(any(feature = "mens-base", feature = "gpu"))]
        MensSubcommand::Mens { action } => {
            vox_ml_cli::commands::mens::run(*action, root.global.json, root.global.verbose > 0)
                .await
        }
        #[cfg(feature = "oratio")]
        MensSubcommand::Oratio { action } => {
            vox_ml_cli::commands::oratio_cmd::run(*action, root.global.json).await
        }
        #[cfg(feature = "populi")]
        MensSubcommand::Mesh { cmd } => {
            vox_ml_cli::commands::mesh_cli::run(*cmd, root.global.json).await
        }
        #[cfg(feature = "populi")]
        MensSubcommand::Populi { cmd, offline } => {
            // Before any PopuliHttpClient / PopuliTransportState is built.
            vox_ml_cli::commands::populi_cli::apply_offline_flag(offline);
            vox_ml_cli::commands::populi_cli::run(*cmd, root.global.json).await
        }
        #[cfg(feature = "quantize")]
        MensSubcommand::Quantize(args) => vox_ml_cli::commands::quantize::run(args),
    }
}
