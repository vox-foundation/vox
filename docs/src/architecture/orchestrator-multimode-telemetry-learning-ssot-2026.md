---
title: "Orchestrator Multi-Mode Routing & Closed-Loop Telemetry Learning (SSOT)"
description: "Single source of truth for four-clutch model selection, dynamic Google/OpenRouter/MENS endpoint discovery, 404 deprecation tombstoning, and pinned Ed25519 telemetry learning."
category: "Architecture SSOTs"
topic: "model-routing"
domain: "orchestration"
authorship: "llm-generated"
authorship_model: "gemini-4-carbon"
status: "current"
code_anchors:
  - "crates/vox-orchestrator/src/catalog.rs"
  - "crates/vox-orchestrator/src/models/select.rs"
  - "crates/vox-orchestrator/src/models/tombstone.rs"
  - "crates/vox-orchestrator/src/models/intelligence_bundle.rs"
  - "crates/vox-telemetry-otlp/src/project.rs"
  - "crates/vox-cli/src/telemetry_spool.rs"
---

# Orchestrator Multi-Mode Routing & Closed-Loop Telemetry Learning (SSOT)

<!-- kb:summary -->
This document defines the canonical architecture for Vox's four-clutch model router (`free`, `efficiency`, `balanced`, `genius`), decoupled `RiskPosture` verification gates, live multi-provider endpoint discovery (`GoogleDirectCatalog`, `OpenRouterCatalog`, `AnthropicDirectCatalog`, `LiteLLMCatalog`, and `MensCatalog`), HTTP 404 deprecation tombstoning, and closed-loop telemetry feedback from fenced PostgreSQL OTLP ingest on Coolify (external Ops telemetry service) back into `decide()` via pinned Ed25519 `CommunityIntelligenceBundleV1` priors.
<!-- /kb:summary -->

## 1. Unified Four-Clutch Selection (`decide()`) & `RiskPosture` Decoupling

All interactive, autonomous, CLI (`vox model explain`, `vox chat`), daemon (`voxd`), GUI (`ModelSelector`, `DriveConsole`), and MCP (`vox-orchestrator-mcp`) turns resolve models through `vox_orchestrator::models::select::decide()`.

### Four Clutch Profiles (`ClutchProfile`)

| Clutch | Axes `(Cost, Resp, Intel)` | `CostPreference` | Candidate & Tier Policy |
| --- | --- | --- | --- |
| `free` | `(85, 10, 5)` / `(70, 15, 15)` + `force_free_pool` | `Economy` | Strictly `$0.00` (`is_free == true`) models only; paid cloud models are never eligible. |
| `efficiency` | `(55, 30, 15)` | `Economy` | Prefers `ModelTier::Fast` / `Light` cloud models (e.g. `flash-lite`) or verified `>= 2B` local models; excludes `ModelTier::Elite` and `< 2B` unbenchmarked local models on `complexity >= 4`. |
| `balanced` | `(33, 33, 34)` | `Balanced` | Neutral Pareto weights (`0` economy cost skew, `0` zero-cost bonus on unbenchmarked local directories); prefers `ModelTier::Pro` (e.g. `flash`) or gate-passed `>= 9B` local models over `Fast` and `< 9B` unbenchmarked rungs. |
| `genius` | `(15, 15, 70)` | `Performance` | Empirical scorer over `ModelTier::Elite` + `supports_reasoning` candidates (`+0.12` `Elite`, `+0.05` `supports_reasoning`), using `premium_alias` only as a `+0.03` tie-breaker so empirical scoreboard and intelligence bundle priors govern selection. |

### `RiskPosture` Cost Independence

`RiskPosture` (`High`, `Moderate`, `Low`) governs grounding enforcement, Socrates verification thresholds, tool approval tiers, and abstention gates. `mode::effective_axes(clutch, _risk)` and `AiTaskProcessor::process` preserve the active clutch's axes and `CostPreference` across all three risk postures so `RiskPosture::Low` never silently escalates `Free`, `Efficiency`, or `Balanced` turns into `Genius` spend.

### Unpinned `VoxLocal` Reachability Guard

When `intent.prefer_local == false`, `decide()` checks whether a `VoxLocal` server (`VOX_LOCAL_ENDPOINT`, `VoxOrchestratorPopuliInferenceBaseUrl`, or loopback `:11435` within a `15ms` TCP probe) is actually configured and reachable before allowing unserved `mens/runs/*` directories on disk to preempt keyed cloud models. When `intent.prefer_local == true` (MENS spoke evaluation and local-first workflows), local candidates compete unconditionally.

## 2. Dynamic Endpoint Discovery & Automatic 404 Deprecation Tombstoning

