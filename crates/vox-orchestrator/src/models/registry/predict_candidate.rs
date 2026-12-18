//! Registers the pinned prediction base as a local `predict` candidate (664-02).
//!
//! Only a measured time to first token is recorded. No benchmark, scoreboard or arm statistics
//! are written: a fabricated number would let this candidate outrank real models in every other
//! selection path. Whether prediction kinds are enabled is gated by the offline result elsewhere.

use super::*;

/// The prediction base as the engine found it on this host. Plain strings, so vox-orchestrator
/// takes no dependency on vox-populi (the caller derives them from `predict_base`).
#[derive(Debug, Clone, PartialEq)]
pub struct PredictLocalCandidate {
    /// `<org>/<repo>@<revision>`.
    pub base_pin: String,
    /// Name the local serve endpoint answers to; also the tail of the registry id.
    pub served_model: String,
    pub max_context: u32,
    /// Measured time to first token (ms), `None` on an unmeasured host.
    pub measured_ttft_p50_ms: Option<u32>,
    /// Checked against the p50 only; the spec has no field for it.
    pub measured_ttft_p95_ms: Option<u32>,
}

// vox:defactored-from vox-populi predict_base::served_model_name_of 2026-12-11
fn pin_is_well_formed(pin: &str) -> bool {
    let parts = pin.split_once('@').and_then(|(id, rev)| {
        let (org, repo) = id.split_once('/')?;
        Some([org, repo, rev])
    });
    parts.is_some_and(|p| p.iter().all(|s| !s.is_empty() && !s.contains(['/', '@'])))
}

impl PredictLocalCandidate {
    fn check(&self) -> Result<(), String> {
        if self.served_model.trim().is_empty() {
            return Err("served_model is empty".to_string());
        }
        if !pin_is_well_formed(&self.base_pin) {
            return Err(format!(
                "base_pin {:?} is not <org>/<repo>@<revision>",
                self.base_pin
            ));
        }
        if self.max_context == 0 {
            return Err("max_context is 0".to_string());
        }
        if let (Some(p50), Some(p95)) = (self.measured_ttft_p50_ms, self.measured_ttft_p95_ms)
            && p95 < p50
        {
            return Err(format!(
                "measured_ttft_p95_ms {p95} is below measured_ttft_p50_ms {p50}"
            ));
        }
        Ok(())
    }
}

