//! Machine-readable serving handoff (`contracts/eval/external-serving-handoff.schema.json`).

use std::path::Path;

use serde::Serialize;

/// Payload for `schema` = `vox_external_serving_handoff_v1`.
#[derive(Debug, Clone, Serialize)]
pub struct ExternalServingHandoffV1 {
    pub schema: &'static str,
    pub schema_version: i32,
    pub backend_family: &'static str,
    pub base_model: String,
    pub tokenizer_source: String,
    pub artifact_dir: String,
    pub prompt_format: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adapter_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub openai_base_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_engine_versions: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub training_base_precision: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub serving_precision_rule: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub banned_quant_tiers: Option<Vec<String>>,
}

impl ExternalServingHandoffV1 {
    const SCHEMA: &'static str = "vox_external_serving_handoff_v1";

    /// After Candle QLoRA training: serve locally with `vox mens serve --model <artifact_dir>`.
    #[must_use]
    pub fn schola_training_run(run_dir: &Path, base_model: &str, adapter_filename: &str) -> Self {
        let tok = run_dir.join("tokenizer.json");
        Self {
            schema: Self::SCHEMA,
            schema_version: 1,
            backend_family: "openai-compatible",
            base_model: base_model.to_string(),
            tokenizer_source: tok.display().to_string(),
            artifact_dir: run_dir.display().to_string(),
            prompt_format: "qwen_chatml_im_start".to_string(),
            adapter_path: Some(adapter_filename.to_string()),
            openai_base_url: None,
            notes: Some(
                "Local: vox mens serve --model <artifact_dir> (requires a vox-ml-cli build with --features execution-api). Routes: POST /generate, /v1/generate, /v1/completions, /v1/chat/completions; GET /health, /ready, /v1/models. This server does NOT speak the Ollama HTTP API, so POPULI_URL/OLLAMA_URL clients will not interoperate with it."
                    .to_string(),
            ),
            min_engine_versions: None,
            training_base_precision: None,
            serving_precision_rule: None,
            banned_quant_tiers: None,
        }
    }

    /// After merge-qlora: merged safetensors subset for external HF / vLLM / Ollama import workflows.
    #[must_use]
    pub fn merged_qlora_subset(
        merged_shard_path: &Path,
        base_model: &str,
        tokenizer_hint: Option<&str>,
    ) -> Self {
        let parent = merged_shard_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| Path::new(".").to_path_buf());
        let tok = tokenizer_hint
            .map(String::from)
            .unwrap_or_else(|| "tokenizer.json from original training run directory".to_string());
        Self {
            schema: Self::SCHEMA,
            schema_version: 1,
            backend_family: "other",
            base_model: base_model.to_string(),
            tokenizer_source: tok,
            artifact_dir: parent.display().to_string(),
            prompt_format: "qwen_chatml_im_start".to_string(),
            adapter_path: Some(merged_shard_path.display().to_string()),
            openai_base_url: None,
            notes: Some(
                "Merged f32 subset shard(s); not loaded by vox mens serve. Use vLLM, HF Transformers, or import paths documented in mens-serving-ssot.md."
                    .to_string(),
            ),
            min_engine_versions: None,
            training_base_precision: None,
            serving_precision_rule: None,
            banned_quant_tiers: None,
        }
    }

    /// For a Hugging Face Hub staged bundle (adapter or merged CausalLM + PEFT/Candle artifacts).
    #[must_use]
    pub fn hub_bundle(
        repo_id: &str,
        base_model: &str,
        adapter_path: Option<&str>,
        is_merged: bool,
    ) -> Self {
        let peft_note = if is_merged {
            "Merged CausalLM weights at repo root (plus peft/ LoRA and candle_qlora_adapter.safetensors)."
        } else {
            "PEFT LoRA at repo root (adapter_config.json + adapter_model.safetensors) alongside candle_qlora_adapter.safetensors."
        };
        Self {
            schema: Self::SCHEMA,
            schema_version: 1,
            backend_family: "openai-compatible",
            base_model: base_model.to_string(),
            tokenizer_source: "tokenizer.json".to_string(),
            artifact_dir: repo_id.to_string(),
            prompt_format: "qwen_chatml_im_start".to_string(),
            adapter_path: adapter_path.map(ToString::to_string),
            openai_base_url: Some("https://router.huggingface.co/v1".to_string()),
            notes: Some(format!(
                "{peft_note} Remote OpenAI-compatible inference via HF Router (POST /v1/chat/completions, GET /v1/models). Local: vox mens serve --model <dir> (POST /generate, /v1/generate, /v1/completions, /v1/chat/completions; GET /health, /ready, /v1/models). Does NOT speak the Ollama HTTP API."
            )),
            min_engine_versions: None,
            training_base_precision: None,
            serving_precision_rule: None,
            banned_quant_tiers: None,
        }
    }

    /// Attach Dec 2026 serving precision & minimum engine version contract metadata.
    #[must_use]
    pub fn with_precision_contract(
        mut self,
        min_engine_versions: Option<Vec<String>>,
        training_base_precision: Option<String>,
        serving_precision_rule: Option<String>,
        banned_quant_tiers: Option<Vec<String>>,
    ) -> Self {
        self.min_engine_versions = min_engine_versions;
        self.training_base_precision = training_base_precision;
        self.serving_precision_rule = serving_precision_rule;
        self.banned_quant_tiers = banned_quant_tiers;
        self
    }
}

