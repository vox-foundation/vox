//! `vox mens export-mlx`: two-step MLX export (HUBS-01).
//!
//! Step 1 dequantizes the base to fp16 and fuses the adapter (`mlx_lm.fuse --dequantize`);
//! step 2 quantizes the fused fp16 model (`mlx_lm.convert -q --q-bits N --q-group-size 64`).
//! Policy (`vox_quantize::validate_two_step_quant_export`) refuses mxfp4 / Q3 tiers and any
//! group size other than 64. Running needs python `mlx-lm` (operator); `--dry-run` only prints.

use std::path::PathBuf;
use std::process::Command;

use vox_quantize::{TwoStepExportSpec, validate_two_step_quant_export};

#[derive(Debug, clap::Args)]
pub struct ExportMlxArgs {
    /// Base model (HF repo id or local dir), possibly NF4/4-bit.
    #[arg(long)]
    pub base_model: String,
    /// LoRA adapter directory for `mlx_lm.fuse`.
    #[arg(long)]
    pub adapter_path: PathBuf,
    /// Output directory for the quantized MLX model.
    #[arg(long)]
    pub output: PathBuf,
    /// Intermediate fp16 fused model dir (default: `<output>.fused-fp16`).
    #[arg(long)]
    pub fused_dir: Option<PathBuf>,
    /// Target tier: `mlx_4bit_affine` | `mlx_8bit_affine` (mxfp4 and Q3 are refused).
    #[arg(long, default_value = "mlx_4bit_affine")]
    pub tier: String,
    /// MLX quantization group size (policy requires 64).
    #[arg(long, default_value_t = 64)]
    pub q_group_size: u16,
    /// Python interpreter that has `mlx-lm` installed.
    #[arg(long, default_value = "python3")]
    pub python: String,
    /// Print the two commands and exit without running them.
    #[arg(long)]
    pub dry_run: bool,
}

/// Validate against the two-step policy and build the exact `[fuse, convert]` argv lists.
pub fn plan(args: &ExportMlxArgs) -> anyhow::Result<[Vec<String>; 2]> {
    let spec = TwoStepExportSpec {
        dequantized_to_fp16: true,
        fused_in_fp16: true,
        target_tier: args.tier.clone(),
        mlx_q_group_size: Some(args.q_group_size),
        training_base_precision: "nf4".into(),
        serving_base_precision: args.tier.clone(),
        unmerged_adapter: false,
    };
    validate_two_step_quant_export(&spec).map_err(anyhow::Error::msg)?;
    let bits = match args
        .tier
        .trim()
        .to_ascii_lowercase()
        .replace('-', "_")
        .as_str()
    {
        "mlx_4bit_affine" => 4,
        "mlx_8bit_affine" => 8,
        other => anyhow::bail!(
            "unsupported MLX tier `{other}` (expected mlx_4bit_affine|mlx_8bit_affine)"
        ),
    };
    let fused = args.fused_dir.clone().unwrap_or_else(|| {
        let mut s = args.output.as_os_str().to_owned();
        s.push(".fused-fp16");
        PathBuf::from(s)
    });
    let s = |p: &PathBuf| p.display().to_string();
    let py = args.python.clone();
    let fuse = vec![
        py.clone(),
        "-m".into(),
        "mlx_lm.fuse".into(),
        "--model".into(),
        args.base_model.clone(),
        "--adapter-path".into(),
        s(&args.adapter_path),
        "--save-path".into(),
        s(&fused),
        "--dequantize".into(),
    ];
    let convert = vec![
        py,
        "-m".into(),
        "mlx_lm.convert".into(),
        "--hf-path".into(),
        s(&fused),
        "--mlx-path".into(),
        s(&args.output),
        "-q".into(),
        "--q-bits".into(),
        bits.to_string(),
        "--q-group-size".into(),
        args.q_group_size.to_string(),
    ];
    Ok([fuse, convert])
}

pub fn run(args: ExportMlxArgs) -> anyhow::Result<()> {
    let steps = plan(&args)?;
    for argv in &steps {
        println!("{}", argv.join(" "));
    }
    if args.dry_run {
        return Ok(());
    }
    for argv in &steps {
        let status = Command::new(&argv[0]).args(&argv[1..]).status()?;
        anyhow::ensure!(
            status.success(),
            "`{}` failed ({status})",
            argv[1..4].join(" ")
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(tier: &str, group: u16) -> ExportMlxArgs {
        ExportMlxArgs {
            base_model: "Qwen/Qwen3-4B".into(),
            adapter_path: "adapters".into(),
            output: "out/mlx".into(),
            fused_dir: None,
            tier: tier.into(),
            q_group_size: group,
            python: "python3".into(),
            dry_run: true,
        }
    }

    #[test]
    fn plan_emits_fuse_dequantize_then_convert_q4_g64() {
        let [fuse, convert] = plan(&args("mlx_4bit_affine", 64)).unwrap();
        assert!(
            fuse.contains(&"mlx_lm.fuse".to_string()) && fuse.contains(&"--dequantize".to_string())
        );
        let c = convert.join(" ");
        assert!(
            c.contains("mlx_lm.convert") && c.contains("-q --q-bits 4 --q-group-size 64"),
            "{c}"
        );
        assert!(c.contains("--hf-path out/mlx.fused-fp16"), "{c}");
        run(args("mlx_4bit_affine", 64)).unwrap(); // dry-run executes nothing
    }

    #[test]
    fn refuses_mxfp4_q3_and_bad_group_size() {
        assert!(plan(&args("mxfp4", 64)).is_err());
        assert!(plan(&args("mlx_mxfp4", 64)).is_err());
        assert!(plan(&args("q3_k_m", 64)).is_err());
        assert!(plan(&args("mlx_4bit_affine", 32)).is_err());
    }
}