impl ModelRegistry {
    /// Register the pinned prediction base as `predict/<served_model>` and return that id.
    /// Refuses a malformed candidate (naming the field) and leaves the registry unchanged.
    pub fn register_predict_local_candidate(
        &mut self,
        c: &PredictLocalCandidate,
    ) -> Result<String, String> {
        c.check()?;
        let id = format!("predict/{}", c.served_model.trim());
        self.register(ModelSpec {
            id: id.clone(),
            canonical_slug: c.base_pin.clone(),
            provider: "voxlocal".to_string(),
            provider_type: ProviderType::VoxLocal,
            max_tokens: 64,
            cost_per_1k: 0.0,
            cost_per_1k_input: 0.0,
            cost_per_1k_output: 0.0,
            is_free: true,
            observed_cost_per_1k: Some(0.0),
            strengths: vec![crate::models::generated::StrengthTag::Generalist],
            capabilities: ModelCapabilities {
                max_context: u64::from(c.max_context),
                latency_p50_ms: c.measured_ttft_p50_ms,
                tier: crate::models::generated::ModelTier::Local,
                ..Default::default()
            },
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: PricingSource::Telemetry,
            supported_parameters: vec!["predict".to_string()],
        });
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::spec::{ModelOperationalStatus, PricingSource};

    const PIN: &str = "Qwen/Qwen3.5-0.8B@2fc06364715b967f1860aea9cf38778875588b17";

    fn cand() -> PredictLocalCandidate {
        PredictLocalCandidate {
            base_pin: PIN.to_string(),
            served_model: "qwen3.5-0.8b".to_string(),
            max_context: 4096,
            measured_ttft_p50_ms: Some(60),
            measured_ttft_p95_ms: Some(90),
        }
    }

    fn empty() -> ModelRegistry {
        ModelRegistry::default()
    }

    #[test]
    fn registers_a_local_predict_spec_from_the_measurement() {
        let mut reg = empty();
        let id = reg.register_predict_local_candidate(&cand()).unwrap();
        assert_eq!(id, "predict/qwen3.5-0.8b");
        let m = reg.get(&id).expect("registered");
        assert_eq!(m.provider, "voxlocal");
        assert_eq!(m.provider_type, ProviderType::VoxLocal);
        assert_eq!(m.canonical_slug, PIN);
        assert_eq!(m.supported_parameters, vec!["predict".to_string()]);
        assert!(m.is_free);
        assert_eq!(m.cost_per_1k, 0.0);
        assert_eq!(m.capabilities.tier, crate::models::ModelTier::Local);
        assert_eq!(m.capabilities.latency_p50_ms, Some(60));
        assert_eq!(m.capabilities.max_context, 4096);
        assert_eq!(m.max_tokens, 64);
        assert_eq!(m.pricing_source, PricingSource::Telemetry);
        assert!(reg.operational_status(&id) == ModelOperationalStatus::Operational);
    }

    #[test]
    fn an_unmeasured_host_still_registers_with_no_latency() {
        let mut reg = empty();
        let c = PredictLocalCandidate {
            measured_ttft_p50_ms: None,
            measured_ttft_p95_ms: None,
            ..cand()
        };
        let id = reg.register_predict_local_candidate(&c).unwrap();
        assert_eq!(reg.get(&id).unwrap().capabilities.latency_p50_ms, None);
    }

    #[test]
    fn no_bench_scoreboard_or_arm_evidence_is_fabricated() {
        let mut reg = empty();
        let id = reg.register_predict_local_candidate(&cand()).unwrap();
        assert!(reg.bench_evidence(&id).is_none());
        assert!(reg.get_score(&id).is_none());
        assert!(!reg.bench.contains_key(&id));
        assert!(!reg.scoreboard.contains_key(&id));
        assert!(!reg.arm_stats.contains_key(&id));
    }

    #[test]
    fn bad_candidates_are_refused_naming_the_field_and_leave_the_registry_unchanged() {
        let cases: Vec<(PredictLocalCandidate, &str)> = vec![
            (
                PredictLocalCandidate {
                    served_model: "  ".into(),
                    ..cand()
                },
                "served_model",
            ),
            (
                PredictLocalCandidate {
                    base_pin: "Qwen3.5-0.8B".into(),
                    ..cand()
                },
                "base_pin",
            ),
            (
                PredictLocalCandidate {
                    max_context: 0,
                    ..cand()
                },
                "max_context",
            ),
            (
                PredictLocalCandidate {
                    measured_ttft_p50_ms: Some(90),
                    measured_ttft_p95_ms: Some(60),
                    ..cand()
                },
                "measured_ttft_p95_ms",
            ),
        ];
        for (c, field) in cases {
            let mut reg = empty();
            let err = reg.register_predict_local_candidate(&c).unwrap_err();
            assert!(err.contains(field), "{err} should name {field}");
            assert!(reg.list_models().is_empty(), "{field}: registry changed");
        }
    }

    #[test]
    fn a_p95_equal_to_the_p50_is_accepted() {
        let mut reg = empty();
        let c = PredictLocalCandidate {
            measured_ttft_p95_ms: Some(60),
            ..cand()
        };
        assert!(reg.register_predict_local_candidate(&c).is_ok());
    }

    #[test]
    fn registering_twice_leaves_one_model() {
        let mut reg = empty();
        reg.register_predict_local_candidate(&cand()).unwrap();
        reg.register_predict_local_candidate(&cand()).unwrap();
        let n = reg
            .list_models()
            .iter()
            .filter(|m| m.id == "predict/qwen3.5-0.8b")
            .count();
        assert_eq!(n, 1);
    }
}
