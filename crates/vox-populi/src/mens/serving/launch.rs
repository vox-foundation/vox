//! Launch-time gates for external serving engines (`vox mens serve --engine ...`).
//!
//! One place where hub policy meets a real process start: oMLX Metal mutex + vm_stat floor
//! (`HUBS-07`), vLLM multi-LoRA argv (`vllm_serve_args`), constrained-decode planning
//! (`plan_decode`) and the measured `serving_vram_mib` writer the hub card reads.

use std::path::Path;

use anyhow::{Context, Result};
use vox_constrained_gen::{
    ConstrainedBackendChoice, ConstrainedSampler, DecodeOptions, DecodePlan, GrammarMode,
    emit_gbnf, plan_decode,
};

use super::vllm_lora::{
    AloraLatePromptConfig, ServingEngineKind, ServingHubPolicy, validate_alora_kv_sharing_config,
    validate_serving_hub_config, vllm_serve_args,
};
use crate::mens::hardware::{macos_metal, types::GpuTelemetry};

/// A validated external-engine launch command (not yet spawned).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalServeLaunch {
    pub program: String,
    pub args: Vec<String>,
    /// Live Apple budget (MiB) when the oMLX gate ran; `None` for other engines.
    pub omlx_budget_mib: Option<u64>,
    /// Grammar the external engine must enforce; written to a file and exported as
    /// `VOX_GRAMMAR_FILE` by [`ExternalServeLaunch::command`]. `None` = unconstrained.
    pub grammar: Option<GrammarArtifact>,
    /// Why decoding is (un)constrained, for the launch log.
    pub decode_reason: String,
}

/// Grammar handed to an external engine at launch (GBNF, XGrammar-2 JSON, or llguidance Lark).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrammarArtifact {
    pub file_name: &'static str,
    pub content: String,
}

/// Operator grammar request for a launch (`--grammar`, `--grammar-schema`).
#[derive(Debug, Clone, Default)]
pub struct GrammarRequest {
    pub mode: GrammarMode,
    pub json_schema: Option<serde_json::Value>,
    /// Extra engine pin override (e.g. `llama.cpp>55abc39`); vLLM defaults to the policy version.
    pub engine_version_pin: Option<String>,
}

impl ExternalServeLaunch {
    /// Write the grammar (if any) into `dir` and build the `Command` with `VOX_GRAMMAR_FILE` set.
    pub fn command(&self, dir: &Path) -> Result<std::process::Command> {
        let mut cmd = std::process::Command::new(&self.program);
        cmd.args(&self.args);
        if let Some(g) = &self.grammar {
            std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
            let path = dir.join(g.file_name);
            std::fs::write(&path, &g.content)
                .with_context(|| format!("write {}", path.display()))?;
            cmd.env("VOX_GRAMMAR_FILE", path);
        }
        Ok(cmd)
    }
}

/// [`plan_external_serve`] plus constrained-decoding planning: runs `plan_serving_decode`
/// (CVE pin, CPU-grammar guard, schema routing) and attaches the exported grammar.
pub fn plan_external_serve_with_grammar(
    policy: &ServingHubPolicy,
    model: &str,
    training_active: bool,
    kv_cache_fp8: bool,
    req: &GrammarRequest,
) -> Result<ExternalServeLaunch> {
    let mut launch = plan_external_serve(policy, model, training_active, kv_cache_fp8)?;
    if req.mode == GrammarMode::None && req.json_schema.is_none() {
        return Ok(launch);
    }
    anyhow::ensure!(
        policy.engine == ServingEngineKind::Vllm,
        "grammar-constrained serving needs `--engine vllm` (oMLX has no grammar masking)"
    );
    let mode = if req.json_schema.is_some() {
        GrammarMode::Json
    } else {
        req.mode.clone()
    };
    let pin = req
        .engine_version_pin
        .clone()
        .or_else(|| Some(format!("vllm>={}", policy.engine_version)));
    let plan = plan_serving_decode(
        policy.engine.clone(),
        false,
        &mode,
        pin,
        false,
        req.json_schema.clone(),
    )?;
    launch.grammar = match plan {
        DecodePlan::Unconstrained { reason } => {
            launch.decode_reason = reason.into();
            None
        }
        // The engine does the masking, so hand it the full-module GBNF.
        DecodePlan::InProcess(_) => {
            launch.decode_reason = "vox GBNF (engine-side masking, think-fence aware)".into();
            Some(GrammarArtifact {
                file_name: "vox.gbnf",
                content: emit_gbnf(),
            })
        }
        DecodePlan::External(ConstrainedBackendChoice::XGrammar2(spec)) => {
            launch.decode_reason = "xgrammar-2".into();
            Some(GrammarArtifact {
                file_name: "grammar.xgrammar.json",
                content: spec,
            })
        }
        DecodePlan::External(ConstrainedBackendChoice::LlguidanceLarkFallback { lark, reason }) => {
            launch.decode_reason = format!("llguidance lark: {reason}");
            Some(GrammarArtifact {
                file_name: "grammar.lark",
                content: lark,
            })
        }
    };
    Ok(launch)
}

