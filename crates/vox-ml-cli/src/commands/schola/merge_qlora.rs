//! `vox schola merge-qlora` — fold QLoRA adapter tensors into base f32 weights.
//!
//! Dispatches to whichever `MlBackend` plugin matches this host's capabilities
//! (`mens-candle-cuda` on an NVIDIA host, `mens-candle-metal` on Apple Silicon)
//! via `MlBackend::merge_adapter`.
//! The adapter directory must contain `adapter_manifest.json` (v3) written by training.

use std::path::{Path, PathBuf};

use anyhow::Context;
use serde::{Deserialize, Serialize};

use vox_bounded_fs::read_utf8_path_capped;
use vox_populi::mens::MERGE_QLORA_REJECTS_BURN_BIN;

// ---------------------------------------------------------------------------
// Inline serde-only schema types (no candle deps).
// These match the on-disk JSON layout produced by vox-plugin-mens-candle-cuda.
// ---------------------------------------------------------------------------

/// On-disk adapter bundle descriptor v3 (current, canonical).
///
/// Used here only for structural validation before dispatching to the plugin.
/// The plugin owns the authoritative schema; this struct must accept both the
/// flat legacy layout (`base_quant` at top level) and the canonical nested layout
/// (`quant: { base_quant, double_quant }`) without failing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PopuliAdapterManifestV3 {
    pub format: String,
    pub version: u32,
    // Flattened from AdapterMethodFields in the canonical plugin schema.
    #[serde(default)]
    pub adapter_method: String,
    // Legacy flat layout — empty when the canonical nested `quant` field is used instead.
    #[serde(default)]
    pub base_quant: String,
    // Canonical nested quant layout (plugin schema).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quant: Option<serde_json::Value>,
    pub base_key_map: std::collections::HashMap<String, String>,
    pub layer_order: Vec<String>,
    pub vocab: usize,
    pub d_model: usize,
    pub rank: usize,
    pub alpha: usize,
    #[serde(default)]
    pub use_rslora: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<serde_json::Value>,
}

/// True when the adapter manifest at `meta` records a DoRA run (`use_dora`, top level or under
/// `adapter_method`-flattened fields).
fn manifest_is_dora(raw: &str) -> anyhow::Result<bool> {
    let v: serde_json::Value = serde_json::from_str(raw).context("parse adapter manifest")?;
    Ok(v.get("use_dora").and_then(|b| b.as_bool()).unwrap_or(false))
}

