use serde_json::Value;
use vox_crypto::{hex_encode, secure_hash};
use vox_telemetry::TelemetryEvent;

/// Salt-hash an open/growing identifier before it leaves the process, using the same
/// `install_salt` + BLAKE3 + lowercase-hex pattern as `skill_id_hash`.
/// Used for fields whose real value space cannot be a bounded taxonomy enum (model ids, lint rule ids).
fn salted_hash(raw: &str) -> String {
    static SALT: std::sync::OnceLock<[u8; 16]> = std::sync::OnceLock::new();
    let salt = SALT.get_or_init(vox_telemetry::config::install_salt);
    let salt_hex = hex_encode(salt);
    hash_model_identifier(raw, &salt_hex)
}

fn is_local_path_like(raw: &str) -> bool {
    let trimmed = raw.trim();
    trimmed.starts_with('/')
        || trimmed.starts_with('.')
        || trimmed.starts_with('~')
        || trimmed.contains("file://")
        || trimmed.contains("/Users/")
        // vox-arch-check: allow abs-path
        || trimmed.contains("/home/")
        || trimmed.contains('\\')
        || (trimmed.len() > 2 && trimmed.as_bytes()[1] == b':')
}

/// Salt-hash or normalize-hash a model identifier.
///
/// If `raw` looks like a local filesystem path or contains whitespace/non-ASCII characters,
/// hash WITH `install_salt`. Otherwise (public catalog slug like `google/gemini-flash-latest`,
/// `google-direct/gemini-flash-latest`, `openrouter/...`, `mens/qwen...`), normalize prefix
/// and hash UNSALTED via BLAKE3 hex. This matches `intelligence_bundle::model_id_blake3_hex`
/// 1:1 across clients while keeping local file paths and private identifiers salted.
pub fn hash_model_identifier(raw: &str, install_salt: &str) -> String {
    let trimmed = raw.trim();
    let is_public_slug = !trimmed.is_empty()
        && !is_local_path_like(trimmed)
        && trimmed.bytes().all(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'/' | b'-' | b'@')
        });
    if !is_public_slug {
        let mut buf = Vec::with_capacity(install_salt.len() + 1 + trimmed.len());
        buf.extend_from_slice(install_salt.as_bytes());
        buf.push(b':');
        buf.extend_from_slice(trimmed.as_bytes());
        hex_encode(&secure_hash(&buf))
    } else {
        let canonical = trimmed
            .strip_prefix("google-direct/")
            .map(|s| format!("google/{s}"))
            .or_else(|| {
                trimmed
                    .strip_prefix("models/")
                    .map(|s| format!("google/{s}"))
            })
            .unwrap_or_else(|| trimmed.to_string());
        hex_encode(&secure_hash(canonical.as_bytes()))
    }
}

const PUBLIC_CATALOG_PREFIXES: &[&str] = &[
    "vox",
    "gsd",
    "arch/",
    "retired/",
    "correctness/",
    "security/",
    "perf/",
    "style/",
    "toestub/",
    "mens",
    "scientia",
    "ludus",
    "oratio",
    "clavis",
    "builtin:",
    "core:",
    "skill:",
    "fixture:",
    "rule:",
];

/// Domain-separated deterministic BLAKE3 hash for built-in/public Vox catalog identifiers
/// (`rule`, `fixture`, `skill`). Only identifiers matching an allowlisted public Vox catalog
/// prefix hash deterministically across clients; private/custom org IDs, local paths, and
/// non-ASCII strings fall back to per-install salted hashing so private identifiers never leak.
pub fn hash_public_catalog_token(domain: &str, raw: &str, install_salt: &str) -> String {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    let is_allowlisted_public = !trimmed.is_empty()
        && !is_local_path_like(trimmed)
        && !trimmed.contains("/Users/")
        // vox-arch-check: allow abs-path
        && !trimmed.contains("/home/")
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'/' | b'-'))
        && PUBLIC_CATALOG_PREFIXES
            .iter()
            .any(|prefix| lower.starts_with(prefix));
    if is_allowlisted_public {
        let input = format!("vox-telemetry:v1:{domain}:{lower}");
        hex_encode(&secure_hash(input.as_bytes()))
    } else {
        let input = format!("{install_salt}:vox-telemetry:v1:{domain}:{trimmed}");
        hex_encode(&secure_hash(input.as_bytes()))
    }
}

