//! The S1 matrix: the ten cells in measuring order, and the receipt written from them. The
//! verdicts come from `predict_tier::decide_all` only; no flag can supply one.

use std::path::Path;

use anyhow::{Context, Result, anyhow, bail};
use vox_populi::mens::predict_tier::{
    CELL_DEDICATED_LOAD, CELL_SHARED_LOAD, CELL_SLOTS_2, CELL_SLOTS_8, CellResult, Hardware,
    RECEIPT_SCHEMA, Receipt, base_pin_from_snapshot, check_s1_receipt, decide_all,
};

use super::{CacheMode, CellSpec, PredictBenchArgs, check_loopback, measure_cell};

/// Prefix-cache slots of the two engines. The second engine is started with
/// `VOX_MENS_PREFIX_CACHE_SLOTS=8`; the bench cannot observe the count, so it is a documented
/// convention recorded in the receipt.
const CACHE_SLOTS_DEFAULT: usize = 2;
const CACHE_SLOTS_MORE: usize = 8;

/// The ten cells, in the order they are measured.
pub fn matrix_specs(args: &PredictBenchArgs, more_slots_engine: &str) -> Vec<CellSpec> {
    let a = args.engine.trim_end_matches('/');
    let b = more_slots_engine.trim_end_matches('/');
    // (id, engine, cache, tail tokens, interleave, load engine)
    type Def<'a> = (String, &'a str, CacheMode, usize, usize, Option<&'a str>);
    let mut defs: Vec<Def> = Vec::new();
    for tail in [200, 400, 800] {
        for cache in [CacheMode::Hit, CacheMode::Miss] {
            defs.push((
                format!("idle_{}_{tail}", cache.as_str()),
                a,
                cache,
                tail,
                1,
                None,
            ));
        }
    }
    let hit = CacheMode::Hit;
    defs.push((CELL_SHARED_LOAD.to_string(), a, hit, 400, 1, Some(a)));
    defs.push((CELL_DEDICATED_LOAD.to_string(), a, hit, 400, 1, Some(b)));
    defs.push((CELL_SLOTS_2.to_string(), a, hit, 400, 4, None));
    defs.push((CELL_SLOTS_8.to_string(), b, hit, 400, 4, None));
    defs.into_iter()
        .enumerate()
        .map(
            |(i, (id, engine, cache, tail, interleave, load))| CellSpec {
                id,
                model: args.model.clone(),
                interleave,
                load_url: load.map(str::to_string),
                samples: args.samples,
                warmup: args.warmup,
                // Distinct conversations per cell, so no cell shares a tail with another.
                conv_base: i * 8,
                ..CellSpec::new(engine, tail, cache)
            },
        )
        .collect()
}

/// `chip-os-arch-backend`, lower case, for the receipt's hardware id.
pub fn hardware_id(chip: &str, os: &str, arch: &str, backend: &str) -> String {
    let slug: String = chip
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    format!("{slug}-{os}-{arch}-{backend}")
}

fn chip_name() -> String {
    #[cfg(target_os = "macos")]
    {
        // Argv-style, no shell.
        if let Ok(out) = std::process::Command::new("sysctl")
            .args(["-n", "machdep.cpu.brand_string"])
            .output()
            && let Ok(name) = String::from_utf8(out.stdout)
            && !name.trim().is_empty()
        {
            return name.trim().to_string();
        }
    }
    "unknown".to_string()
}

fn hardware(backend: &str) -> Hardware {
    let (os, arch, chip) = (std::env::consts::OS, std::env::consts::ARCH, chip_name());
    Hardware {
        id: hardware_id(&chip, os, arch, backend),
        os: os.to_string(),
        arch: arch.to_string(),
        chip,
        backend: backend.to_string(),
    }
}

/// `models--Org--Repo/snapshots/<rev>`: the last three parts of the snapshot directory, never
/// a full path.
pub fn model_snapshot_rel(path: &Path) -> Result<String, String> {
    let parts: Vec<String> = path
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    let tail = parts
        .len()
        .checked_sub(3)
        .map(|from| parts[from..].join("/"))
        .ok_or_else(|| format!("{} is too short to be a snapshot directory", path.display()))?;
    base_pin_from_snapshot(&tail)?;
    Ok(tail)
}

pub fn build_receipt(
    args: &PredictBenchArgs,
    snapshot: String,
    base_pin: String,
    hardware: Hardware,
    cells: Vec<CellResult>,
) -> Receipt {
    Receipt {
        schema: RECEIPT_SCHEMA.to_string(),
        recorded_at: chrono::Utc::now().format("%Y-%m-%d").to_string(),
        build_id: env!("VOX_GIT_HASH").to_string(),
        hardware,
        model: args.model.clone(),
        model_snapshot: snapshot,
        base_pin,
        samples_per_cell: args.samples,
        warmup: args.warmup,
        cache_slots_default: CACHE_SLOTS_DEFAULT,
        cache_slots_more: CACHE_SLOTS_MORE,
        // A verdict exists only when every cell is valid.
        decisions: cells
            .iter()
            .all(|c| c.valid)
            .then(|| decide_all(&cells).ok())
            .flatten(),
        cells,
        unmeasured: vec!["cuda".to_string(), "cpu".to_string()],
    }
}

/// Measure all ten cells and write the receipt. A run with any invalid cell still writes its
/// numbers (for diagnosis) but exits with an error and carries no decisions.
pub async fn run_matrix(args: PredictBenchArgs) -> Result<()> {
    check_loopback(&args.engine).map_err(anyhow::Error::msg)?;
    let more = args
        .engine_more_slots
        .clone()
        .ok_or_else(|| anyhow!("--engine-more-slots is required for the S1 matrix"))?;
    check_loopback(&more).map_err(anyhow::Error::msg)?;
    let model_path = args.model_path.clone().ok_or_else(|| {
        anyhow!("--model-path is required: the base pin is derived from the snapshot directory")
    })?;
    let snapshot = model_snapshot_rel(&model_path).map_err(anyhow::Error::msg)?;
    let base_pin = base_pin_from_snapshot(&snapshot).map_err(anyhow::Error::msg)?;

    let mut cells = Vec::new();
    for spec in matrix_specs(&args, &more) {
        println!("measuring {} ...", spec.id);
        let cell = measure_cell(&spec).await.map_err(anyhow::Error::msg)?;
        println!(
            "  n={} valid={} p50={:?} p95={:?} hit_fraction={:.2} hit_tokens={}",
            cell.n,
            cell.valid,
            cell.client_ttft_ms.map(|p| p.p50),
            cell.client_ttft_ms.map(|p| p.p95),
            cell.hit_request_fraction,
            cell.hit_tokens_delta
        );
        cells.push(cell);
    }
    let receipt = build_receipt(&args, snapshot, base_pin, hardware(&args.backend), cells);
    std::fs::write(&args.out, serde_json::to_string_pretty(&receipt)? + "\n")
        .with_context(|| format!("writing {}", args.out.display()))?;
    let invalid: Vec<String> = receipt
        .cells
        .iter()
        .filter(|c| !c.valid)
        .map(|c| {
            format!(
                "{}: {}",
                c.id,
                c.invalid_reason.as_deref().unwrap_or("invalid")
            )
        })
        .collect();
    if !invalid.is_empty() {
        bail!(
            "{} cell(s) invalid, receipt holds no decisions: {}",
            invalid.len(),
            invalid.join("; ")
        );
    }
    check_s1_receipt(&receipt).map_err(anyhow::Error::msg)?;
    println!("receipt written and conformant: {}", args.out.display());
    Ok(())
}