/// `vox mens merge-dora`: refuse non-DoRA adapters, then run the same merge as `merge-qlora`
/// (whose consolidation applies the DoRA magnitude). Output is what serving needs in place of
/// the unmerged DoRA adapter it refuses.
pub fn run_merge_dora(
    base_shards: Vec<PathBuf>,
    adapter: PathBuf,
    meta: PathBuf,
    output: PathBuf,
) -> anyhow::Result<()> {
    let raw = read_utf8_path_capped(&meta).with_context(|| format!("read {}", meta.display()))?;
    if !manifest_is_dora(&raw)? {
        anyhow::bail!(
            "{} is not a DoRA adapter (use_dora is not set); use `vox mens merge-qlora` instead",
            meta.display()
        );
    }
    run_merge_qlora(
        base_shards,
        adapter,
        meta,
        output,
        None,
        false,
        None,
        None,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn run_merge_qlora(
    base_shards: Vec<PathBuf>,
    adapter: PathBuf,
    meta: PathBuf,
    output: PathBuf,
    quantize: Option<String>,
    keep_merged: bool,
    gguf_out: Option<PathBuf>,
    llama_cpp: Option<PathBuf>,
    license_class: Option<String>,
) -> anyhow::Result<()> {
    run_merge_qlora_using(
        None,
        base_shards,
        adapter,
        meta,
        output,
        quantize,
        keep_merged,
        gguf_out,
        llama_cpp,
        license_class,
    )
}

/// [`run_merge_qlora`] with an explicit `MlBackend` plugin. `None` resolves the host's
/// installed backend (the CLI path). Tests pass the freshly built workspace plugin so the
/// user's plugin install is never involved.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_merge_qlora_using(
    plugin: Option<(&str, &vox_plugin_host::LoadedCodePlugin)>,
    base_shards: Vec<PathBuf>,
    adapter: PathBuf,
    meta: PathBuf,
    output: PathBuf,
    quantize: Option<String>,
    keep_merged: bool,
    gguf_out: Option<PathBuf>,
    llama_cpp: Option<PathBuf>,
    license_class: Option<String>,
) -> anyhow::Result<()> {
    // clap's `requires = "gguf_out"` on --llama-cpp covers only that
    // direction; --gguf-out without --llama-cpp must be rejected here.
    if gguf_out.is_some() && llama_cpp.is_none() {
        anyhow::bail!("--gguf-out requires --llama-cpp <checkout dir>");
    }
    // The converter needs the recombined directory that --keep-merged
    // preserves; force it on rather than making the user pass both.
    let keep_merged = keep_merged || gguf_out.is_some();
    if base_shards.is_empty() {
        anyhow::bail!("pass at least one `--base-shard` safetensors path");
    }
    for p in &base_shards {
        if !p.is_file() {
            anyhow::bail!("base shard not found: {}", p.display());
        }
    }
    if !adapter.is_file() {
        anyhow::bail!("adapter not found: {}", adapter.display());
    }
    if adapter
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("bin"))
    {
        anyhow::bail!("{MERGE_QLORA_REJECTS_BURN_BIN}");
    }
    if !meta.is_file() {
        anyhow::bail!("meta JSON not found: {}", meta.display());
    }

    // Parse v3 manifest (validate it's readable before dispatching to plugin).
    let raw = read_utf8_path_capped(&meta).with_context(|| format!("read {}", meta.display()))?;
    let manifest: PopuliAdapterManifestV3 = serde_json::from_str(&raw)
        .with_context(|| format!("parse adapter manifest v3 from {}", meta.display()))?;

    // Ensure adapter_manifest.json exists next to the adapter .safetensors so
    // the plugin can find it. If the user pointed --meta at a file in the adapter
    // dir with a different name, copy it as adapter_manifest.json.
    let adapter_dir = adapter
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let canonical_manifest = adapter_dir.join("adapter_manifest.json");
    if meta.canonicalize().ok() != canonical_manifest.canonicalize().ok() {
        std::fs::write(&canonical_manifest, &raw)
            .with_context(|| format!("write {}", canonical_manifest.display()))?;
    }

    // Use the parent directory of the first shard as the base model directory.
    let base_dir = base_shards[0]
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| std::path::PathBuf::from("."));

    // Dispatch to the MlBackend plugin this host should use (CUDA on an NVIDIA
    // host, Metal on a Mac, CPU otherwise) — see vox_populi::mens::select_mens_backend.
    let result = (|| -> anyhow::Result<()> {
        let (plugin_id, plugin) = match plugin {
            Some(p) => p,
            None => {
                let plugin_id = vox_populi::mens::select_mens_backend(
                    vox_populi::mens::DeviceKind::Best,
                    &vox_plugin_host::probe(),
                );
                let plugin = vox_plugin_host::cached_code_plugin(plugin_id).with_context(|| {
                    format!("{plugin_id} plugin not found — install vox-plugin-{plugin_id}")
                })?;
                (plugin_id, plugin)
            }
        };
        let backend = plugin
            .plugin
            .as_ml_backend()
            .into_option()
            .ok_or_else(|| anyhow::anyhow!("{plugin_id} plugin does not provide MlBackend"))?;
        backend
            .merge_adapter(
                base_dir.to_string_lossy().as_ref().into(),
                adapter.to_string_lossy().as_ref().into(),
                output.to_string_lossy().as_ref().into(),
            )
            .into_result()
            .map_err(|e| anyhow::anyhow!("merge_adapter: {e}"))
    })();

    result?;

    eprintln!("Wrote merged tensors (subset) to {}", output.display());
    let base = manifest
        .base_model
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("unknown");
    let handoff = vox_populi::mens::tensor::external_serving_handoff::ExternalServingHandoffV1::merged_qlora_subset(
        &output,
        base,
        None,
    );
    let handoff_dir = output
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    if let Err(e) =
        vox_populi::mens::tensor::external_serving_handoff::write_handoff(&handoff_dir, &handoff)
    {
        tracing::warn!("external_serving_handoff_v1.json not written: {e}");
    } else {
        eprintln!(
            "Wrote {}",
            handoff_dir
                .join("external_serving_handoff_v1.json")
                .display()
        );
    }

    // Optional: recombine the merged subset over the full base weights,
    // optionally quantize (vox's own mixture) and/or export a llama.cpp
    // GGUF. `output` is the merged-subset FILE; `base_dir` is the directory
    // holding the base model (config.json + shards), derived above as the
    // parent of the first `--base-shard`.
    if needs_recombine(&quantize, &gguf_out, keep_merged) {
        let out_parent = output
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        // recombine writes <recombined>/model.safetensors (or sharded
        // model-*.safetensors + index, for large bases) + copies base config.json
        let recombined = out_parent.join("recombined_full");
        // Clear any stale recombined dir so a prior sharded run's
        // model.safetensors.index.json can't mislead the reader.
        let _ = std::fs::remove_dir_all(&recombined);
        vox_quantize::recombine::recombine_hf_causal_lm(&base_dir, &output, &recombined)
            .with_context(|| format!("recombine_hf_causal_lm over base {}", base_dir.display()))?;

        // Auto-export HuggingFace/PEFT-compatible adapter under <run_dir>/peft/ when
        // Candle adapter + manifest exist alongside the run dir or passed inputs.
        let peft_adapter = if out_parent
            .join("candle_qlora_adapter.safetensors")
            .is_file()
        {
            out_parent.join("candle_qlora_adapter.safetensors")
        } else {
            adapter.clone()
        };
        let peft_meta = if out_parent.join("adapter_manifest.json").is_file() {
            out_parent.join("adapter_manifest.json")
        } else {
            meta.clone()
        };
        if peft_adapter.is_file() && peft_meta.is_file() {
            let strip_lm = should_strip_language_model_prefix(&recombined);
            let peft_dir = out_parent.join("peft");
            let outcome = vox_populi::mens::peft_export::export_peft_from_candle(
                &peft_adapter,
                &peft_meta,
                &peft_dir,
                strip_lm,
            )
            .with_context(|| format!("export PEFT adapter -> {}", peft_dir.display()))?;
            println!(
                "Exported PEFT adapter -> {} (base={}, target_modules={}, use_rslora={}, strip_language_model_prefix={})",
                peft_dir.display(),
                outcome.base_model_name_or_path,
                outcome.target_modules.len(),
                outcome.use_rslora,
                strip_lm
            );
        }

        if keep_merged {
            for f in ["chat_template.jinja", "special_tokens_map.json"] {
                let dst = recombined.join(f);
                let src = out_parent.join(f);
                if !dst.exists() && src.is_file() {
                    std::fs::copy(&src, &dst)
                        .with_context(|| format!("copy adapter {f} into recombined_full"))?;
                }
            }
        }

        if let Some(mixture_str) = quantize.as_deref() {
            let mixture = crate::commands::quantize::parse_mixture(mixture_str)?;
            let q_out = out_parent.join("quantized");
            // Clear any stale quantized dir from a prior run before reuse.
            let _ = std::fs::remove_dir_all(&q_out);
            let report = crate::commands::quantize::quantize_checked(
                &vox_quantize::QuantizeRequest {
                    input_dir: recombined.clone(),
                    output_dir: q_out.clone(),
                    mixture,
                    verify: true,
                    device: vox_quantize::DevicePref::Auto, // GPU when available
                },
                mixture_str,
                None,
            )
            .with_context(|| "quantize recombined model")?;
            println!(
                "Quantized merged model -> {} ({:.2}x)",
                q_out.display(),
                report.compression_ratio
            );
        }

        // License resolution only matters for the Ollama Modelfile lane
        // (`--keep-merged`), so only resolve (and only hard-error) there —
        // never make `--quantize`/`--gguf-out` alone depend on it.
        let resolved_license = if keep_merged {
            let workspace_root = vox_corpus::training::contract::find_workspace_root();
            Some(
                vox_populi::mens::tensor::spoke_base_resolver::resolve_license_class(
                    workspace_root.as_deref(),
                    Some(base),
                    license_class.clone(),
                )?,
            )
        } else {
            None
        };
        finish_recombined(
            &recombined,
            &base_dir,
            keep_merged,
            resolved_license.as_ref().map(|(lic, _)| lic.as_str()),
        )?;

        if let (Some(gguf_out), Some(llama_cpp)) = (gguf_out.as_deref(), llama_cpp.as_deref()) {
            // llama-quantize's k-quant names are the uppercase spelling of
            // vox's own --quantize mixture names (q4_k_m -> Q4_K_M); default
            // to Q4_K_M when --quantize was not passed.
            let quant = quantize
                .as_deref()
                .map(str::to_uppercase)
                .unwrap_or_else(|| "Q4_K_M".to_string());
            run_llama_cpp_lane(llama_cpp, &recombined, gguf_out, &quant)?;
        }
    }

    Ok(())
}