const PUBLIC_DOC_DOMAINS: &[&str] = &[
    "docs.rs",
    "crates.io",
    "developer.mozilla.org",
    "react.dev",
    "svelte.dev",
    "tauri.app",
    "tokio.rs",
    "typescriptlang.org",
    "python.org",
    "github.com",
    "stackoverflow.com",
    "arxiv.org",
    "voxlang.org",
    "npmjs.com",
    "pypi.org",
    "rust-lang.org",
];

/// Domain-separated hash for web documentation domains: allowlisted public docs hosts
/// hash deterministically (enabling `k >= 20` misguidance hotspots); private/unknown hosts
/// are hashed with `install_salt`.
pub fn hash_domain_identifier(raw_domain: &str, install_salt: &str) -> String {
    let host = raw_domain.trim().trim_end_matches('.').to_ascii_lowercase();
    let is_public_host = PUBLIC_DOC_DOMAINS
        .iter()
        .any(|allowed| host == *allowed || host.ends_with(&format!(".{allowed}")));
    if is_public_host {
        let input = format!("vox-telemetry:v1:domain:{host}");
        hex_encode(&secure_hash(input.as_bytes()))
    } else {
        let input = format!("{install_salt}:vox-telemetry:v1:domain:{host}");
        hex_encode(&secure_hash(input.as_bytes()))
    }
}

fn current_install_salt_hex() -> String {
    static SALT: std::sync::OnceLock<[u8; 16]> = std::sync::OnceLock::new();
    let salt = SALT.get_or_init(vox_telemetry::config::install_salt);
    hex_encode(salt)
}

pub fn hash_skill_identifier(raw: &str, install_salt: &str) -> String {
    hash_public_catalog_token("skill", raw, install_salt)
}

/// Bucket a free-form `ErrorEvent.subsystem` path (e.g. `"llm.http"`, `"orch.circuit_breaker"`)
/// onto the bounded `errors.subsystem` taxonomy enum. Unrecognized/future subsystem strings
/// fall back to `"unknown"` rather than leaking the raw dot-path.
fn normalize_error_subsystem(raw: &str) -> &'static str {
    if raw.starts_with("llm.") {
        "llm_http"
    } else if raw == "orch.circuit_breaker" {
        "task_lifecycle"
    } else {
        "unknown"
    }
}

/// Bucket a free-form `ErrorEvent.error_class` tag (e.g. `"rate-limited"`,
/// `"connection-timeout"`) onto the bounded `errors.error_class` taxonomy enum.
/// Unrecognized/future error-class strings fall back to `"unknown"`.
fn normalize_error_class(raw: &str) -> &'static str {
    match raw {
        "rate-limited" => "rate_limited",
        "server-error" | "llm-api-error" => "server_error",
        "client-error" => "client_error",
        "transport-error" | "stream-connect-error" => "transport_error",
        "connection-timeout" => "timeout",
        "context-exceeded" => "validation",
        // `orch.circuit_breaker` trips carry a `TripReason` Display string
        // (crates/vox-orchestrator/src/circuit_breaker.rs). That is a closed
        // 5-variant enum, so map it 1:1 rather than collapsing every trip to
        // "unknown" — which would make trip reasons unanalyzable in aggregate.
        "no-progress" => "trip_no_progress",
        "same-error" => "trip_same_error",
        "tool-thrash" => "trip_tool_thrash",
        "ngram-overlap" => "trip_ngram_overlap",
        "semantic-drift" => "trip_semantic_drift",
        _ => "unknown",
    }
}