fn parse_semver_tuple(raw: &str) -> Option<(u64, u64, u64)> {
    crate::mens::serving::vllm_lora::parse_hub_semver(raw)
}

/// Validate serving engine, version, quantization tier, and fp16-merge discipline
/// against the Dec 2026 precision & security baselines.
pub fn validate_serving_precision_compat(
    train_precision: &str,
    serving_engine: &str,
    engine_version: &str,
    quant_tier: &str,
    merged_via_fp16: bool,
) -> Result<(), String> {
    let train_norm = train_precision.trim().to_ascii_lowercase();
    let engine_norm = serving_engine.trim().to_ascii_lowercase();
    let quant_norm = quant_tier.trim().to_ascii_lowercase();

    if quant_norm.starts_with("q2_")
        || quant_norm.starts_with("q3_")
        || quant_norm.starts_with("iq1_")
        || quant_norm.starts_with("iq2_")
        || quant_norm.starts_with("iq3_")
        || quant_norm == "q2"
        || quant_norm == "q3"
        || quant_norm == "iq1"
        || quant_norm.contains("affine-2bit")
        || quant_norm.contains("affine_2bit")
        || quant_norm.contains("affine-3bit")
        || quant_norm.contains("affine_3bit")
        || quant_norm == "2-bit"
        || quant_norm == "3-bit"
        || quant_norm == "2bit"
        || quant_norm == "3bit"
    {
        return Err(format!(
            "quant tier '{quant_tier}' is banned (Q2_*/Q3_*/IQ1_*/affine-2bit/3bit causes refusal collapse; minimum allowed is Q4_K_M / Q8_0)"
        ));
    }

    if quant_norm.contains("mxfp4") || train_norm.contains("mxfp4") {
        return Err(format!(
            "mxfp4 fusion is banned ({train_precision} -> {quant_tier}): mxfp4 erodes fine-tuned reasoning"
        ));
    }

    // Natively 4-bit QAT bases must not get NF4 QLoRA on top (double quantization).
    if train_norm.contains("qat_4bit") && train_norm.contains("nf4") {
        return Err(format!(
            "NF4 QLoRA on a natively 4-bit QAT base is banned ({train_precision}): double quantization"
        ));
    }

    let is_vllm = engine_norm == "vllm" || engine_norm.starts_with("vllm");
    let is_sglang = engine_norm == "sglang" || engine_norm.starts_with("sglang");
    let train_is_nf4 = train_norm.contains("nf4");
    let quant_is_incompatible_unmerged_nf4 = matches!(
        quant_norm.as_str(),
        "bf16"
            | "fp16"
            | "bfloat16"
            | "float16"
            | "f16"
            | "nf4"
            | "unmerged_nf4"
            | "fp8"
            | "awq"
            | "gptq"
    ) || quant_norm.contains("fp8")
        || quant_norm.contains("awq")
        || quant_norm.contains("gptq");
    if (is_vllm || is_sglang)
        && !merged_via_fp16
        && train_is_nf4
        && quant_is_incompatible_unmerged_nf4
    {
        return Err(format!(
            "unmerged NF4 adapter on {quant_tier} {serving_engine} base is banned (-33 pp EM cliff); fuse via 16-bit fp16/bf16 first"
        ));
    }

    if is_vllm {
        let ver = parse_semver_tuple(engine_version).ok_or_else(|| {
            format!("invalid vLLM engine_version '{engine_version}'; expected >= 0.35.0")
        })?;
        if ver < (0, 35, 0) {
            return Err(format!(
                "vLLM {engine_version} is below minimum 0.35.0 (CVE-2026-114053 & CVE-2026-151508)"
            ));
        }
    }

    if is_sglang {
        let ver = parse_semver_tuple(engine_version).ok_or_else(|| {
            format!("invalid SGLang engine_version '{engine_version}'; expected >= 1.0.0")
        })?;
        if ver < (1, 0, 0) {
            return Err(format!("SGLang {engine_version} is below minimum 1.0.0"));
        }
    }

    let is_mlx_lm = matches!(
        engine_norm.as_str(),
        "mlx-lm"
            | "mlx_lm"
            | "omlx"
            | "mlx"
            | "mlxlocalserver"
            | "mlx-local-server"
            | "mlx_local_server"
    );
    if is_mlx_lm {
        crate::mens::serving::vllm_lora::validate_mlx_local_server_version(engine_version)
            .map_err(|e| e.to_string())?;
    }

    let is_llama_cpp = engine_norm.contains("llama.cpp")
        || engine_norm.contains("llamacpp")
        || engine_norm == "llama_cpp";
    if is_llama_cpp {
        crate::mens::serving::vllm_lora::validate_llama_cpp_version(engine_version)
            .map_err(|e| e.to_string())?;
    }

    let is_ollama = engine_norm.contains("ollama");
    if is_ollama {
        let ver_norm = engine_version.trim().to_ascii_lowercase();
        let requires_multi_lora_or_grammar =
            [engine_norm.as_str(), ver_norm.as_str(), quant_norm.as_str()]
                .into_iter()
                .any(|s| {
                    s.contains("multi-lora")
                        || s.contains("multi_lora")
                        || s.contains("multilora")
                        || s.contains("lora")
                        || s.contains("grammar")
                });
        if requires_multi_lora_or_grammar {
            return Err(format!(
                "Ollama ({serving_engine} / {engine_version} / {quant_tier}) is fallback-only single-model and cannot serve multi-LoRA or CPU grammar workloads"
            ));
        }
    }

    let is_standalone_quant_merge_tier = quant_norm.contains("gguf")
        || quant_norm.contains("mlx")
        || quant_norm.contains("affine")
        || quant_norm.starts_with("q4")
        || quant_norm.starts_with("q5")
        || quant_norm.starts_with("q6")
        || quant_norm.starts_with("q8")
        || quant_norm.starts_with("iq4")
        || quant_norm.contains("4bit")
        || quant_norm.contains("8bit");
    let is_standalone_quant_engine = is_llama_cpp || is_ollama || is_mlx_lm;
    if !merged_via_fp16 && (is_standalone_quant_merge_tier || is_standalone_quant_engine) {
        return Err(format!(
            "serving standalone quantized GGUF/MLX merge ({serving_engine} / {quant_tier}) requires merged_via_fp16 = true"
        ));
    }

    Ok(())
}