/// Runs the llama.cpp GGUF lane end to end: locate the converter and
/// quantizer, run both subprocesses, and clean up the f16 intermediate on
/// success (left in place on failure so a retry can resume at quantize).
fn run_llama_cpp_lane(
    llama_cpp: &Path,
    merged_dir: &Path,
    gguf_out: &Path,
    quant: &str,
) -> anyhow::Result<()> {
    let converter = llama_cpp.join("convert_hf_to_gguf.py");
    if !converter.is_file() {
        anyhow::bail!(
            "--llama-cpp checkout is missing convert_hf_to_gguf.py: checked {}",
            converter.display()
        );
    }
    let quantizer = llama_cpp.join("build/bin/llama-quantize");
    if !quantizer.is_file() {
        anyhow::bail!(
            "--llama-cpp checkout is missing the built llama-quantize binary: checked {}",
            quantizer.display()
        );
    }

    let (convert_argv, quantize_argv) = llama_cpp_commands(llama_cpp, merged_dir, gguf_out, quant);
    let intermediate = gguf_out.with_extension("f16.gguf");

    let status = std::process::Command::new(&convert_argv[0])
        .args(&convert_argv[1..])
        .status()
        .with_context(|| format!("spawn {}", convert_argv[0]))?;
    if !status.success() {
        anyhow::bail!("convert_hf_to_gguf.py failed (status {status})");
    }

    let status = std::process::Command::new(&quantize_argv[0])
        .args(&quantize_argv[1..])
        .status()
        .with_context(|| format!("spawn {}", quantize_argv[0]))?;
    if !status.success() {
        anyhow::bail!("llama-quantize failed (status {status})");
    }

    let _ = std::fs::remove_file(&intermediate);
    println!("Wrote GGUF -> {}", gguf_out.display());
    Ok(())
}