/// Maps a `TelemetryEvent` to its collection `(category, flat_map)`, applying privacy
/// transforms. Returns `None` for variants with no product-relevant mapping (not uploaded).
///
/// Privacy transforms applied here (layer 1 of the two-layer egress guard):
/// - `session_id` → prefix kept as enum under `session_prefix`; suffix is salt-hashed
///   under `session_suffix_hash` (salt comes from `vox_telemetry::config::install_salt`).
/// - `metadata_json` and any free-form `String` → dropped entirely.
/// - Open/growing identifiers (`model_id`, `rule_id`) → salt-hashed via `salted_hash`,
///   matching the `skill_id_hash` pattern.
/// - `ErrorEvent`'s free-form `subsystem`/`error_class` → bucketed onto the same bounded
///   enums as `ErrorSurfaceEvent` via `normalize_error_subsystem`/`normalize_error_class`.
/// - Numeric/enum/bool fields → passed through under their taxonomy field name.
pub fn project_event(event: &TelemetryEvent) -> Option<(String, serde_json::Map<String, Value>)> {
    match event {
        TelemetryEvent::ResearchMetric(e) => {
            let mut map = serde_json::Map::new();
            let prefix = e.session_id.split(':').next().unwrap_or("unknown");
            map.insert("session_prefix".into(), Value::String(prefix.to_string()));
            map.insert("metric_type".into(), Value::String(e.metric_type.clone()));
            if let Some(v) = e.metric_value {
                map.insert(
                    "metric_value_bucket".into(),
                    Value::Number((v as i64).into()),
                );
            }
            // metadata_json DROPPED — free-form, prohibited by spec §3.2.
            Some(("research_metrics".into(), map))
        }

        TelemetryEvent::ModelCall(e) => {
            let mut map = serde_json::Map::new();
            map.insert("model_id_hash".into(), Value::String(salted_hash(&e.model)));
            map.insert("provider".into(), Value::String(e.provider.clone()));
            map.insert(
                "duration_bucket".into(),
                Value::String(duration_bucket(e.latency_ms)),
            );
            map.insert(
                "prompt_tokens_bucket".into(),
                Value::String(token_bucket(e.prompt_tokens as u64)),
            );
            map.insert(
                "completion_tokens_bucket".into(),
                Value::String(token_bucket(e.completion_tokens as u64)),
            );
            map.insert(
                "cache_hit".into(),
                Value::Bool(e.cache_read_input_tokens.is_some_and(|n| n > 0)),
            );
            map.insert(
                "cost_bucket".into(),
                Value::String(cost_bucket_from_usd(e.cost_usd)),
            );
            map.insert("is_failover".into(), Value::Bool(e.retry_attempt > 0));
            if e.latency_ms > 0 && e.completion_tokens > 0 {
                let tps = (e.completion_tokens as f64) / ((e.latency_ms as f64) / 1000.0);
                map.insert(
                    "tpot_bucket".into(),
                    Value::String(tpot_bucket_from_tps(tps)),
                );
            }
            if let Some(ref prof) = e.route_profile {
                let lower = prof.to_ascii_lowercase();
                if matches!(
                    lower.as_str(),
                    "free" | "efficiency" | "balanced" | "genius"
                ) {
                    map.insert("clutch".into(), Value::String(lower));
                }
            }
            if let Some(ec) = &e.error_class {
                map.insert("error_class".into(), Value::String(ec.clone()));
            }
            // selection_rationale / trace_id / caller_agent_id dropped (free-form).
            Some(("model_calls".into(), map))
        }

        TelemetryEvent::Error(e) => {
            let mut map = serde_json::Map::new();
            map.insert(
                "subsystem".into(),
                Value::String(normalize_error_subsystem(&e.subsystem).to_string()),
            );
            map.insert(
                "error_class".into(),
                Value::String(normalize_error_class(&e.error_class).to_string()),
            );
            map.insert("recoverable".into(), Value::Bool(e.retried));
            // trace_id / model / provider dropped.
            Some(("errors".into(), map))
        }

        TelemetryEvent::BuildSummary(e) => {
            let mut map = serde_json::Map::new();
            map.insert("exit_class".into(), Value::String(e.outcome.clone()));
            map.insert(
                "duration_bucket".into(),
                Value::String(duration_bucket(e.wall_time_ms)),
            );
            // build_id dropped (could be CI job id / path).
            Some(("build".into(), map))
        }

        TelemetryEvent::TaskRootSummary(e) => {
            let mut map = serde_json::Map::new();
            map.insert("outcome".into(), Value::String(e.outcome.clone()));
            map.insert(
                "child_call_bucket".into(),
                Value::String(count_bucket(e.child_call_count as u64)),
            );
            map.insert(
                "subagent_bucket".into(),
                Value::String(count_bucket(e.subagent_fanout as u64)),
            );
            // task_id, trace_id, repository_id dropped.
            Some(("agent_orchestration".into(), map))
        }

        TelemetryEvent::AiFixture(e) => {
            // Nested enum: project the inner fixture kind as a coarse category tag.
            use vox_telemetry::AiFixtureEvent;
            let mut map = serde_json::Map::new();
            let kind = match e {
                AiFixtureEvent::ModelIntent(_) => "model_intent",
                AiFixtureEvent::SubagentDispatch(_) => "subagent_dispatch",
                AiFixtureEvent::PromptDispatch(_) => "prompt_dispatch",
                AiFixtureEvent::SearchDispatch(_) => "search_dispatch",
                AiFixtureEvent::HoleObserved(_) => "hole_observed",
            };
            map.insert("fixture_kind".into(), Value::String(kind.to_string()));
            Some(("agent_orchestration".into(), map))
        }

        TelemetryEvent::LintFinding(e) => {
            let mut map = serde_json::Map::new();
            let salt = current_install_salt_hex();
            map.insert(
                "rule_id_hash".into(),
                Value::String(hash_public_catalog_token("rule", &e.rule_id, &salt)),
            );
            map.insert("severity".into(), Value::String(e.severity.clone()));
            map.insert("autofix_available".into(), Value::Bool(e.autofix_available));
            // relative_path / repository_id dropped.
            Some(("build".into(), map))
        }

        TelemetryEvent::RepairAttempt(e) => {
            let mut map = serde_json::Map::new();
            map.insert("attempt".into(), Value::Number(e.attempt_number.into()));
            map.insert(
                "diagnostics_delta".into(),
                Value::Number((e.diagnostics_in.saturating_sub(e.diagnostics_out) as i64).into()),
            );
            // panel_member_id / repository_id dropped.
            Some(("agent_orchestration".into(), map))
        }

        TelemetryEvent::RepairOutcome(e) => {
            let mut map = serde_json::Map::new();
            map.insert("success".into(), Value::Bool(e.final_state == "success"));
            map.insert(
                "attempts_used".into(),
                Value::Number(e.attempts_used.into()),
            );
            // note / repository_id dropped.
            Some(("agent_orchestration".into(), map))
        }

        TelemetryEvent::AuditRun(e) => {
            let mut map = serde_json::Map::new();
            map.insert("thing".into(), Value::String(e.thing.clone()));
            map.insert("outcome".into(), Value::String(e.outcome.clone()));
            map.insert("passed".into(), Value::Bool(e.outcome == "ok"));
            // corpus_hash / repository_id dropped.
            Some(("agent_orchestration".into(), map))
        }

        TelemetryEvent::SelectionDecision(e) => {
            let mut map = serde_json::Map::new();
            map.insert("task".into(), Value::String(e.task.clone()));
            map.insert("task_category".into(), Value::String(e.task.clone()));
            map.insert(
                "chosen_model_id_hash".into(),
                Value::String(salted_hash(&e.chosen_model)),
            );
            map.insert("reason".into(), Value::String(e.reason.clone()));
            // repository_id dropped.
            Some(("model_calls".into(), map))
        }

        TelemetryEvent::ModelDiscovery(e) => {
            let mut map = serde_json::Map::new();
            map.insert("source".into(), Value::String(e.source.clone()));
            // model_id / description dropped (could be long free-form text).
            Some(("model_calls".into(), map))
        }

        TelemetryEvent::ModelClassification(e) => {
            let mut map = serde_json::Map::new();
            map.insert("tier".into(), Value::String(e.tier.clone()));
            // model_id / classifier_model / strengths dropped.
            Some(("model_calls".into(), map))
        }

        TelemetryEvent::ConfidencePromotion(e) => {
            let mut map = serde_json::Map::new();
            map.insert("from_confidence".into(), Value::String(e.from.clone()));
            map.insert("to_confidence".into(), Value::String(e.to.clone()));
            map.insert("evidence".into(), Value::String(e.evidence.clone()));
            // model_id dropped.
            Some(("model_calls".into(), map))
        }

        TelemetryEvent::DoctorProjectCheck(e) => {
            let mut map = serde_json::Map::new();
            map.insert("outcome".into(), Value::String(e.outcome.clone()));
            map.insert("passed".into(), Value::Bool(e.outcome == "green"));
            // project_root / repository_id dropped.
            Some(("agent_orchestration".into(), map))
        }

        // LintAutofix: no product-relevant aggregate signal yet.
        TelemetryEvent::LintAutofix(_) => None,

        // ── Track E: new product-category emit sites ──────────────────────
        TelemetryEvent::CommandUsage(e) => {
            let mut map = serde_json::Map::new();
            map.insert("verb".into(), Value::String(e.verb.clone()));
            map.insert("exit_class".into(), Value::String(e.exit_class.clone()));
            map.insert(
                "duration_bucket".into(),
                Value::String(e.duration_bucket.clone()),
            );
            Some(("command_usage".into(), map))
        }

        TelemetryEvent::SkillActivation(e) => {
            let mut map = serde_json::Map::new();
            // skill_id_hash is already salted-hash — safe to include.
            map.insert(
                "skill_id_hash".into(),
                Value::String(e.skill_id_hash.clone()),
            );
            map.insert(
                "trigger_source".into(),
                Value::String(e.trigger_source.clone()),
            );
            map.insert("accepted".into(), Value::Bool(e.accepted));
            map.insert("surface".into(), Value::String(e.surface.clone()));
            Some(("skill_activation".into(), map))
        }

        TelemetryEvent::EditPattern(e) => {
            let mut map = serde_json::Map::new();
            map.insert("op_type".into(), Value::String(e.op_type.clone()));
            map.insert("file_kind".into(), Value::String(e.file_kind.clone()));
            map.insert("size_bucket".into(), Value::String(e.size_bucket.clone()));
            Some(("edit_pattern".into(), map))
        }

        TelemetryEvent::HarnessUsage(e) => {
            let mut map = serde_json::Map::new();
            map.insert(
                "tool_call_kind".into(),
                Value::String(e.tool_call_kind.clone()),
            );
            map.insert("mode".into(), Value::String(e.mode.clone()));
            Some(("harness_usage".into(), map))
        }

        TelemetryEvent::ErrorSurface(e) => {
            let mut map = serde_json::Map::new();
            map.insert("error_class".into(), Value::String(e.error_class.clone()));
            map.insert("subsystem".into(), Value::String(e.subsystem.clone()));
            map.insert("recoverable".into(), Value::Bool(e.recoverable));
            Some(("error_surface".into(), map))
        }

        TelemetryEvent::DefaultDecision(e) => {
            let mut map = serde_json::Map::new();
            map.insert("decision_id".into(), Value::String(e.decision_id.clone()));
            map.insert("chosen".into(), Value::String(e.chosen.clone()));
            map.insert("outcome".into(), Value::String(e.outcome.clone()));
            if let Some(mag) = e.magnitude_bucket {
                map.insert("magnitude_bucket".into(), Value::Number(mag.into()));
            }
            Some(("default_decision".into(), map))
        }

        TelemetryEvent::ModelPrompt(e) => {
            let mut map = serde_json::Map::new();
            map.insert(
                "canonical_model_id".into(),
                Value::String(e.canonical_model_id.clone()),
            );
            map.insert(
                "profile_variant_id".into(),
                Value::String(e.profile_variant_id.clone()),
            );
            map.insert(
                "task_category".into(),
                Value::String(e.task_category.clone()),
            );
            map.insert(
                "quality_bucket".into(),
                Value::String(e.quality_bucket.clone()),
            );
            Some(("model_prompt".into(), map))
        }

        TelemetryEvent::ModelBenchCase(e) => {
            let mut map = serde_json::Map::new();
            let salt = current_install_salt_hex();
            map.insert(
                "model_id_hash".into(),
                Value::String(salted_hash(&e.model_id)),
            );
            map.insert(
                "fixture_id_hash".into(),
                Value::String(hash_public_catalog_token("fixture", &e.fixture_id, &salt)),
            );
            map.insert(
                "task_category".into(),
                Value::String(e.task_category.clone()),
            );
            map.insert("passed".into(), Value::Bool(e.passed));
            map.insert(
                "duration_bucket".into(),
                Value::String(duration_bucket(e.latency_ms)),
            );
            Some(("model_bench_case".into(), map))
        }

        TelemetryEvent::TrainingThroughput(e) => {
            let mut map = serde_json::Map::new();
            map.insert("gpu_vendor".into(), Value::String(e.gpu_vendor.clone()));
            map.insert("vram_bucket".into(), Value::String(e.vram_bucket.clone()));
            map.insert(
                "seq_len_bucket".into(),
                Value::String(e.seq_len_bucket.clone()),
            );
            map.insert(
                "tok_per_sec_bucket".into(),
                Value::String(e.tok_per_sec_bucket.clone()),
            );
            map.insert("success".into(), Value::Bool(e.success));
            Some(("training_throughput".into(), map))
        }

        TelemetryEvent::DomainMisguidance(e) => {
            let mut map = serde_json::Map::new();
            let salt = current_install_salt_hex();
            map.insert(
                "domain_hash".into(),
                Value::String(hash_domain_identifier(&e.culprit_domain, &salt)),
            );
            map.insert(
                "domain_category".into(),
                Value::String(e.domain_category.clone()),
            );
            map.insert("defect_class".into(), Value::String(e.defect_class.clone()));
            Some(("domain_misguidance".into(), map))
        }

        TelemetryEvent::AxisUsage(e) => {
            let mut map = serde_json::Map::new();
            map.insert("surface_view".into(), Value::String(e.surface_view.clone()));
            map.insert("action_kind".into(), Value::String(e.action_kind.clone()));
            map.insert("outcome".into(), Value::String(e.outcome.clone()));
            map.insert(
                "duration_bucket".into(),
                Value::String(e.duration_bucket.clone()),
            );
            Some(("axis_usage".into(), map))
        }

        TelemetryEvent::ModelArenaVote(e) => {
            let mut map = serde_json::Map::new();
            map.insert(
                "model_a_hash".into(),
                Value::String(salted_hash(&e.model_a)),
            );
            map.insert(
                "model_b_hash".into(),
                Value::String(salted_hash(&e.model_b)),
            );
            map.insert("winner".into(), Value::String(e.winner.clone()));
            map.insert(
                "task_category".into(),
                Value::String(e.task_category.clone()),
            );
            map.insert("clutch".into(), Value::String(e.clutch.clone()));
            Some(("model_arena_vote".into(), map))
        }

        TelemetryEvent::CompilerOutcome(e) => {
            let mut map = serde_json::Map::new();
            map.insert("target".into(), Value::String(e.target.clone()));
            map.insert("exit_class".into(), Value::String(e.exit_class.clone()));
            map.insert(
                "diagnostics_bucket".into(),
                Value::String(count_bucket(e.diagnostics_count as u64)),
            );
            map.insert(
                "vuv_findings_bucket".into(),
                Value::String(count_bucket(e.vuv_findings_count as u64)),
            );
            map.insert(
                "duration_bucket".into(),
                Value::String(duration_bucket(e.wall_time_ms)),
            );
            Some(("compiler_outcome".into(), map))
        }

        // Unhandled variants that don't yet have a product-category mapping.
        _ => None,
    }
}

