use crate::types::AgentId;

/// Maximum queued telemetry fallback entries retained in `ContextStore` (`WR-09`).
pub const MAX_TELEMETRY_OUTBOX_LEN: usize = 1024;

const AUTONOMIC_SCHEDULE_STATE_KEY: &str = "orchestrator/autonomic_schedule_state";

impl crate::orchestrator::Orchestrator {
    /// Record a flat telemetry event to `agent_telemetry_flat` in the database.
    pub async fn record_telemetry(
        &self,
        agent_id: AgentId,
        tenant_id: Option<&str>,
        event_kind: &str,
        model_id: Option<&str>,
        provider: Option<&str>,
        input_tokens: Option<u32>,
        output_tokens: Option<u32>,
        cost_usd: Option<f64>,
        payload: Option<serde_json::Value>,
    ) {
        let Some(db) = self.db() else { return };
        let repo = crate::lineage::repository_id();
        let aid = agent_id.0.to_string();
        let sid = "canonical-session";
        let payload_json = payload.map(|p| p.to_string());

        let res = db
            .insert_telemetry_flat_raw(
                &aid,
                sid,
                tenant_id,
                &repo,
                event_kind,
                None, // tool_name
                model_id,
                provider,
                None, // duration_ms
                input_tokens.map(|t| t as i64),
                output_tokens.map(|t| t as i64),
                cost_usd,
                payload_json.as_deref(),
            )
            .await;

        if let Err(e) = res {
            tracing::warn!(error = %e, kind = event_kind, "failed to record flat telemetry; outbox enqueue pending");
            self.enqueue_telemetry_outbox(
                agent_id,
                tenant_id,
                sid,
                event_kind,
                model_id,
                provider,
                input_tokens,
                output_tokens,
                cost_usd,
                payload_json.as_deref(),
            )
            .await;
        }
    }

    pub async fn enqueue_telemetry_outbox(
        &self,
        agent_id: AgentId,
        tenant_id: Option<&str>,
        session_id: &str,
        event_kind: &str,
        model_id: Option<&str>,
        provider: Option<&str>,
        input_tokens: Option<u32>,
        output_tokens: Option<u32>,
        cost_usd: Option<f64>,
        payload_json: Option<&str>,
    ) {
        let store = crate::sync_lock::rw_write(&*self.context_store);
        let key = crate::orchestrator::persistence::PERSISTENCE_OUTBOX_KEY.to_string();
        let mut queue = store
            .get(&key)
            .and_then(|raw| serde_json::from_str::<Vec<serde_json::Value>>(&raw).ok())
            .unwrap_or_default();

        let entry = serde_json::json!({
            "lane": "telemetry/flat",
            "error": "db_unavailable",
            "first_seen_unix_ms": crate::types::now_unix_ms(),
            "retry_count": 0,
            "replay": {
                "op": "insert_telemetry_flat_raw",
                "agent_id": agent_id.0.to_string(),
                "tenant_id": tenant_id,
                "session_id": session_id,
                "event_kind": event_kind,
                "model_id": model_id,
                "provider": provider,
                "input_tokens": input_tokens,
                "output_tokens": output_tokens,
                "cost_usd": cost_usd,
                "payload_json": payload_json,
            }
        });

        queue.push(entry);
        if queue.len() > MAX_TELEMETRY_OUTBOX_LEN {
            let overflow = queue.len() - MAX_TELEMETRY_OUTBOX_LEN;
            queue.drain(0..overflow);
        }
        if let Ok(raw) = serde_json::to_string(&queue) {
            store.set(AgentId(0), key, raw, 0);
        }
    }