/// Modelfile for a merged checkpoint. `FROM .` imports the SafeTensors
/// directory itself, so `ollama create` runs its own conversion.
///
/// Applies only to base architectures Ollama's converter supports (llama,
/// gemma2). Qwen3 bases are rejected by `ollama create` with
/// `unsupported architecture "Qwen3ForCausalLM"` and go through the
/// llama.cpp lane instead. This renderer does not gate on architecture:
/// Ollama's enumeration is upstream and a hardcoded copy would rot.
///
/// No `ADAPTER` directive: Ollama's safetensors adapter converter covers
/// llama and gemma2 bases only — merged weights are the supported route.
const OLLAMA_CANONICAL_VOX_SYSTEM: &str = r#"You are a Vox programming language expert and code generation assistant. Vox is an AI-native, full-stack language that compiles to native Rust and TypeScript.

## Rules
- Brace-delimited blocks, no semicolons, no significant indentation. Comments are `//` and `///`.
- Return types use `to`: `fn name(p: T) to U { ... }`. Never `->` for returns (`->` appears only in `state_machine` transitions).
- No null: use `Option[T]`, `Result[T]` (or `Result[T, E]` at API boundaries), and tagged unions.
- `let x = expr`, `let mut x = expr`, `return expr`, `if c { } else { }`, `for x in xs { }`, `match e { Variant(f) => body }`.
- Operators are `and`, `or`, `not`, `is`, `is not`.