/// Validate `policy` and build the launch command. Fail closed: oMLX is gated by the single Metal
/// GPU mutex (`training_active`) and the live `vm_stat` budget floor; vLLM argv always carries
/// `--max-loras`/`--max-lora-rank` from the policy, with fp8 KV cache only when `kv_cache_fp8`.
pub fn plan_external_serve(
    policy: &ServingHubPolicy,
    model: &str,
    training_active: bool,
    kv_cache_fp8: bool,
) -> Result<ExternalServeLaunch> {
    match &policy.engine {
        ServingEngineKind::Vllm => Ok(ExternalServeLaunch {
            program: "vllm".into(),
            args: vllm_serve_args(policy, model, kv_cache_fp8)?,
            omlx_budget_mib: None,
            grammar: None,
            decode_reason: "grammar off".into(),
        }),
        ServingEngineKind::MlxLocalServer => {
            validate_serving_hub_config(policy)?;
            let budget = macos_metal::validate_omlx_serve_start(training_active)
                .map_err(|e| anyhow::anyhow!(e))?;
            Ok(ExternalServeLaunch {
                program: "mlx_lm.server".into(),
                args: vec!["--model".into(), model.into()],
                omlx_budget_mib: Some(budget),
                grammar: None,
                decode_reason: "grammar off".into(),
            })
        }
        other => anyhow::bail!("`--engine` supports vllm and omlx; got {other:?}"),
    }
}

/// Decide grammar enablement for one decode on `engine` (Ollama + dGPU disables CPU masking).
pub fn plan_serving_decode(
    engine: ServingEngineKind,
    has_discrete_gpu: bool,
    mode: &GrammarMode,
    engine_version_pin: Option<String>,
    allow_patched_gbnf_llama_cpp: bool,
    json_schema: Option<serde_json::Value>,
) -> Result<DecodePlan> {
    let opts = DecodeOptions {
        is_ollama: engine == ServingEngineKind::Ollama,
        has_discrete_gpu,
        engine_version_pin,
        allow_patched_gbnf_llama_cpp,
        json_schema,
        ..Default::default()
    };
    plan_decode(mode, &opts).map_err(|e| anyhow::anyhow!("plan_decode: {e}"))
}

/// Decode-loop hook: call after every sampled token so fence-aware samplers track `<think>`/fences.
pub fn observe_sampled_token(plan: &DecodePlan, token_text: &str) {
    if let DecodePlan::InProcess(s) = plan {
        s.observe_token(token_text);
    }
}

/// Serving VRAM (MiB) attributable to the loaded model: used-after minus used-before.
pub fn serving_vram_mib(before: &GpuTelemetry, after: &GpuTelemetry) -> u64 {
    after.memory_used_mb.saturating_sub(before.memory_used_mb)
}