// ─── helper bucketing fns ────────────────────────────────────────────────────

pub fn duration_bucket(ms: u64) -> String {
    match ms {
        0..=999 => "lt1s".into(),
        1_000..=4_999 => "1_to_5s".into(),
        5_000..=29_999 => "5_to_30s".into(),
        30_000..=299_999 => "30s_to_5m".into(),
        _ => "gt5m".into(),
    }
}

pub fn token_bucket(n: u64) -> String {
    match n {
        0..=511 => "lt512".into(),
        512..=2047 => "512_to_2k".into(),
        2048..=8191 => "2k_to_8k".into(),
        8192..=32767 => "8k_to_32k".into(),
        _ => "gt32k".into(),
    }
}

pub fn count_bucket(n: u64) -> String {
    match n {
        0 => "0".into(),
        1..=3 => "1_to_3".into(),
        4..=9 => "4_to_9".into(),
        10..=24 => "10_to_24".into(),
        _ => "gte25".into(),
    }
}

pub fn ttft_bucket_from_ms(ms: u64) -> String {
    match ms {
        0..=99 => "lt100ms".into(),
        100..=299 => "100_to_300ms".into(),
        300..=999 => "300ms_to_1s".into(),
        1_000..=2_999 => "1s_to_3s".into(),
        _ => "gt3s".into(),
    }
}