## Declarations (bare keywords)
- `type Name { field: T }`, `type Name = | A | B(field: T)`
- `table Name { field: T }`, `query name(p: T) to U { }`, `mutation name(p: T) to U { }`, `server name(p: T) to U { }`
- `tool "name: description" name(p: T) to U { }`, `resource "uri" "description" name() to U { }`
- `component Name() { view: column() { text() { "{x}" } } }`
- `actor Name { on handler(p: T) to U { } }`, `spawn(Name)`
- `workflow name(p: T) to Result[U] { }` calling `activity name(p: T) to Result[U] { }`
- `routes { "/" to Home }`, `state_machine Name { state A state B on Ev() from A -> B }`, `import module.name`
- Modifiers: `@test`, `@pure`, `@uses(net)`, `@scheduled("1h")`, `@auth(scheme: bearer)`, `@deprecated`, `@durable`."#;

#[must_use]
fn should_strip_language_model_prefix(recombined_dir: &Path) -> bool {
    let Ok(raw) = std::fs::read_to_string(recombined_dir.join("config.json")) else {
        return false;
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return false;
    };
    let model_type = val.get("model_type").and_then(|v| v.as_str()).unwrap_or("");
    let arch_match = val
        .get("architectures")
        .and_then(|v| v.as_array())
        .is_some_and(|arr| arr.iter().any(|a| a.as_str() == Some("Qwen3_5ForCausalLM")));
    model_type == "qwen3_5_text" || arch_match
}

#[must_use]
pub fn render_ollama_modelfile(num_ctx: usize, license: &str) -> String {
    let mut s = String::from("FROM .\n");
    s.push_str(&format!("PARAMETER num_ctx {num_ctx}\n"));
    // Must match training's prompt_format "qwen_chatml_im_start"
    // (vox_populi::mens::tensor::external_serving_handoff); a mismatch serves
    // the model off-distribution.
    s.push_str(
        "TEMPLATE \"\"\"{{ if .System }}<|im_start|>system\n{{ .System }}<|im_end|>\n{{ end }}\
         <|im_start|>user\n{{ .Prompt }}<|im_end|>\n<|im_start|>assistant\n\"\"\"\n",
    );
    s.push_str(&format!(
        "SYSTEM \"\"\"{OLLAMA_CANONICAL_VOX_SYSTEM}\"\"\"\n"
    ));
    s.push_str(&format!("LICENSE \"\"\"{license}\"\"\"\n"));
    s
}

/// Whether `run_merge_qlora` must produce `recombined_full/` at all.
///
/// --gguf-out needs the recombined directory even without --quantize, since
/// llama.cpp does its own quantization downstream. --keep-merged alone (the
/// pure-Ollama lane, where `ollama create -q` does its own quantizing) also
/// needs it -- without this arm, `merge-qlora --keep-merged` with neither
/// --quantize nor --gguf-out silently kept nothing, despite --keep-merged's
/// own help text promising a kept directory.
///
/// Extracted so the gate is testable without a real base checkpoint, adapter,
/// or ML backend plugin.
#[must_use]
fn needs_recombine(
    quantize: &Option<String>,
    gguf_out: &Option<PathBuf>,
    keep_merged: bool,
) -> bool {
    quantize.is_some() || gguf_out.is_some() || keep_merged
}

