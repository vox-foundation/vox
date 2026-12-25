use serde_json::Value;
use vox_grammar_export::x_grammar_2::{
    ConstrainedBackendChoice, select_constrained_grammar_backend,
};

use crate::constrained_sampler::ConstrainedSampler;
use crate::deadlock;
use crate::earley;
use crate::error::{ConstrainedGenError, Result};
use crate::grammar_mode::GrammarMode;
use crate::pda;
use crate::revision;
use crate::think_fence::{OllamaDgpuGrammarPolicy, ThinkAwareConstrainedSampler};

/// Runtime facts and flags that decide how grammar is enabled for one decode.
#[derive(Debug, Clone, Default)]
pub struct DecodeOptions {
    /// Caller JSON Schema; routed through [`select_constrained_grammar_backend`].
    pub json_schema: Option<Value>,
    /// Serving engine is Ollama.
    pub is_ollama: bool,
    /// Host has a discrete GPU (CPU grammar masking would stall it).
    pub has_discrete_gpu: bool,
    /// Pinned grammar engine, e.g. `"llama.cpp>55abc39"`, `"vllm>=0.35.0"`.
    pub engine_version_pin: Option<String>,
    /// Operator opt-in to patched-GBNF llama.cpp; requires a CVE-safe `engine_version_pin`.
    pub allow_patched_gbnf_llama_cpp: bool,
    /// Keep logits free until a Markdown code fence opens (see [`ThinkAwareConstrainedSampler`]).
    pub require_code_fence: bool,
}