1. **Header-Authenticated `GoogleDirectCatalog`**: Queries `https://generativelanguage.googleapis.com/v1beta/models?pageSize=200` using `x-goog-api-key` resolved from Clavis (`SecretId::GeminiApiKey`, zero API keys in URLs), paginates `nextPageToken`, tolerates sparse responses (`#[serde(default)]`), registers generation and embedding models under `google-direct/<slug>` (`canonical_slug = "google/<slug>"`, `PricingSource::GoogleDirect`), and assigns structural tiers without hardcoded versioned vendor literals.
2. **Multi-Provider `LiteLLMCatalog` Hydration**: `ModelRegistry::apply_litellm_pricing` updates exact bare-slug matches across coexisting `google/<slug>`, `google-direct/<slug>`, and `anthropic/<slug>` entries while preserving `GoogleDirect` / `AnthropicDirect` provenance and structural `ModelTier`.
3. **404 Deprecation Tombstoning (`ModelTombstoneLedgerV1`)**: Upstream HTTP `404` or `"no longer available"` responses emit `MODEL_NOT_FOUND:` from `vox_actor_runtime::llm`, record a 7-day TTL entry in `~/.vox/cache/model-tombstones.v1.json` (extracting `"use models/<replacement>"` hints when present), and mark matching models `ModelOperationalStatus::Outage` -> `ModelConfidence::Deprecated` so dead endpoints are immediately excluded from `decide()`.

## 3. Closed-Loop Telemetry Egress & Pinned Ed25519 Bundle Learning

1. **Outbound TLS & Non-Blocking DB Posture**: `vox-http-client` and `vox-telemetry-otlp` load PEM root certificates from `SSL_CERT_FILE` / `CURL_CA_BUNDLE` via `rustls-pemfile` and bypass external HTTP proxies on loopback endpoints. CLI read surfaces (`vox model explain`, `vox model scoreboard`) open `VoxDb` non-blockingly (`<= 250ms`), falling back to `voxd` or cached catalog state within `< 2.0s`.
2. **Deterministic `vox-crypto` Public-Slug BLAKE3 Parity**: `vox-telemetry-otlp` normalizes `vox.install_id` to 64-char lowercase BLAKE3 hex in `to_otlp_log` and `merge_otlp_log_batch`. Public catalog slugs (`google/<slug>`, `google-direct/<slug>` -> `google/<slug>`) hash deterministically via `vox_crypto::secure_hash` (`BLAKE3`) matching `intelligence_bundle::model_id_blake3_hex` 1:1, while local filesystem paths (`/...`, `./...`, `~/...`, `file://...`) remain salted per installation.
3. **Dynamic `< 256 KiB` Spool Batching & Poison-Pill Isolation**: `telemetry_spool::upload_pending_with_account` packs batches under `100` records and `256 KiB`, quarantines unparseable files into `quarantine/`, and isolates individual HTTP `400/413/422` records on batch rejection so valid siblings are uploaded and acknowledged.
4. **Fenced PostgreSQL 17 Ingest & Dual-Scope Pinned Ed25519 Bundles**:
   - The external Ops telemetry service on Coolify (`helios`) inserts validated OTLP batches into `telemetry_ingest.events` as `vox_ingest_app` (`INSERT`-only; `SELECT` denied; privilege vector `t|f|f|t|f|f|t`) and serves `CommunityIntelligenceBundleV1` as `vox_ops_app` (`SELECT`-only on `intelligence_public.*` $k \ge 20, n \ge 50$ views and Bearer-authenticated `intelligence_operator.*` $k \ge 1, n \ge 1$ views).
   - Clients verify `CommunityIntelligenceBundleV1` Ed25519 signatures exclusively against `PINNED_FOUNDATION_BUNDLE_SIGNER_PUBKEYS` (`BundleScope::PublicCommunityK20`) or Clavis `SecretId::VoxTelemetryBundleSignerAllowlist` (`BundleScope::OperatorFleet`), rejecting self-signed unpinned MITM payloads and expired bundles (`expires_at_ms <= now_ms`).
   - Verified routing and benchmark priors blend into `ModelRegistry` via bounded Empirical Bayes ($w_{\text{local}} = \frac{n_{\text{local}}}{n_{\text{local}} + 10}$, clamped to $\pm 0.15$) so future `decide()` selections automatically shift toward empirically higher-performing models.

## Related Documents

- [`docs/src/architecture/telemetry-trust-ssot.md`](telemetry-trust-ssot.md)
- [`docs/src/architecture/centralized-postgres-telemetry-vox-ops-ssot-2026.md`](centralized-postgres-telemetry-vox-ops-ssot-2026.md)
- [`docs/src/reference/secrets-ssot.md`](../reference/secrets-ssot.md)