/// Post-quantize disposition of `recombined_full/`. With `keep_merged`, copy
/// the tokenizer files Ollama's converter needs and write a Modelfile beside
/// the weights; without it, delete the directory as before.
///
/// Extracted from the body of `run_merge_qlora` so the keep-vs-delete
/// decision is testable without a real base checkpoint and adapter.
fn finish_recombined(
    recombined: &std::path::Path,
    base_dir: &std::path::Path,
    keep_merged: bool,
    resolved_license: Option<&str>,
) -> anyhow::Result<()> {
    if !keep_merged {
        let _ = std::fs::remove_dir_all(recombined);
        return Ok(());
    }
    for f in [
        "tokenizer.json",
        "tokenizer_config.json",
        "special_tokens_map.json",
        "generation_config.json",
        "chat_template.jinja",
    ] {
        let src = base_dir.join(f);
        let dst = recombined.join(f);
        if src.exists() && !dst.exists() {
            std::fs::copy(&src, &dst).with_context(|| format!("copy {f} into recombined_full"))?;
        }
    }
    // `run_merge_qlora` always resolves (and hard-errors on failure) before
    // calling this with `keep_merged: true` — a `None` here means a caller
    // skipped that resolution, which is a bug at the call site, not something
    // to paper over with a default license.
    let license = resolved_license.ok_or_else(|| {
        anyhow::anyhow!("finish_recombined: keep_merged requires a resolved license")
    })?;
    std::fs::write(
        recombined.join("Modelfile"),
        render_ollama_modelfile(8192, license),
    )
    .context("write Modelfile")?;
    println!(
        "Merged model kept at {} — for a llama/gemma2 base, publish with:\n  cd {} && ollama create -q q4_K_M <name> -f Modelfile\nFor Qwen3 / Qwen3.5 / Qwen3.8 bases, use `vox mens merge-qlora --gguf-out <file> --llama-cpp <dir>` when `ollama create` does not support the architecture.",
        recombined.display(),
        recombined.display()
    );
    Ok(())
}

/// The two argv vectors for the llama.cpp GGUF lane: convert the merged
/// SafeTensors *directory* to an f16 gguf, then quantize that intermediate
/// to `quant`.
///
/// This lane exists because `ollama create` refuses Qwen3ForCausalLM (MENS's
/// default base) and its --experimental converter cannot emit k-quants. For
/// llama/gemma2 bases the Ollama lane is cheaper; see `--keep-merged`.
///
/// `convert_hf_to_gguf.py` is llama.cpp's own script, invoked as a
/// third-party tool. AGENTS.md's VoxScript-first rule bans glue *we author*;
/// it does not require reimplementing someone else's converter.
#[must_use]
pub fn llama_cpp_commands(
    llama_cpp: &Path,
    merged_dir: &Path,
    gguf_out: &Path,
    quant: &str,
) -> (Vec<String>, Vec<String>) {
    let intermediate = gguf_out.with_extension("f16.gguf");
    let convert = vec![
        "python3".to_string(),
        llama_cpp
            .join("convert_hf_to_gguf.py")
            .display()
            .to_string(),
        merged_dir.display().to_string(),
        "--outfile".to_string(),
        intermediate.display().to_string(),
        "--outtype".to_string(),
        "f16".to_string(),
    ];
    let quantize = vec![
        llama_cpp
            .join("build/bin/llama-quantize")
            .display()
            .to_string(),
        intermediate.display().to_string(),
        gguf_out.display().to_string(),
        quant.to_string(),
    ];
    (convert, quantize)
}

#[cfg(test)]
mod gguf_lane_tests {
    use super::*;

    /// Catches: pointing the converter at the merged .safetensors FILE
    /// instead of the directory. convert_hf_to_gguf.py takes a model
    /// directory (it reads config.json and the tokenizer beside the
    /// weights); handed a file it exits with a usage error that reads like
    /// a missing dependency.
    #[test]
    fn the_converter_is_given_the_directory_and_the_quantizer_the_file() {
        let (convert, quantize) = llama_cpp_commands(
            std::path::Path::new("/opt/llama.cpp"),
            std::path::Path::new("/tmp/merged/recombined_full"),
            std::path::Path::new("/tmp/out/model-q4_k_m.gguf"),
            "Q4_K_M",
        );
        assert!(
            convert.iter().any(|a| a == "/tmp/merged/recombined_full"),
            "converter must take the model directory: {convert:?}"
        );
        assert!(
            convert.iter().any(|a| a.ends_with("convert_hf_to_gguf.py")),
            "{convert:?}"
        );
        assert!(
            !convert.iter().any(|a| a.ends_with(".safetensors")),
            "the converter takes a directory, never a weights file: {convert:?}"
        );

        assert!(
            quantize.iter().any(|a| a.ends_with("llama-quantize")),
            "{quantize:?}"
        );
        assert!(
            quantize.last().is_some_and(|a| a == "Q4_K_M"),
            "llama-quantize takes the type as its LAST argument: {quantize:?}"
        );
    }