/// Writes `external_serving_handoff_v1.json` into `artifact_dir`.
pub fn write_handoff(
    artifact_dir: &Path,
    handoff: &ExternalServingHandoffV1,
) -> anyhow::Result<()> {
    let p = artifact_dir.join("external_serving_handoff_v1.json");
    let s = serde_json::to_string_pretty(handoff)?;
    std::fs::write(&p, s)?;
    Ok(())
}

#[cfg(test)]
mod handoff_honesty_tests {
    use super::*;

    /// Catches: restoring the `vox-schola serve` / Ollama-route notes string.
    /// This file is machine-readable output consumed by automation, so a
    /// nonexistent binary name in it is a broken contract, not a typo.
    #[test]
    fn handoff_names_no_binary_and_no_route_that_does_not_exist() {
        let schola_json = serde_json::to_string(&ExternalServingHandoffV1::schola_training_run(
            Path::new("/tmp/run"),
            "Qwen/Qwen3.8-27B",
            "candle_qlora_adapter.safetensors",
        ))
        .unwrap();
        for route in ["/v1/chat/completions", "/v1/models", "/health"] {
            assert!(
                schola_json.contains(route),
                "schola_training_run must document implemented route {route}: {schola_json}"
            );
        }
        let cases = [
            schola_json,
            serde_json::to_string(&ExternalServingHandoffV1::merged_qlora_subset(
                Path::new("/tmp/run/merged.safetensors"),
                "Qwen/Qwen3.8-27B",
                None,
            ))
            .unwrap(),
            serde_json::to_string(&ExternalServingHandoffV1::hub_bundle(
                "vox-org/vox-mens-qwen3.8-27b",
                "Qwen/Qwen3.8-27B@37561816e66b5b9153b1b64c10968c18c1e6f4a0",
                Some("peft/adapter_model.safetensors"),
                true,
            ))
            .unwrap(),
        ];
        for json in cases {
            assert!(
                !json.contains("vox-schola"),
                "handoff names a binary this workspace does not build: {json}"
            );
            for phantom in [
                "/api/generate",
                "/api/chat",
                "/api/tags",
                "/api/version",
                "/api/embeddings",
            ] {
                assert!(
                    !json.contains(phantom),
                    "handoff advertises route {phantom}, which ai/serve/mod.rs does not register: {json}"
                );
            }
        }
    }

