//! Local inference auto-selection through the live size selector (SIZE-02).
//!
//! Picks the largest Qwen3 ladder size whose QLoRA floor fits live free
//! accelerator memory, with the same selector training uses
//! (`vox_populi::mens::tensor::size_select`). The fixed quantization tiers were
//! removed in Phase 318: with no reading, or when nothing fits, there is no pick.

use serde::{Deserialize, Serialize};

#[cfg(feature = "runtime")]
use vox_populi::mens::tensor::size_select::{self, FreeMemory, load_ladder_overlay};

#[cfg(not(feature = "runtime"))]
/// Fallback representation of free accelerator memory when runtime/mens is disabled.
#[derive(Debug, Clone, PartialEq)]
pub struct FreeMemory {
    pub mb: u64,
    pub source: &'static str,
}

/// Returns the recommended inference serving memory floor in megabytes for a given ladder size label.
/// E.g. `0.6B/0.8B ~ 1,200 MB`, `1.7B/2B ~ 2,400 MB`, `4B ~ 4,200 MB`, `8B/9B ~ 7,800 MB`, `14B ~ 12,500 MB`, `27B/32B ~ 22,000 MB`.
#[must_use]
pub fn inference_serve_floor_mb(size_label: &str) -> u32 {
    let clean = size_label.trim().to_ascii_uppercase();
    let size_token = clean
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '.')
        .find(|seg| {
            seg.strip_suffix('B')
                .is_some_and(|num| !num.is_empty() && num.parse::<f64>().is_ok())
        })
        .unwrap_or(clean.as_str());

    match size_token {
        "0.6B" | "0.8B" => 1_200,
        "1.7B" | "2B" => 2_400,
        "4B" => 4_200,
        "8B" | "9B" => 7_800,
        "14B" => 12_500,
        "27B" | "32B" => 22_000,
        other => {
            let num_str = other.strip_suffix('B').unwrap_or(other);
            if let Ok(b) = num_str.parse::<f64>() {
                // Formula ~ (b * 1e9 * 0.55 bytes / 1048576) * 1.35 KV overhead, rounded
                let mb = (b * 1000.0 * 0.55 * 1.35) as u32;
                mb.max(1_200)
            } else {
                7_800
            }
        }
    }
}

/// The live pick for local inference.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AutoModelSelection {
    /// The pinned model id (`owner/name@<40-hex revision>`).
    pub selected_model_id: String,
    /// The ladder size label (`8B`, `0.6B`, ...).
    pub size: String,
    /// The free memory in MB the pick was judged against.
    pub free_mb: u64,
    /// The size's QLoRA floor in MB, used as its footprint.
    pub floor_mb: u32,
    /// The selector's note saying why this size was picked.
    pub reason: String,
    /// The detected total/wired VRAM in gigabytes (compatibility).
    #[serde(default)]
    pub detected_vram_gb: f64,
    /// Rationale explaining the chosen sizing tier (compatibility).
    #[serde(default)]
    pub tier_reason: String,
}

/// Live free memory: the registered NVML probe's CUDA free memory (minimum
/// across the GPUs `CUDA_VISIBLE_DEVICES` exposes, x0.88, read the way training
/// reads nvidia-smi) where a host registered one and it reads above 0, otherwise
/// vox-populi's Metal or nvidia-smi reading. `None` when nothing can be read.
#[cfg(feature = "runtime")]
fn host_free_memory() -> Option<FreeMemory> {
    crate::models::vram::device_free_mb_from_probe()
        .and_then(|d| size_select::cuda_free_memory(&d))
        .or_else(size_select::read_free_memory)
}

/// The largest ladder size that fits `free`, or the selector's refusal (no
/// reading, nothing fits, or a broken ladder). Judged against the workspace's
/// `gpu-specs.yaml`, as training and serve are, else the embedded copy.
#[cfg(feature = "runtime")]
pub fn select_for_free_memory(free: Option<&FreeMemory>) -> Result<AutoModelSelection, String> {
    select_with_ladder_from(vox_repository::find_cargo_workspace_root().as_deref(), free)
}