/// What the decode loop must do for this request.
pub enum DecodePlan {
    /// Do not mask logits.
    Unconstrained { reason: &'static str },
    /// Mask in-process with this sampler; feed sampled tokens to `observe_token`.
    InProcess(Box<dyn ConstrainedSampler>),
    /// Hand the grammar to an external engine (XGrammar-2 spec / llguidance Lark).
    External(ConstrainedBackendChoice),
}

/// Decide how to constrain one decode. Fail-closed: an unsafe or unparsable engine pin is an error.
pub fn plan_decode(mode: &GrammarMode, opts: &DecodeOptions) -> Result<DecodePlan> {
    if *mode == GrammarMode::None {
        return Ok(DecodePlan::Unconstrained {
            reason: "grammar mode none",
        });
    }
    if OllamaDgpuGrammarPolicy::should_disable_cpu_grammar(opts.is_ollama, opts.has_discrete_gpu) {
        return Ok(DecodePlan::Unconstrained {
            reason: "ollama dGPU: CPU grammar masking disabled",
        });
    }
    let pin = opts.engine_version_pin.as_deref();
    if (pin.is_some() || opts.allow_patched_gbnf_llama_cpp)
        && !vox_grammar_export::validate_cve_safe_grammar_engine(pin)
    {
        return Err(ConstrainedGenError::GrammarError {
            reason: format!("grammar engine pin {pin:?} is not CVE-2026-2069 safe"),
        });
    }
    if let Some(schema) = &opts.json_schema {
        return Ok(DecodePlan::External(select_constrained_grammar_backend(
            Some(schema),
        )));
    }
    let Some(inner) = build_unwrapped(mode) else {
        return Ok(DecodePlan::Unconstrained {
            reason: "legacy json automaton",
        });
    };
    let mut think = ThinkAwareConstrainedSampler::new(inner);
    if opts.require_code_fence {
        think = think.require_code_fence();
    }
    Ok(DecodePlan::InProcess(Box::new(think)))
}

/// Build the appropriate sampler for the given [`GrammarMode`], `<think>`-fence aware.
///
/// Returns `None` for `GrammarMode::None` and `GrammarMode::Json` (the latter
/// still uses the legacy `JsonGrammarAutomaton` in vox-populi).
pub fn build_sampler(mode: &GrammarMode) -> Option<Box<dyn ConstrainedSampler>> {
    build_unwrapped(mode)
        .map(|s| Box::new(ThinkAwareConstrainedSampler::new(s)) as Box<dyn ConstrainedSampler>)
}

fn build_unwrapped(mode: &GrammarMode) -> Option<Box<dyn ConstrainedSampler>> {
    match mode {
        GrammarMode::None | GrammarMode::Json => None,
        GrammarMode::Vox => {
            let sampler = earley::EarleySampler::from_vox_grammar()
                .expect("failed to build Earley sampler from Vox EBNF");
            Some(Box::new(deadlock::DeadlockWatchdog::new(
                revision::RevisionSampler::new(sampler),
                deadlock::WatchdogConfig::default(),
            )))
        }
        GrammarMode::VoxPda => {
            let sampler = pda::PdaSampler::from_vox_grammar()
                .expect("failed to build PDA sampler from Vox EBNF");
            Some(Box::new(deadlock::DeadlockWatchdog::new(
                revision::RevisionSampler::new(sampler),
                deadlock::WatchdogConfig::default(),
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grammar_mode_default_is_none() {
        assert_eq!(GrammarMode::default(), GrammarMode::None);
    }

    #[test]
    fn build_sampler_none_returns_none() {
        assert!(build_sampler(&GrammarMode::None).is_none());
        assert!(build_sampler(&GrammarMode::Json).is_none());
    }

    #[test]
    fn build_sampler_vox_returns_some() {
        let s = build_sampler(&GrammarMode::Vox);
        assert!(s.is_some());
        assert_eq!(s.unwrap().name(), "think-fence");
    }

    #[test]
    fn build_sampler_vox_pda_returns_some() {
        let s = build_sampler(&GrammarMode::VoxPda);
        assert!(s.is_some());
        assert_eq!(s.unwrap().name(), "think-fence");
    }

    fn masked_all(s: &dyn ConstrainedSampler, tok: &str) -> bool {
        // A token no grammar path accepts surfaces as a deadlock error or a -inf logit.
        s.mask_logits(&[1.0], &s.initial_state(), &[tok.to_string()])
            .map_or(true, |(m, _)| m[0] == f32::NEG_INFINITY)
    }

    fn sampler(plan: DecodePlan) -> Box<dyn ConstrainedSampler> {
        match plan {
            DecodePlan::InProcess(s) => s,
            _ => panic!("expected in-process sampler"),
        }
    }

    #[test]
    fn plan_decode_ollama_dgpu_disables_cpu_grammar() {
        let opts = DecodeOptions {
            is_ollama: true,
            has_discrete_gpu: true,
            ..Default::default()
        };
        assert!(matches!(
            plan_decode(&GrammarMode::Vox, &opts),
            Ok(DecodePlan::Unconstrained { .. })
        ));
        let cpu_only = DecodeOptions {
            is_ollama: true,
            ..Default::default()
        };
        assert!(matches!(
            plan_decode(&GrammarMode::Vox, &cpu_only),
            Ok(DecodePlan::InProcess(_))
        ));
    }

    #[test]
    fn plan_decode_rejects_unsafe_engine_pin_and_unpinned_patched_optin() {
        let bad = DecodeOptions {
            engine_version_pin: Some("llama.cpp>0".into()),
            ..Default::default()
        };
        assert!(plan_decode(&GrammarMode::Vox, &bad).is_err());
        let optin_no_pin = DecodeOptions {
            allow_patched_gbnf_llama_cpp: true,
            ..Default::default()
        };
        assert!(plan_decode(&GrammarMode::Vox, &optin_no_pin).is_err());
        let ok = DecodeOptions {
            engine_version_pin: Some("vllm>=0.35.0".into()),
            ..Default::default()
        };
        assert!(plan_decode(&GrammarMode::Vox, &ok).is_ok());
    }

    #[test]
    fn plan_decode_routes_schema_to_lark_fallback_with_compiled_schema() {
        let opts = DecodeOptions {
            json_schema: Some(serde_json::json!({
                "type": "array", "items": {"type": "string"}, "minItems": 1
            })),
            ..Default::default()
        };
        match plan_decode(&GrammarMode::Json, &opts).unwrap() {
            DecodePlan::External(ConstrainedBackendChoice::LlguidanceLarkFallback {
                lark,
                reason,
            }) => {
                assert!(lark.contains("Compiled from caller JSON Schema"), "{lark}");
                assert!(reason.contains("minItems"));
            }
            _ => panic!("expected Lark fallback"),
        }
    }

    #[test]
    fn plan_decode_sampler_streams_think_unconstrained_then_masks() {
        let s = sampler(plan_decode(&GrammarMode::Vox, &DecodeOptions::default()).unwrap());
        s.observe_token("<think>");
        s.observe_token(" zzz_not_vox ");
        assert!(
            !masked_all(&*s, "zzz_not_vox"),
            "think text must pass unmasked"
        );
        s.observe_token("</think>");
        assert!(
            masked_all(&*s, "zzz_not_vox"),
            "post-think text must be grammar-masked"
        );
    }

    #[test]
    fn plan_decode_code_fence_gate_activates_masks_only_after_fence_open() {
        let opts = DecodeOptions {
            require_code_fence: true,
            ..Default::default()
        };
        let s = sampler(plan_decode(&GrammarMode::Vox, &opts).unwrap());
        s.observe_token("Here is the code:\n");
        assert!(
            !masked_all(&*s, "zzz_not_vox"),
            "prose before the fence is free"
        );
        s.observe_token("```vox\n");
        assert!(
            masked_all(&*s, "zzz_not_vox"),
            "masks active once the fence opened"
        );
    }
}