    #[test]
    fn with_precision_contract_populates_optional_fields_without_breaking_default_none() {
        let base = ExternalServingHandoffV1::schola_training_run(
            Path::new("/tmp/run"),
            "Qwen/Qwen3.5-4B",
            "candle_qlora_adapter.safetensors",
        );
        let base_json = serde_json::to_string(&base).unwrap();
        assert!(!base_json.contains("min_engine_versions"));
        assert!(!base_json.contains("training_base_precision"));
        assert!(!base_json.contains("serving_precision_rule"));
        assert!(!base_json.contains("banned_quant_tiers"));

        let enriched = base.with_precision_contract(
            Some(vec![
                "vllm>=0.35.0".to_string(),
                "sglang>=1.0.0".to_string(),
            ]),
            Some("nf4".to_string()),
            Some("2-step 16-bit dequantize+fuse->affine".to_string()),
            Some(vec![
                "Q2_*".to_string(),
                "Q3_*".to_string(),
                "mxfp4".to_string(),
            ]),
        );
        let enriched_json = serde_json::to_string(&enriched).unwrap();
        assert!(enriched_json.contains("min_engine_versions"));
        assert!(enriched_json.contains("training_base_precision"));
        assert!(enriched_json.contains("serving_precision_rule"));
        assert!(enriched_json.contains("banned_quant_tiers"));
    }

    #[test]
    fn precision_compat_accepts_dec_2026_compliant_configs() {
        assert!(validate_serving_precision_compat("nf4", "vllm", "0.35.0", "bf16", true).is_ok());
        assert!(validate_serving_precision_compat("nf4", "sglang", "1.0.0", "fp16", true).is_ok());
        assert!(
            validate_serving_precision_compat("nf4", "mlx-lm", "0.32.2", "affine-4bit", true)
                .is_ok()
        );
        assert!(
            validate_serving_precision_compat("nf4", "oMLX", "0.32.5", "affine-4bit", true).is_ok()
        );
        assert!(
            validate_serving_precision_compat("nf4", "llama.cpp", "PR #18993", "Q4_K_M", true)
                .is_ok()
        );
        assert!(
            validate_serving_precision_compat("nf4", "llama.cpp", "PR #18993", "Q8_0", true)
                .is_ok()
        );
        assert!(
            validate_serving_precision_compat("nf4", "CandleNative", "v2", "nf4", false).is_ok()
        );
        assert!(
            validate_serving_precision_compat("nf4", "ollama", "0.5.0", "Q4_K_M", true).is_ok()
        );
    }

    #[test]
    fn precision_compat_rejects_nf4_qlora_on_qat_base() {
        assert!(
            validate_serving_precision_compat("qat_4bit+nf4", "vllm", "0.35.0", "bf16", true)
                .is_err()
        );
        assert!(
            validate_serving_precision_compat("qat_4bit", "vllm", "0.35.0", "bf16", true).is_ok()
        );
    }