#[cfg(not(feature = "runtime"))]
pub fn select_for_free_memory(_free: Option<&FreeMemory>) -> Result<AutoModelSelection, String> {
    Err("local model auto-selection requires the runtime feature (vox-populi/mens)".to_string())
}

/// Reads optional `serve_floor_mb` from the ladder config `gpu-specs.yaml` if present on disk,
/// returning a map of `hf_id` -> `serve_floor_mb`.
#[cfg(feature = "runtime")]
fn load_serve_floor_overlay(
    workspace_root: Option<&std::path::Path>,
) -> std::collections::HashMap<String, u32> {
    let mut map = std::collections::HashMap::new();
    let root = match workspace_root {
        Some(r) => r.to_path_buf(),
        None => match vox_repository::find_cargo_workspace_root() {
            Some(r) => r,
            None => return map,
        },
    };
    let path = root.join("mens/config/gpu-specs.yaml");
    if let Ok(content) = std::fs::read_to_string(&path) {
        if let Ok(val) = serde_yaml::from_str::<serde_json::Value>(&content) {
            if let Some(train_bases) = val.get("train_bases").and_then(|v| v.as_object()) {
                for (_tag, rungs) in train_bases {
                    if let Some(arr) = rungs.as_array() {
                        for rung in arr {
                            if let (Some(hf_id), Some(serve_floor)) = (
                                rung.get("hf_id").and_then(|v| v.as_str()),
                                rung.get("serve_floor_mb").and_then(|v| v.as_u64()),
                            ) {
                                map.insert(hf_id.to_string(), serve_floor as u32);
                            }
                        }
                    }
                }
            }
        }
    }
    map
}

#[cfg(feature = "runtime")]
fn select_with_ladder_from(
    workspace_root: Option<&std::path::Path>,
    free: Option<&FreeMemory>,
) -> Result<AutoModelSelection, String> {
    let overlay = load_ladder_overlay(workspace_root).map_err(|e| format!("{e:#}"))?;
    let ladder =
        size_select::size_ladder_for_tag(&overlay, "qwen3_code").map_err(|e| format!("{e:#}"))?;

    let Some(f) = free else {
        return Err("no live free-memory reading (Metal working set or nvidia-smi memory.free); refusing to guess a size.".to_string());
    };

    let serve_floors = load_serve_floor_overlay(workspace_root);

    // Find the largest ladder size whose inference serve_floor_mb fits in free memory.
    let mut fitting_rungs: Vec<_> = ladder
        .into_iter()
        .map(|r| {
            let serve_floor = serve_floors
                .get(&r.hf_id)
                .copied()
                .unwrap_or_else(|| inference_serve_floor_mb(&r.size));
            (serve_floor, r)
        })
        .collect();

    // Sort by serve_floor_mb ascending
    fitting_rungs.sort_by_key(|(floor, _)| *floor);

    let pick = fitting_rungs
        .iter()
        .rev()
        .find(|(serve_floor, _)| u64::from(*serve_floor) <= f.mb);

    match pick {
        Some((serve_floor, rung)) => {
            let note = format!(
                "{} (inference): serve floor {} MB fits {} MB free ({})",
                rung.size, serve_floor, f.mb, f.source
            );
            Ok(AutoModelSelection {
                selected_model_id: rung.hf_id.clone(),
                size: rung.size.clone(),
                free_mb: f.mb,
                floor_mb: *serve_floor,
                detected_vram_gb: f.mb as f64 / 1024.0,
                tier_reason: rung.size.clone(),
                reason: note,
            })
        }
        None => {
            let smallest = fitting_rungs
                .first()
                .map(|(fl, r)| format!("{} ({} MB)", r.size, fl))
                .unwrap_or_else(|| "0.6B (1200 MB)".into());
            Err(format!(
                "nothing fits: smallest inference rung needs {smallest} but {} MB is free ({}); refusing to guess a size",
                f.mb, f.source
            ))
        }
    }
}

/// The live pick for this host, or the reason there is none.
#[cfg(feature = "runtime")]
pub fn select_optimal_local_model_for_host() -> Result<AutoModelSelection, String> {
    select_for_free_memory(host_free_memory().as_ref())
}