    /// Catches: emitting the f16 intermediate at the final --gguf-out path.
    /// llama-quantize reads one gguf and writes another; if both are the
    /// same path it truncates its own input and produces a corrupt file
    /// with a zero exit status on some builds.
    #[test]
    fn the_intermediate_and_the_final_gguf_are_different_paths() {
        let (convert, quantize) = llama_cpp_commands(
            std::path::Path::new("/opt/llama.cpp"),
            std::path::Path::new("/tmp/merged/recombined_full"),
            std::path::Path::new("/tmp/out/model-q4_k_m.gguf"),
            "Q4_K_M",
        );
        let intermediate = convert
            .iter()
            .find(|a| a.ends_with(".gguf"))
            .expect("converter writes a gguf: {convert:?}");
        assert_ne!(
            intermediate.as_str(),
            "/tmp/out/model-q4_k_m.gguf",
            "the f16 intermediate must not be the final output path"
        );
        assert!(
            quantize.iter().any(|a| a == intermediate),
            "llama-quantize must read the intermediate the converter wrote: {quantize:?}"
        );
    }
}

#[cfg(test)]
mod ollama_publish_tests {
    use super::*;

    /// Catches: emitting `FROM model.safetensors` or `FROM <abs path>`.
    /// `ollama create` converts a *directory*; a file path is rejected, and
    /// an absolute path breaks the moment the run dir is copied anywhere.
    #[test]
    fn modelfile_imports_the_directory_relatively() {
        let m = render_ollama_modelfile(8192, "apache-2.0");
        assert!(m.starts_with("FROM .\n"), "got: {m}");
        assert!(m.contains("PARAMETER num_ctx 8192"), "got: {m}");
    }

    /// Catches: dropping the TEMPLATE. MENS trains with prompt_format
    /// "qwen_chatml_im_start" (external_serving_handoff.rs:40); a Modelfile
    /// without the matching ChatML template serves the model
    /// off-distribution, which looks like a bad checkpoint rather than a
    /// bad Modelfile.
    #[test]
    fn modelfile_template_matches_the_training_prompt_format() {
        let m = render_ollama_modelfile(8192, "apache-2.0");
        assert!(m.contains("<|im_start|>"), "got: {m}");
        assert!(m.contains("<|im_end|>"), "got: {m}");
    }

    /// Catches: emitting an ADAPTER directive. Ollama's safetensors adapter
    /// converter handles base architectures llama and gemma2 only, and it
    /// would fail on a LoRA adapter regardless of the merged-weight route
    /// this Modelfile describes.
    #[test]
    fn modelfile_emits_no_adapter_directive() {
        let m = render_ollama_modelfile(8192, "apache-2.0");
        assert!(!m.contains("ADAPTER"), "got: {m}");
    }

    /// Catches: reverting the gate to `quantize.is_some() || gguf_out.is_some()`
    /// (dropping the `|| keep_merged` arm this fix adds), which makes
    /// `merge-qlora --keep-merged` alone -- the natural invocation for the
    /// pure-Ollama lane, where Ollama does its own quantizing via
    /// `ollama create -q` -- silently keep nothing despite --keep-merged's
    /// own help text promising a kept directory.
    #[test]
    fn keep_merged_alone_still_needs_recombine() {
        assert!(
            needs_recombine(&None, &None, true),
            "--keep-merged with neither --quantize nor --gguf-out must still recombine"
        );
        assert!(!needs_recombine(&None, &None, false));
        assert!(needs_recombine(&Some("q4_k_m".to_string()), &None, false));
        assert!(needs_recombine(
            &None,
            &Some(std::path::PathBuf::from("/tmp/out.gguf")),
            false
        ));
    }

    /// Catches: reverting `if keep_merged { .. } else { remove_dir_all }` at
    /// :219 back to an unconditional delete -- i.e. undoing this entire
    /// feature. The three renderer tests above are all pure string checks
    /// and stay green against that revert, so without this one the task has
    /// no regression guard at all.
    ///
    /// Drives the gated block directly rather than through run_merge_qlora,
    /// which needs a real base checkpoint and an adapter.
    #[test]
    fn keep_merged_leaves_the_recombined_directory_and_its_modelfile_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let recombined = dir.path().join("recombined_full");
        std::fs::create_dir_all(&recombined).unwrap();
        std::fs::write(recombined.join("model.safetensors"), b"stub").unwrap();