    #[test]
    fn precision_compat_rejects_banned_quants_versions_and_unmerged_paths() {
        // Q2_* / Q3_* refusal collapse
        let err_q2 =
            validate_serving_precision_compat("nf4", "llama.cpp", "PR #18993", "Q2_K", true)
                .unwrap_err();
        assert!(err_q2.contains("refusal collapse"), "{err_q2}");
        let err_q3 =
            validate_serving_precision_compat("nf4", "llama.cpp", "PR #18993", "Q3_K_M", true)
                .unwrap_err();
        assert!(err_q3.contains("refusal collapse"), "{err_q3}");

        // mxfp4 erodes fine-tuned reasoning
        let err_mxfp4 =
            validate_serving_precision_compat("nf4", "oMLX", "0.32.5", "mxfp4", true).unwrap_err();
        assert!(err_mxfp4.contains("mxfp4"), "{err_mxfp4}");

        // Unmerged NF4 on BF16/FP16 vLLM/SGLang (-33 pp EM cliff)
        let err_vllm_nf4 =
            validate_serving_precision_compat("nf4", "vllm", "0.35.0", "bf16", false).unwrap_err();
        assert!(err_vllm_nf4.contains("-33 pp EM cliff"), "{err_vllm_nf4}");
        let err_sglang_nf4 =
            validate_serving_precision_compat("nf4", "sglang", "1.0.0", "fp16", false).unwrap_err();
        assert!(
            err_sglang_nf4.contains("-33 pp EM cliff"),
            "{err_sglang_nf4}"
        );

        // Minimum engine versions
        assert!(validate_serving_precision_compat("nf4", "vllm", "0.34.9", "bf16", true).is_err());
        assert!(validate_serving_precision_compat("nf4", "sglang", "0.9.9", "bf16", true).is_err());
        assert!(
            validate_serving_precision_compat("nf4", "mlx-lm", "0.31.0", "affine-4bit", true)
                .is_err()
        );
        assert!(
            validate_serving_precision_compat("nf4", "mlx-lm", "0.32.1", "affine-4bit", true)
                .is_err()
        );

        // Ollama when multi-LoRA or grammar required
        assert!(
            validate_serving_precision_compat("nf4", "ollama-multi-lora", "0.5.0", "Q4_K_M", true)
                .is_err()
        );
        assert!(
            validate_serving_precision_compat("nf4", "ollama", "0.5.0", "Q4_K_M+grammar", true)
                .is_err()
        );

        // Standalone quantized GGUF/MLX merges require merged_via_fp16
        assert!(
            validate_serving_precision_compat("nf4", "llama.cpp", "PR #18993", "Q4_K_M", false)
                .is_err()
        );
        assert!(
            validate_serving_precision_compat("nf4", "mlx-lm", "0.32.2", "affine-4bit", false)
                .is_err()
        );

        // WR-R3-07 regressions: pre-release/trailing-dot semver, IQ1/affine-2bit/3bit,
        // MlxLocalServer, llama.cpp versions, and unmerged NF4 on fp8/awq/gptq.
        assert!(
            validate_serving_precision_compat("nf4", "vllm", "0.35.0-rc1", "bf16", true).is_err()
        );
        assert!(validate_serving_precision_compat("nf4", "vllm", "0.35.0.", "bf16", true).is_err());
        assert!(validate_serving_precision_compat("nf4", "vllm", "0.35.0", "fp8", false).is_err());
        assert!(validate_serving_precision_compat("nf4", "vllm", "0.35.0", "awq", false).is_err());
        assert!(
            validate_serving_precision_compat("nf4", "sglang", "1.0.0", "gptq", false).is_err()
        );
        assert!(
            validate_serving_precision_compat("nf4", "llama.cpp", "b4500", "IQ1_M", true).is_err()
        );
        assert!(
            validate_serving_precision_compat(
                "nf4",
                "MlxLocalServer",
                "0.32.2",
                "affine-2bit",
                true
            )
            .is_err()
        );
        assert!(
            validate_serving_precision_compat(
                "nf4",
                "MlxLocalServer",
                "0.32.2",
                "affine-3bit",
                true
            )
            .is_err()
        );
        assert!(
            validate_serving_precision_compat(
                "nf4",
                "MlxLocalServer",
                "0.31.0",
                "affine-4bit",
                true
            )
            .is_err()
        );
        assert!(
            validate_serving_precision_compat("nf4", "llama.cpp", "b4000", "Q4_K_M", true).is_err()
        );
        assert!(
            validate_serving_precision_compat("nf4", "llama.cpp", "deadbeef", "Q4_K_M", true)
                .is_err()
        );
        assert!(
            validate_serving_precision_compat("nf4", "llama.cpp", "b4500", "Q4_K_M", true).is_ok()
        );
        assert!(
            validate_serving_precision_compat(
                "nf4",
                "MlxLocalServer",
                "mlx>=0.32.5,mlx-lm>=0.32.2",
                "affine-4bit",
                true
            )
            .is_ok()
        );
    }
}