/// Merge `serving_vram_mib` into `<run_dir>/run_summary.json` (the hub card + index read it there).
pub fn record_serving_vram_mib(run_dir: &Path, mib: u64) -> Result<()> {
    let path = run_dir.join("run_summary.json");
    let mut v: serde_json::Value = match std::fs::read_to_string(&path) {
        Ok(s) => serde_json::from_str(&s).with_context(|| format!("parse {}", path.display()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => serde_json::json!({}),
        Err(e) => return Err(e).with_context(|| format!("read {}", path.display())),
    };
    v.as_object_mut()
        .with_context(|| format!("{} is not a JSON object", path.display()))?
        .insert("serving_vram_mib".into(), mib.into());
    std::fs::write(&path, serde_json::to_vec_pretty(&v)?)
        .with_context(|| format!("write {}", path.display()))
}

/// Load a late-prompted aLoRA config (JSON of [`AloraLatePromptConfig`]) for `ServingHubPolicy.alora`.
/// Presence of the file means the served spoke set supports aLoRA; it is validated here so a bad
/// config fails before any engine starts.
pub fn load_alora_config(path: &Path) -> Result<AloraLatePromptConfig> {
    let cfg: AloraLatePromptConfig = serde_json::from_str(
        &std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?,
    )
    .with_context(|| format!("parse {}", path.display()))?;
    validate_alora_kv_sharing_config(&cfg)?;
    Ok(cfg)
}

/// Spawn the external engine, and once it accepts connections on `127.0.0.1:port` record the
/// measured serving VRAM (`probe` after minus before) into `<run_dir>/run_summary.json` so the hub
/// card shows it. Without a `run_dir` or a telemetry probe (non-Metal hosts) nothing is recorded.
/// Returns the engine's exit status.
pub fn serve_and_record_vram(
    mut cmd: std::process::Command,
    run_dir: Option<&Path>,
    port: u16,
    probe: impl Fn() -> Option<GpuTelemetry>,
    ready_timeout: std::time::Duration,
) -> Result<std::process::ExitStatus> {
    let before = probe();
    let mut child = cmd.spawn().context("spawn serving engine")?;
    if let (Some(dir), Some(before)) = (run_dir, before) {
        let deadline = std::time::Instant::now() + ready_timeout;
        while std::time::Instant::now() < deadline && child.try_wait()?.is_none() {
            if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
                if let Some(after) = probe() {
                    record_serving_vram_mib(dir, serving_vram_mib(&before, &after))?;
                }
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
    }
    Ok(child.wait()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vllm_policy() -> ServingHubPolicy {
        ServingHubPolicy {
            engine: ServingEngineKind::Vllm,
            engine_version: "0.35.0".into(),
            max_loras: 4,
            max_lora_rank: 32,
            deployed_lora_rank: 32,
            grammar_constrained: false,
            alora: None,
        }
    }

    #[test]
    fn vllm_launch_carries_policy_flags_and_fp8_only_when_asked() {
        let l = plan_external_serve(&vllm_policy(), "ns/m", false, false).unwrap();
        assert_eq!(l.program, "vllm");
        let j = l.args.join(" ");
        assert!(
            j.contains("--max-loras 4") && j.contains("--max-lora-rank 32"),
            "{j}"
        );
        assert!(!j.contains("fp8"));
        let j = plan_external_serve(&vllm_policy(), "ns/m", false, true)
            .unwrap()
            .args
            .join(" ");
        assert!(j.contains("--kv-cache-dtype fp8"));
    }

    #[test]
    fn omlx_launch_refuses_while_training_is_active() {
        let p = ServingHubPolicy {
            engine: ServingEngineKind::MlxLocalServer,
            max_loras: 0,
            max_lora_rank: 0,
            deployed_lora_rank: 0,
            ..vllm_policy()
        };
        let err = plan_external_serve(&p, "m", true, false)
            .unwrap_err()
            .to_string();
        assert!(err.contains("Metal"), "{err}");
    }

    #[test]
    fn ollama_dgpu_plans_unconstrained_and_cpu_only_gets_sampler_fed_by_loop() {
        let dgpu = plan_serving_decode(
            ServingEngineKind::Ollama,
            true,
            &GrammarMode::Vox,
            None,
            false,
            None,
        )
        .unwrap();
        assert!(matches!(dgpu, DecodePlan::Unconstrained { .. }));
        let cpu = plan_serving_decode(
            ServingEngineKind::Ollama,
            false,
            &GrammarMode::Vox,
            None,
            false,
            None,
        )
        .unwrap();
        let DecodePlan::InProcess(ref s) = cpu else {
            panic!("expected in-process sampler")
        };
        // Decode loop: tokens inside <think> are not masked once observed.
        let free = vec![0.0f32; 2];
        let toks = vec!["a".to_string(), "b".to_string()];
        for t in ["<think>", " zzz_not_vox "] {
            observe_sampled_token(&cpu, t);
        }
        let (masked, _) = s.mask_logits(&free, &s.initial_state(), &toks).unwrap();
        assert_eq!(masked, free, "think fence must leave logits unmasked");
        let bad = plan_serving_decode(
            ServingEngineKind::Ollama,
            false,
            &GrammarMode::Vox,
            Some("llama.cpp>0".into()),
            false,
            None,
        );
        assert!(bad.is_err());
    }

    #[test]
    fn launch_exports_gbnf_pins_engine_and_sets_grammar_env() {
        let req = GrammarRequest {
            mode: GrammarMode::Vox,
            ..Default::default()
        };
        let l =
            plan_external_serve_with_grammar(&vllm_policy(), "ns/m", false, false, &req).unwrap();
        let g = l.grammar.as_ref().expect("gbnf artifact");
        assert_eq!(g.file_name, "vox.gbnf");
        assert!(g.content.starts_with("root ::= module"));
        let dir = tempfile::tempdir().unwrap();
        let cmd = l.command(dir.path()).unwrap();
        let (_, v) = cmd
            .get_envs()
            .find(|(k, _)| *k == "VOX_GRAMMAR_FILE")
            .unwrap();
        assert_eq!(std::fs::read_to_string(v.unwrap()).unwrap(), g.content);
        // CVE pin gate: an unsafe engine version refuses launch.
        let old = ServingHubPolicy {
            engine_version: "0.20.0".into(),
            ..vllm_policy()
        };
        assert!(plan_external_serve_with_grammar(&old, "ns/m", false, false, &req).is_err());
        // Schema routes to an External backend; grammar None stays unconstrained.
        let schema = GrammarRequest {
            json_schema: Some(serde_json::json!({"type":"object"})),
            ..Default::default()
        };
        let s = plan_external_serve_with_grammar(&vllm_policy(), "ns/m", false, false, &schema)
            .unwrap();
        assert!(s.grammar.is_some() && s.decode_reason.len() > 2);
        let off = plan_external_serve_with_grammar(
            &vllm_policy(),
            "ns/m",
            false,
            false,
            &GrammarRequest::default(),
        )
        .unwrap();
        assert!(off.grammar.is_none());
    }

    #[test]
    fn serving_vram_is_written_where_the_hub_card_reads_it() {
        let t = |used| GpuTelemetry {
            temperature_c: 0.0,
            power_usage_w: 0.0,
            fan_speed_pct: 0.0,
            memory_used_mb: used,
            memory_free_mb: 0,
            utilization_pct: 0.0,
        };
        assert_eq!(serving_vram_mib(&t(1000), &t(11240)), 10240);
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("run_summary.json"), r#"{"keep":1}"#).unwrap();
        record_serving_vram_mib(dir.path(), 10240).unwrap();
        let v: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(dir.path().join("run_summary.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(v["serving_vram_mib"], 10240);
        assert_eq!(v["keep"], 1);
    }

    #[test]
    fn serve_records_measured_vram_once_engine_is_listening() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let dir = tempfile::tempdir().unwrap();
        let t = |used| GpuTelemetry {
            temperature_c: 0.0,
            power_usage_w: 0.0,
            fan_speed_pct: 0.0,
            memory_used_mb: used,
            memory_free_mb: 0,
            utilization_pct: 0.0,
        };
        let calls = std::cell::Cell::new(0u32);
        let probe = || {
            calls.set(calls.get() + 1);
            Some(t(if calls.get() == 1 { 1000 } else { 11240 }))
        };
        let mut cmd = std::process::Command::new("sleep");
        cmd.arg("1");
        let st = serve_and_record_vram(
            cmd,
            Some(dir.path()),
            port,
            probe,
            std::time::Duration::from_secs(5),
        )
        .unwrap();
        assert!(st.success());
        let v: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(dir.path().join("run_summary.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(v["serving_vram_mib"], 10240);
        drop(listener);
    }

    #[test]
    fn alora_config_loads_validated_and_feeds_the_policy() {
        let dir = tempfile::tempdir().unwrap();
        let good = r#"{"vllm_version":"0.35.0","promoted_spoke_count":2,"lora_rank":16,"target_modules":"AllLinear","invocation_token_index":1,"pre_invocation_adapter_id":null}"#;
        let p = dir.path().join("alora.json");
        std::fs::write(&p, good).unwrap();
        let cfg = load_alora_config(&p).unwrap();
        let policy = ServingHubPolicy {
            alora: Some(cfg),
            ..vllm_policy()
        };
        assert!(vllm_serve_args(&policy, "m", false).is_ok());
        std::fs::write(
            &p,
            good.replace("\"promoted_spoke_count\":2", "\"promoted_spoke_count\":1"),
        )
        .unwrap();
        assert!(load_alora_config(&p).is_err());
    }
}