#[cfg(not(feature = "runtime"))]
pub fn select_optimal_local_model_for_host() -> Result<AutoModelSelection, String> {
    Err("local model auto-selection requires the runtime feature (vox-populi/mens)".to_string())
}

/// Pick the optimal ladder adapter size for `free` memory and resolve the task signal's spoke (`340-02`).
#[cfg(feature = "runtime")]
pub fn select_optimal_spoke_and_size(
    signal: &str,
    free: Option<&FreeMemory>,
) -> Result<(AutoModelSelection, Option<String>), String> {
    let selection = select_for_free_memory(free)?;
    let spoke =
        vox_populi::mens::tensor::domain_router::resolve_task_spoke(signal).map(str::to_string);
    Ok((selection, spoke))
}

#[cfg(not(feature = "runtime"))]
pub fn select_optimal_spoke_and_size(
    _signal: &str,
    _free: Option<&FreeMemory>,
) -> Result<(AutoModelSelection, Option<String>), String> {
    Err("spoke auto-selection requires the runtime feature (vox-populi/mens)".to_string())
}

#[cfg(all(test, feature = "runtime"))]
mod tests {
    use super::*;

    #[test]
    fn registered_probe_free_memory_wins_and_keeps_the_margin() {
        use crate::models::vram::{
            VRAM_PROBE_TEST_LOCK, VramProbe, clear_vram_probe_for_test, register_vram_probe,
        };
        fn summary() -> Result<String, String> {
            Err("unused".into())
        }
        fn metrics() -> Result<String, String> {
            Ok(r#"{"metrics":[{"memory_free_mb":20000},{"memory_free_mb":30000}]}"#.into())
        }
        let _g = VRAM_PROBE_TEST_LOCK
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        register_vram_probe(VramProbe {
            probe_summary_json: summary,
            device_metrics_json: metrics,
        });
        let free = host_free_memory();
        clear_vram_probe_for_test();
        assert_eq!(free.map(|f| f.mb), Some(17_600), "minimum device, x0.88");
    }

    /// WR-02: NVML reports 0 for a device it cannot read; that is no reading, so
    /// the next source (Metal or nvidia-smi) is tried instead of refusing on 0 MB.
    #[test]
    fn a_zero_probe_reading_falls_through_to_the_next_source() {
        use crate::models::vram::{
            VRAM_PROBE_TEST_LOCK, VramProbe, clear_vram_probe_for_test, register_vram_probe,
        };
        fn summary() -> Result<String, String> {
            Err("unused".into())
        }
        fn metrics() -> Result<String, String> {
            Ok(r#"{"metrics":[{"index":0,"memory_free_mb":0},{"index":1,"memory_free_mb":30000}]}"#.into())
        }
        let _g = VRAM_PROBE_TEST_LOCK
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        register_vram_probe(VramProbe {
            probe_summary_json: summary,
            device_metrics_json: metrics,
        });
        let free = host_free_memory();
        clear_vram_probe_for_test();
        // Not the probe's 0 MB: the next source's reading, or none.
        assert!(free.is_none_or(|f| f.mb > 0), "{free:?}");
    }

    #[test]
    fn auto_selection_picks_the_largest_fitting_pin() {
        let free = FreeMemory {
            mb: 130_000,
            source: "test",
        };
        let sel = select_for_free_memory(Some(&free)).expect("32B fits 130000 MB for inference");
        assert_eq!(
            sel.selected_model_id,
            "Qwen/Qwen3-32B@9216db5781bf21249d130ec9da846c4624c16137"
        );
        assert_eq!(sel.size, "32B");
        assert_eq!(sel.floor_mb, 22_000);
        assert_eq!(sel.free_mb, 130_000);
        assert!(!sel.reason.is_empty());
    }

    #[test]
    fn auto_selection_fits_8b_on_16gb_host() {
        // On a 16 GiB host (~11_500 MB Metal working set free), 8B (serve floor 7,800 MB) fits
        // comfortably instead of being rejected by the 122,876 MB QLoRA training floor!
        let free = FreeMemory {
            mb: 11_500,
            source: "Metal 16GB",
        };
        let sel = select_for_free_memory(Some(&free)).expect("8B fits 16GB host for inference");
        assert_eq!(sel.size, "8B");
        assert_eq!(sel.floor_mb, 7_800);
    }

    #[test]
    fn inference_serve_floors_do_not_collide_on_substrings() {
        assert_eq!(inference_serve_floor_mb("0.6B"), 1_200);
        assert_eq!(inference_serve_floor_mb("0.8B"), 1_200);
        assert_eq!(inference_serve_floor_mb("1.7B"), 2_400);
        assert_eq!(inference_serve_floor_mb("2B"), 2_400);
        assert_eq!(inference_serve_floor_mb("4B"), 4_200);
        assert_eq!(inference_serve_floor_mb("8B"), 7_800);
        assert_eq!(inference_serve_floor_mb("9B"), 7_800);
        assert_eq!(inference_serve_floor_mb("14B"), 12_500);
        assert_eq!(inference_serve_floor_mb("27B"), 22_000);
        assert_eq!(inference_serve_floor_mb("32B"), 22_000);
    }

    /// WR-06: an edited workspace `gpu-specs.yaml` with explicit `serve_floor_mb`
    /// changes inference pick without touching training floors.
    #[test]
    fn auto_selection_reads_the_workspace_ladder_serve_floor() {
        let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let yaml = std::fs::read_to_string(repo.join("mens/config/gpu-specs.yaml")).unwrap();
        let pin_8b = "floor_mb: 122876, methods: [qlora]";
        assert!(yaml.contains(pin_8b), "8B rung moved; update this test");
        // Add explicit serve_floor_mb: 15000 to 8B so it exceeds 10_000 MB free
        let raised = yaml.replace(
            pin_8b,
            "floor_mb: 122876, serve_floor_mb: 15000, methods: [qlora]",
        );
        let root =
            std::env::temp_dir().join(format!("vox-auto-select-ladder-{}", std::process::id()));
        std::fs::create_dir_all(root.join("mens/config")).unwrap();
        std::fs::write(root.join("mens/config/gpu-specs.yaml"), raised).unwrap();

        let free = FreeMemory {
            mb: 10_000,
            source: "test",
        };
        // With serve_floor_mb: 15000 on 8B, 8B cannot fit in 10_000 MB, so 4B fits instead
        let sel = select_with_ladder_from(Some(&root), Some(&free));
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(
            sel.expect("4B fits").size,
            "4B",
            "8B now needs 15000 MB for serve"
        );
        let missing = root.join("no-such-dir");
        assert_eq!(
            select_with_ladder_from(Some(&missing), Some(&free))
                .expect("embedded")
                .size,
            "8B",
            "no workspace file falls back to embedded/derived serve floor (7800 MB for 8B)"
        );
    }

    #[test]
    fn auto_selection_refuses_without_a_reading() {
        let err = select_for_free_memory(None).expect_err("no reading, no pick");
        assert!(err.contains("no live free-memory reading"), "{err}");
    }

    #[test]
    fn auto_selection_refuses_when_nothing_fits() {
        let free = FreeMemory {
            mb: 1_000,
            source: "test",
        };
        let err = select_for_free_memory(Some(&free)).expect_err("nothing fits");
        assert!(err.contains("0.6B"), "{err}");
    }

    #[test]
    fn select_optimal_spoke_and_size_maps_lanes_and_size() {
        let free = FreeMemory {
            mb: 20_000,
            source: "test",
        };
        let (sel_vox, spoke_vox) =
            select_optimal_spoke_and_size("foo.vox", Some(&free)).expect("vox fits");
        assert!(!sel_vox.size.trim().is_empty());
        assert_eq!(spoke_vox.as_deref(), Some("vox-lang"));

        let (_, spoke_rs) = select_optimal_spoke_and_size("foo.rs", Some(&free)).expect("rs fits");
        assert_eq!(spoke_rs.as_deref(), Some("rust"));

        let (_, spoke_harness) =
            select_optimal_spoke_and_size("lane:vox_harness", Some(&free)).expect("harness fits");
        assert_eq!(spoke_harness.as_deref(), Some("harness"));

        let (_, spoke_unknown) =
            select_optimal_spoke_and_size("lane:vox_rust_review", Some(&free)).expect("unknown");
        assert_eq!(spoke_unknown, None);
    }
}