pub fn tpot_bucket_from_tps(tps: f64) -> String {
    if tps >= 100.0 {
        "gt100tps".into()
    } else if tps >= 50.0 {
        "50_to_100tps".into()
    } else if tps >= 20.0 {
        "20_to_50tps".into()
    } else if tps >= 10.0 {
        "10_to_20tps".into()
    } else {
        "lt10tps".into()
    }
}

pub fn cost_bucket_from_usd(usd: f64) -> String {
    if usd <= 0.0 {
        "free".into()
    } else if usd < 0.001 {
        "lt0_1c".into()
    } else if usd < 0.01 {
        "0_1c_to_1c".into()
    } else if usd < 0.10 {
        "1c_to_10c".into()
    } else {
        "gt10c".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hash_model_identifier_public_slug() {
        let salt = "0123456789abcdef0123456789abcdef";
        let h1 = hash_model_identifier("google/gemini-flash-latest", salt);
        let h2 = hash_model_identifier("google-direct/gemini-flash-latest", salt);
        let h3 = hash_model_identifier("models/gemini-flash-latest", salt);
        assert_eq!(h1, h2);
        assert_eq!(h1, h3);
        assert_eq!(h1.len(), 64);
        assert!(
            h1.chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );

        // Salt does not affect public model hash
        let h4 = hash_model_identifier("google/gemini-flash-latest", "different-salt");
        assert_eq!(h1, h4);
    }

    #[test]
    fn test_hash_model_identifier_local_path_salted() {
        let salt1 = "salt1";
        let salt2 = "salt2";
        let path = "/Users/user/.cache/models/qwen.gguf";
        let h1 = hash_model_identifier(path, salt1);
        let h2 = hash_model_identifier(path, salt2);
        assert_ne!(h1, h2);
        assert_eq!(h1.len(), 64);

        let win_path = "C:\\models\\qwen.gguf";
        let hw1 = hash_model_identifier(win_path, salt1);
        let hw2 = hash_model_identifier(win_path, salt2);
        assert_ne!(hw1, hw2);
    }

    #[test]
    fn test_domain_separated_catalog_and_domain_hashing() {
        let r1 = hash_public_catalog_token("rule", "vox/retired-decorator", "salt-a");
        let r2 = hash_public_catalog_token("rule", "VOX/RETIRED-DECORATOR", "salt-b");
        assert_eq!(r1, r2);
        assert_ne!(
            r1,
            hash_public_catalog_token("skill", "vox/retired-decorator", "salt-a")
        );

        let local1 = hash_public_catalog_token("skill", "/Users/alice/my-skill", "salt-a");
        let local2 = hash_public_catalog_token("skill", "/Users/alice/my-skill", "salt-b");
        assert_ne!(local1, local2);

        // Private/custom clean-ASCII IDs outside built-in prefixes MUST be salted
        let custom1 = hash_public_catalog_token("skill", "acme-corp/internal-skill", "salt-a");
        let custom2 = hash_public_catalog_token("skill", "acme-corp/internal-skill", "salt-b");
        assert_ne!(custom1, custom2);

        let d1 = hash_domain_identifier("docs.rs", "salt-a");
        let d2 = hash_domain_identifier("DOCS.RS.", "salt-b");
        assert_eq!(d1, d2);

        let priv1 = hash_domain_identifier("internal.corp.local", "salt-a");
        let priv2 = hash_domain_identifier("internal.corp.local", "salt-b");
        assert_ne!(priv1, priv2);
    }

    #[test]
    fn test_ttft_tpot_cost_buckets() {
        assert_eq!(ttft_bucket_from_ms(50), "lt100ms");
        assert_eq!(ttft_bucket_from_ms(200), "100_to_300ms");
        assert_eq!(ttft_bucket_from_ms(600), "300ms_to_1s");
        assert_eq!(ttft_bucket_from_ms(2000), "1s_to_3s");
        assert_eq!(ttft_bucket_from_ms(4000), "gt3s");

        assert_eq!(tpot_bucket_from_tps(120.0), "gt100tps");
        assert_eq!(tpot_bucket_from_tps(60.0), "50_to_100tps");
        assert_eq!(tpot_bucket_from_tps(25.0), "20_to_50tps");
        assert_eq!(tpot_bucket_from_tps(12.0), "10_to_20tps");
        assert_eq!(tpot_bucket_from_tps(3.0), "lt10tps");

        assert_eq!(cost_bucket_from_usd(0.0), "free");
        assert_eq!(cost_bucket_from_usd(0.0005), "lt0_1c");
        assert_eq!(cost_bucket_from_usd(0.005), "0_1c_to_1c");
        assert_eq!(cost_bucket_from_usd(0.05), "1c_to_10c");
        assert_eq!(cost_bucket_from_usd(0.25), "gt10c");
    }
}