    /// Pull the latest model scoreboard from the database and inject it into the registry
    /// to enable data-driven model selection.
    pub async fn refresh_model_scoreboard(&self) {
        let Some(db) = self.db() else { return };
        let before_specs = self.models.read().unwrap().list_models();

        // Use a 7-day window for routing decisions as defined in schema.
        match db.get_model_scoreboard(7).await {
            Ok(rows) => {
                let mut registry = self.models.write().unwrap();
                registry.inject_scoreboard_rows(&rows);
                // Close the latency gap: write the measured scoreboard p50 into the
                // static capability field the scorer actually reads.
                let latency_updated = registry.inject_scoreboard_latency(&rows);
                tracing::debug!(
                    "Refreshed model scoreboard with {} entries ({} latency p50s injected)",
                    registry.scoreboard_len(),
                    latency_updated
                );
            }
            Err(e) => {
                tracing::warn!(error = %e, "Failed to refresh model scoreboard from database");
            }
        }

        match crate::models::bench_evidence::load(
            &db,
            crate::models::bench_evidence::BENCH_EVIDENCE_WINDOW_DAYS,
        )
        .await
        {
            Ok(ev) => {
                let mut registry = self.models.write().unwrap();
                registry.inject_benchmark_evidence(ev);
            }
            Err(e) => {
                tracing::warn!(error = %e, "Failed to refresh model benchmark evidence from database");
            }
        }

        match db.list_model_arm_stats(7).await {
            Ok(arms) => {
                let mut registry = self.models.write().unwrap();
                registry.inject_arm_stats(arms);
                tracing::debug!(
                    "Refreshed model arm stats with {} model ids",
                    registry.arm_stats_snapshot().len()
                );
            }
            Err(e) => {
                tracing::warn!(error = %e, "Failed to refresh model arm stats from database");
            }
        }

        match db.get_pricing_catalog().await {
            Ok(pricing) => {
                let count = pricing.len();
                let mut registry = self.models.write().unwrap();
                registry.inject_pricing_catalog(pricing);
                tracing::debug!(
                    "Refreshed model pricing catalog with {} confident entries",
                    count
                );
            }
            Err(e) => {
                tracing::warn!(error = %e, "Failed to refresh model pricing catalog from database");
            }
        }

        // Refresh out-of-band VoxLocal (`/health` `{"service":"vox-ml-cli"}`) snapshot so `decide()`
        // and `resolve_egress()` see verified `:11435` / `:11434` reachability with zero hot-path I/O.
        if let Ok(client) = vox_http_client::client_builder()
            .no_proxy()
            .timeout(vox_config::timeouts::D_500MS)
            .build()
        {
            let mut active_vox_local: Option<String> = None;
            let mut candidates = vox_config::inference::vox_local_endpoint_probe_candidates();
            // Probe `:11435` first when both default ports are present so Ollama on `:11434` is touched last.
            candidates.sort_by_key(|u| !u.ends_with(":11435"));
            for base in candidates {
                let health_url = format!("{}/health", base.trim_end_matches('/'));
                if let Ok(resp) = client.get(&health_url).send().await
                    && resp.status().is_success()
                    && let Ok(body) = resp.text().await
                    && vox_config::inference::vox_local_health_identifies_serve(&body)
                {
                    active_vox_local = Some(base);
                    break;
                }
            }
            vox_config::inference::record_vox_local_health_snapshot(active_vox_local);
        }

        // Reload on-disk 404 tombstones and 24h capability overrides onto the live ModelRegistry (`WR-04`).
        let now_unix = crate::types::now_unix_ms() / 1000;
        {
            let tombstones = crate::models::tombstone::ModelTombstoneLedgerV1::load_from_cache_path(
                &crate::models::tombstone::ModelTombstoneLedgerV1::default_cache_path(),
            );
            let cap_overrides =
                crate::models::capability_override::ModelCapabilityOverrideLedgerV1::load_from_cache_path(
                    &crate::models::capability_override::ModelCapabilityOverrideLedgerV1::default_cache_path(),
                );
            let mut registry = self.models.write().unwrap();
            registry.apply_tombstone_ledger(&tombstones, now_unix);
            registry.apply_capability_override_ledger(&cap_overrides, now_unix);
        }

        // Periodically drive autonomic maintenance tick (spool drain schedule, remote bundle sync,
        // and micro-shadow canary planning) under single-leader filesystem lease (`CR-04`).
        {
            let mut schedule_state = {
                let store = crate::sync_lock::rw_read(&*self.context_store);
                store
                    .get(AUTONOMIC_SCHEDULE_STATE_KEY)
                    .and_then(|raw| {
                        serde_json::from_str::<
                            crate::orch_daemon::autonomic_worker::AutonomicScheduleState,
                        >(&raw)
                        .ok()
                    })
                    .unwrap_or_default()
            };
            let privacy_local_only = crate::route_policy::inference_privacy_local_only_from_env();
            let telemetry_cfg = vox_telemetry::TelemetryConfig::from_env();
            let remote_consent_allowed =
                telemetry_cfg.remote_upload && !vox_telemetry::org_policy_disabled();
            let cached_expires_at_ms =
                crate::models::intelligence_bundle::load_cached_bundle_if_valid(None)
                    .map(|b| b.expires_at_ms);
            let registry_snapshot = self.models.read().unwrap().clone();

            if let Ok(outcome) =
                crate::orch_daemon::autonomic_worker::run_autonomic_maintenance_tick(
                    &mut schedule_state,
                    None,
                    now_unix,
                    privacy_local_only,
                    cached_expires_at_ms,
                    &telemetry_cfg,
                    remote_consent_allowed,
                    Some(crate::orch_daemon::autonomic_worker::CanaryTickInputs {
                        before_specs: &before_specs,
                        registry: &registry_snapshot,
                        clutch: vox_orchestrator_types::clutch::ClutchProfile::Balanced,
                        daily_cap_usd:
                            crate::orch_daemon::autonomic_worker::DEFAULT_CANARY_DAILY_CAP_USD,
                    }),
                )
                .await
                && outcome.lease_acquired
                && let Ok(raw) = serde_json::to_string(&schedule_state)
            {
                let store = crate::sync_lock::rw_write(&*self.context_store);
                store.set(AgentId(0), AUTONOMIC_SCHEDULE_STATE_KEY.to_string(), raw, 0);
            }
        }

        // Hydrate verified CommunityIntelligenceBundleV1 priors (Empirical Bayes ±15% bounded)
        // when cached locally (`ROUTE-LEARN-01`). Never blocks on network when offline.
        if let Some(bundle) = crate::models::intelligence_bundle::load_cached_bundle_if_valid(None)
        {
            let mut registry = self.models.write().unwrap();
            let hydrated = registry.apply_community_intelligence_bundle(&bundle);
            tracing::debug!(
                bundle_version = %bundle.bundle_version,
                hydrated,
                "Applied cached CommunityIntelligenceBundleV1 priors during scoreboard refresh"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::config::OrchestratorConfig;
    use crate::models::autonomic::ModelConfidence;
    use crate::orchestrator::Orchestrator;

    fn case(i: usize, passed: bool) -> vox_db::NewModelBenchmarkResult {
        vox_db::NewModelBenchmarkResult {
            run_id: "run-1".into(),
            model_id: "acme/measured-1".into(),
            resolved_model_id: None,
            provider: "openrouter".into(),
            suite: "reasoning".into(),
            task_category: "Reasoning".into(),
            case_id: format!("c-{i}"),
            passed,
            score: if passed { 1.0 } else { 0.0 },
            ttft_ms: Some(100),
            latency_ms: Some(400),
            input_tokens: Some(100),
            output_tokens: Some(50),
            tokens_per_sec: Some(40.0),
            cost_usd: Some(0.0001),
            error_class: None,
            recorded_at_ms: vox_db::now_unix_ms() as i64,
        }
    }

    #[tokio::test]
    async fn the_daemon_refresh_feeds_persisted_bench_results_into_routing() {
        let db = std::sync::Arc::new(
            vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
                .await
                .expect("memory db"),
        );
        for i in 0..10 {
            db.record_model_benchmark_result(&case(i, true))
                .await
                .expect("record bench case");
        }
        let orch = Orchestrator::new(OrchestratorConfig::for_testing()).with_db(db);
        assert!(
            orch.models
                .read()
                .unwrap()
                .bench_evidence("acme/measured-1")
                .is_none()
        );

        orch.refresh_model_scoreboard().await;

        let registry = orch.models.read().unwrap();
        let ev = registry
            .bench_evidence("acme/measured-1")
            .expect("refresh should load the persisted bench evidence");
        assert_eq!((ev.cases, ev.passed), (10, 10));
        assert_eq!(ev.verdict(), Some(ModelConfidence::Confirmed));
    }

    #[tokio::test]
    async fn telemetry_outbox_caps_at_1024_dropping_oldest_entries() {
        use super::MAX_TELEMETRY_OUTBOX_LEN;
        use crate::types::AgentId;

        let orch = Orchestrator::new(OrchestratorConfig::for_testing());
        for idx in 0..(MAX_TELEMETRY_OUTBOX_LEN + 5) {
            let kind = format!("evt-{idx}");
            orch.enqueue_telemetry_outbox(
                AgentId(1),
                None,
                "sess",
                &kind,
                None,
                None,
                None,
                None,
                None,
                None,
            )
            .await;
        }

        let raw = crate::sync_lock::rw_read(&*orch.context_store)
            .get(crate::orchestrator::persistence::PERSISTENCE_OUTBOX_KEY)
            .expect("outbox populated");
        let queue: Vec<serde_json::Value> = serde_json::from_str(&raw).expect("valid json");
        assert_eq!(queue.len(), MAX_TELEMETRY_OUTBOX_LEN);
        assert_eq!(queue[0]["replay"]["event_kind"], "evt-5");
        assert_eq!(
            queue[MAX_TELEMETRY_OUTBOX_LEN - 1]["replay"]["event_kind"],
            format!("evt-{}", MAX_TELEMETRY_OUTBOX_LEN + 4)
        );
    }
}
