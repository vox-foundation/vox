use clap::{Command, CommandFactory, Parser, Subcommand};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// This build's id (short git hash), compared against `vox`'s at startup.
const BUILD_ID: &str = env!("VOX_GIT_HASH");

#[derive(Serialize)]
struct MlSurfaceDoc {
    schema_version: u32,
    generated_from: &'static str,
    groups: BTreeMap<String, MlSurfaceNode>,
}

#[derive(Serialize)]
struct MlSurfaceNode {
    path: Vec<String>,
    aliases: Vec<String>,
    has_subcommands: bool,
    takes_positional: bool,
    required_positionals: usize,
    long_flags: Vec<String>,
}

fn collect_ml_surface(root: &Command) -> MlSurfaceDoc {
    let mut groups = BTreeMap::new();
    let mut stack: Vec<(&Command, Vec<String>)> = Vec::new();
    for sub in root.get_subcommands() {
        let name = sub.get_name();
        if name == "help" || name == "export-surface" {
            continue;
        }
        stack.push((sub, vec![name.to_string()]));
    }
    while let Some((cmd, path)) = stack.pop() {
        let mut long_flags = BTreeSet::new();
        let mut takes_positional = false;
        let mut required_positionals = 0usize;
        for arg in cmd.get_arguments() {
            if arg.get_id() == "help" || arg.get_id() == "version" {
                continue;
            }
            if let Some(long) = arg.get_long() {
                long_flags.insert(long.to_string());
            } else if arg.get_short().is_none() {
                takes_positional = true;
                if arg.is_required_set() {
                    required_positionals += 1;
                }
            }
        }
        let aliases: Vec<String> = cmd.get_visible_aliases().map(str::to_string).collect();
        let has_subcommands = cmd.get_subcommands().any(|c| c.get_name() != "help");
        let node = MlSurfaceNode {
            path: path.clone(),
            aliases: aliases.clone(),
            has_subcommands,
            takes_positional,
            required_positionals,
            long_flags: long_flags.into_iter().collect(),
        };
        let key = path.join(" ");
        groups.insert(key, node);
        for sub in cmd.get_subcommands() {
            if sub.get_name() == "help" {
                continue;
            }
            let mut child_path = path.clone();
            child_path.push(sub.get_name().to_string());
            stack.push((sub, child_path));
        }
    }
    MlSurfaceDoc {
        schema_version: 1,
        generated_from: "clap::CommandFactory(VoxMensRoot)",
        groups,
    }
}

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
    /// Emit machine-readable JSON clap schema for delegated ML groups (`mens`, `populi`, `oratio`, `mesh`).
    #[command(name = "export-surface")]
    ExportSurface {
        /// Optional output file path (defaults to stdout).
        #[arg(long)]
        out: Option<std::path::PathBuf>,
    },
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
        MensSubcommand::ExportSurface { out } => {
            let doc = collect_ml_surface(&VoxMensRoot::command());
            let mut json = serde_json::to_string_pretty(&doc)?;
            json.push('\n');
            if let Some(path) = out {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(&path, json)?;
            } else {
                print!("{json}");
            }
            Ok(())
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collect_ml_surface_captures_mens_corpus_generate_without_spoke() {
        let doc = collect_ml_surface(&VoxMensRoot::command());
        assert_eq!(doc.schema_version, 1);
        let gen_node = doc
            .groups
            .get("mens corpus generate")
            .expect("mens corpus generate should exist in exported ML surface");
        assert!(gen_node.long_flags.contains(&"dry-run".to_string()));
        assert!(!gen_node.long_flags.contains(&"spoke".to_string()));
    }

    /// Commands that exist only with `gpu`, absent from a default build.
    const GPU_ONLY: &[&str] = &[
        "mens alora-dispatch",
        "mens eval-local",
        "mens export-mlx",
        "mens merge-dora",
        "mens merge-qlora",
        "mens models",
        "mens osft-consolidate",
    ];
    /// Commands a build without `gpu` replaces with a "rebuild with gpu" stub.
    const GPU_STUBBED: &[&str] = &["mens dogfood", "mens serve", "mens train"];

    /// `contracts/cli/ml-cli-surface.v1.json` is what `vox ci gui-cli-claims` trusts, so it must
    /// match clap. Each build checks the groups it compiles; nightly builds all of them.
    #[cfg(not(any(feature = "mens-dei", feature = "cloud", feature = "oratio-mic")))]
    #[test]
    fn committed_ml_surface_is_current() {
        const REGEN: &str = "run `cargo run -p vox-ml-cli --features gpu,execution-api,oratio,populi -- export-surface --out contracts/cli/ml-cli-surface.v1.json`";
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../contracts/cli/ml-cli-surface.v1.json"
        );
        let text = std::fs::read_to_string(path).expect("read committed ML surface");
        let committed: serde_json::Value = serde_json::from_str(&text).expect("surface is JSON");
        let committed = committed["groups"].as_object().expect("groups object");
        let built = serde_json::to_value(collect_ml_surface(&VoxMensRoot::command()))
            .expect("serialize surface");
        let built = built["groups"].as_object().expect("groups object");

        let gpu = cfg!(feature = "gpu");
        let compiled = |key: &str| match key.split(' ').next() {
            Some("mens") => gpu || !GPU_ONLY.contains(&key),
            Some("oratio") => cfg!(feature = "oratio"),
            Some("populi" | "mesh") => cfg!(feature = "populi"),
            Some("quantize") => cfg!(feature = "quantize"),
            _ => true,
        };
        let keys: BTreeSet<&String> = built.keys().chain(committed.keys()).collect();
        let stale: Vec<&String> = keys
            .into_iter()
            .filter(|key| compiled(key.as_str()))
            .filter(|key| gpu || !GPU_STUBBED.contains(&key.as_str()))
            .filter(|key| built.get(*key) != committed.get(*key))
            .collect();
        assert!(stale.is_empty(), "stale ML surface for {stale:?}; {REGEN}");
    }
}