        finish_recombined(&recombined, dir.path(), true, Some("apache-2.0")).unwrap();
        assert!(
            recombined.join("model.safetensors").is_file(),
            "--keep-merged must keep the merged artifact; it was deleted"
        );
        assert!(
            recombined.join("Modelfile").is_file(),
            "--keep-merged must write a Modelfile next to the weights"
        );

        finish_recombined(&recombined, dir.path(), false, None).unwrap();
        assert!(
            !recombined.exists(),
            "without --keep-merged the recombined dir is still deleted"
        );
    }

    #[test]
    fn modelfile_includes_canonical_vox_system_prompt_without_retired_syntax() {
        let m = render_ollama_modelfile(8192, "apache-2.0");
        assert!(m.contains("SYSTEM \"\"\""), "got: {m}");
        assert!(m.contains("fn name(p: T) to U"), "got: {m}");
        assert!(m.contains("table Name"), "got: {m}");
        assert!(m.contains("component Name()"), "got: {m}");
        assert!(!m.contains("@table"), "retired syntax leaked: {m}");
        assert!(!m.contains("@component"), "retired syntax leaked: {m}");
    }

    #[test]
    fn finish_recombined_copies_chat_template_and_special_tokens_map_idempotently() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("base");
        let recombined = dir.path().join("recombined_full");
        std::fs::create_dir_all(&base).unwrap();
        std::fs::create_dir_all(&recombined).unwrap();
        std::fs::write(
            base.join("chat_template.jinja"),
            "{% for m in messages %}{% endfor %}",
        )
        .unwrap();
        std::fs::write(base.join("special_tokens_map.json"), "{}").unwrap();

        finish_recombined(&recombined, &base, true, Some("apache-2.0")).unwrap();
        assert!(recombined.join("chat_template.jinja").is_file());
        assert!(recombined.join("special_tokens_map.json").is_file());
        // Calling a second time must not error when destination already exists.
        finish_recombined(&recombined, &base, true, Some("apache-2.0")).unwrap();
    }

    #[test]
    fn strip_language_model_prefix_matches_qwen35_text_and_arch() {
        let dir = tempfile::tempdir().unwrap();
        let d1 = dir.path().join("q35");
        let d2 = dir.path().join("q35_arch");
        let d3 = dir.path().join("q3");
        std::fs::create_dir_all(&d1).unwrap();
        std::fs::create_dir_all(&d2).unwrap();
        std::fs::create_dir_all(&d3).unwrap();
        std::fs::write(d1.join("config.json"), r#"{"model_type":"qwen3_5_text"}"#).unwrap();
        std::fs::write(
            d2.join("config.json"),
            r#"{"architectures":["Qwen3_5ForCausalLM"]}"#,
        )
        .unwrap();
        std::fs::write(d3.join("config.json"), r#"{"model_type":"qwen3"}"#).unwrap();
        assert!(should_strip_language_model_prefix(&d1));
        assert!(should_strip_language_model_prefix(&d2));
        assert!(!should_strip_language_model_prefix(&d3));
    }
}

#[cfg(test)]
mod merge_dora_tests {
    use super::*;

    #[test]
    fn merge_dora_refuses_a_plain_lora_manifest_and_reads_the_dora_flag() {
        assert!(manifest_is_dora(r#"{"use_dora":true}"#).unwrap());
        assert!(!manifest_is_dora(r#"{"format":"x"}"#).unwrap());
        let dir = tempfile::tempdir().unwrap();
        let meta = dir.path().join("adapter_manifest.json");
        std::fs::write(&meta, r#"{"use_dora":false}"#).unwrap();
        let err = run_merge_dora(
            vec![],
            dir.path().join("a.safetensors"),
            meta,
            dir.path().join("o"),
        )
        .unwrap_err();
        assert!(err.to_string().contains("not a DoRA adapter"), "{err}");
    }
}
