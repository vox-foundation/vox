//! vLLM multi-LoRA client with provenance enforcement and LRU eviction.
//!
//! This module provides [`VllmLoraClient`]: a lightweight client that tracks
//! which adapters are currently loaded in a vLLM instance (LRU-bounded), enforces
//! provenance compatibility before loading, and builds well-formed vLLM chat
//! request JSON with guided-decoding attached.
//!
//! No actual HTTP calls are made in unit tests — the "load" bookkeeping is pure
//! in-memory. A real HTTP dispatch layer is left for integration tests (B6.0).

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde_json::Value;

#[cfg(feature = "mens-hf-hub")]
pub use super::spoke_route::resolve_spoke_adapter;
use crate::mens::tensor::adapter_card::AdapterCard;

/// Supported serving engines for Mens hub policy validation (`HUBS-03`, `HUBS-07`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ServingEngineKind {
    Vllm,
    Sglang,
    MlxLocalServer,
    LlamaCpp,
    CandleNative,
    Ollama,
}

/// Hub serving policy checked by [`validate_serving_hub_config`].
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ServingHubPolicy {
    pub engine: ServingEngineKind,
    pub engine_version: String,
    pub max_loras: usize,
    pub max_lora_rank: usize,
    pub deployed_lora_rank: usize,
    pub grammar_constrained: bool,
    /// Late-prompted aLoRA KV-sharing config; validated by [`validate_serving_hub_config`] when set.
    pub alora: Option<AloraLatePromptConfig>,
}

pub(crate) fn parse_hub_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let cleaned = raw.trim().trim_start_matches(['v', 'V']);
    if cleaned.is_empty()
        || cleaned.contains(['-', '+'])
        || cleaned.chars().any(char::is_whitespace)
        || cleaned.starts_with('.')
        || cleaned.ends_with('.')
        || cleaned.contains("..")
    {
        return None;
    }
    let mut parts = cleaned.split('.');
    let major_s = parts.next()?;
    let minor_s = parts.next()?;
    if !major_s.bytes().all(|b| b.is_ascii_digit()) || !minor_s.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let major: u64 = major_s.parse().ok()?;
    let minor: u64 = minor_s.parse().ok()?;
    let patch: u64 = match parts.next() {
        Some(p) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => p.parse().ok()?,
        None => 0,
        Some(_) => return None,
    };
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

fn parse_mlx_pkg_spec(token: &str) -> Option<(&str, &str, &str)> {
    let t = token.trim();
    for op in [">=", "==", "<=", "<", ">", "="] {
        if let Some((pkg, ver)) = t.split_once(op) {
            return Some((pkg.trim(), op, ver.trim()));
        }
    }
    if let Some((pkg, ver)) = t.split_once(char::is_whitespace) {
        return Some((pkg.trim(), ">=", ver.trim()));
    }
    None
}

pub(crate) fn validate_mlx_local_server_version(raw: &str) -> Result<()> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        anyhow::bail!("MlxLocalServer engine_version must not be empty");
    }

    if !trimmed.contains(',') && !trimmed.to_ascii_lowercase().contains("mlx") {
        let ver = parse_hub_semver(trimmed).ok_or_else(|| {
            anyhow::anyhow!(
                "invalid MlxLocalServer engine_version '{raw}'; expected mlx-lm >= 0.32.2"
            )
        })?;
        if ver == (0, 31, 0) || ver < (0, 32, 2) {
            anyhow::bail!(
                "MlxLocalServer version '{raw}' is rejected (0.31.0 is banned; require mlx-lm >= 0.32.2)"
            );
        }
        return Ok(());
    }

    let mut saw_mlx_lm = false;
    for entry in trimmed.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let (pkg, op, ver_raw) = parse_mlx_pkg_spec(entry).ok_or_else(|| {
            anyhow::anyhow!("invalid MlxLocalServer package spec '{entry}' in '{raw}'")
        })?;
        if matches!(op, "<" | "<=") {
            anyhow::bail!(
                "MlxLocalServer spec '{entry}' uses disallowed upper-bound operator '{op}'"
            );
        }
        let ver = parse_hub_semver(ver_raw).ok_or_else(|| {
            anyhow::anyhow!("invalid MlxLocalServer version '{ver_raw}' in '{entry}'")
        })?;
        let pkg_norm = pkg.to_ascii_lowercase();
        if pkg_norm == "mlx-lm" || pkg_norm == "mlx_lm" || pkg_norm == "omlx" {
            if ver == (0, 31, 0) || ver < (0, 32, 2) {
                anyhow::bail!(
                    "MlxLocalServer {pkg} version '{ver_raw}' is rejected (0.31.0 is banned; require >= 0.32.2)"
                );
            }
            saw_mlx_lm = true;
        } else if pkg_norm == "mlx" {
            if ver < (0, 32, 5) {
                anyhow::bail!("MlxLocalServer mlx version '{ver_raw}' is below minimum 0.32.5");
            }
        } else {
            anyhow::bail!("unexpected MlxLocalServer package '{pkg}' in '{raw}'");
        }
    }

    if !saw_mlx_lm {
        anyhow::bail!("MlxLocalServer engine_version '{raw}' must specify mlx-lm >= 0.32.2");
    }
    Ok(())
}

pub(crate) fn validate_llama_cpp_version(raw: &str) -> Result<()> {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if trimmed.is_empty() {
        anyhow::bail!("LlamaCpp engine_version must not be empty");
    }

    let is_banned_literal = lower == "55abc39"
        || lower == "unpatched"
        || lower.starts_with("pre-18993")
        || lower.starts_with("pre-pr-18993")
        || lower.starts_with("pre-#18993");
    if is_banned_literal {
        anyhow::bail!(
            "LlamaCpp engine_version '{raw}' is unpatched / pre-PR #18993 (must be newer than 55abc39)"
        );
    }
    if let Some(build_digits) = lower.strip_prefix('b')
        && !build_digits.is_empty()
        && build_digits.bytes().all(|b| b.is_ascii_digit())
    {
        let build_num: u64 = build_digits.parse().map_err(|_| {
            anyhow::anyhow!("LlamaCpp build tag '{raw}' could not be parsed as b<N>")
        })?;
        if build_num >= 4500 {
            return Ok(());
        }
        anyhow::bail!(
            "LlamaCpp build tag '{raw}' is below minimum b4500 (post-55abc39 / PR #18993+)"
        );
    }

    let is_patched_marker = matches!(
        lower.as_str(),
        "post-55abc39"
            | ">55abc39"
            | "after-55abc39"
            | "pr-18993"
            | "pr-18993+"
            | "pr #18993"
            | "pr #18993+"
            | "pr#18993"
            | "pr#18993+"
            | "#18993"
            | "#18993+"
    );

    if is_patched_marker {
        return Ok(());
    }

    anyhow::bail!(
        "LlamaCpp engine_version '{raw}' must be build >= b4500 or an exact patched tag (post-55abc39, >55abc39, pr-18993+)"
    )
}

/// Validate serving hub engine configuration against `HUBS-03` and `HUBS-07` policy.
pub fn validate_serving_hub_config(cfg: &ServingHubPolicy) -> Result<()> {
    if let Some(alora) = &cfg.alora {
        if cfg.engine != ServingEngineKind::Vllm {
            anyhow::bail!("aLoRA KV prefix sharing is vLLM-only, got {:?}", cfg.engine);
        }
        validate_alora_kv_sharing_config(alora)?;
    }
    match cfg.engine {
        ServingEngineKind::Vllm => {
            let ver = parse_hub_semver(&cfg.engine_version).ok_or_else(|| {
                anyhow::anyhow!(
                    "invalid vLLM engine_version '{}'; expected >= 0.35.0",
                    cfg.engine_version
                )
            })?;
            if ver < (0, 35, 0) {
                anyhow::bail!("vLLM {} is below minimum 0.35.0", cfg.engine_version);
            }
            if cfg.max_loras > 4 {
                anyhow::bail!("vLLM max_loras={} exceeds maximum 4", cfg.max_loras);
            }
            if cfg.max_loras > 0 {
                if cfg.max_lora_rank != cfg.deployed_lora_rank {
                    anyhow::bail!(
                        "vLLM max_lora_rank ({}) must equal deployed_lora_rank ({}) when max_loras > 0",
                        cfg.max_lora_rank,
                        cfg.deployed_lora_rank
                    );
                }
                if !matches!(cfg.deployed_lora_rank, 16 | 32) {
                    anyhow::bail!(
                        "vLLM LoRA rank {} is unsupported; expected 16 or 32 when max_loras > 0",
                        cfg.deployed_lora_rank
                    );
                }
            }
            Ok(())
        }
        ServingEngineKind::Sglang => {
            let ver = parse_hub_semver(&cfg.engine_version).ok_or_else(|| {
                anyhow::anyhow!(
                    "invalid SGLang engine_version '{}'; expected >= 1.0.0",
                    cfg.engine_version
                )
            })?;
            if ver < (1, 0, 0) {
                anyhow::bail!("SGLang {} is below minimum 1.0.0", cfg.engine_version);
            }
            Ok(())
        }
        ServingEngineKind::MlxLocalServer => validate_mlx_local_server_version(&cfg.engine_version),
        ServingEngineKind::LlamaCpp => validate_llama_cpp_version(&cfg.engine_version),
        ServingEngineKind::Ollama => {
            if cfg.max_loras > 0 {
                anyhow::bail!(
                    "Ollama is zero-config fallback only and rejects max_loras={} (> 0)",
                    cfg.max_loras
                );
            }
            if cfg.grammar_constrained {
                anyhow::bail!(
                    "Ollama is zero-config fallback only and rejects grammar_constrained=true"
                );
            }
            Ok(())
        }
        ServingEngineKind::CandleNative => Ok(()),
    }
}

/// `vllm serve` argv for `model` under hub policy. Validates first (fail closed), so a non-compliant
/// engine version, LoRA rank/slot count, or aLoRA config never reaches a launch command.
///
/// `kv_cache_fp8` is opt-in (default off): halves KV memory but can shift outputs, so enable it only
/// after the eval gate passes on the deployed model.
pub fn vllm_serve_args(
    policy: &ServingHubPolicy,
    model: &str,
    kv_cache_fp8: bool,
) -> Result<Vec<String>> {
    if policy.engine != ServingEngineKind::Vllm {
        anyhow::bail!(
            "vllm_serve_args requires the Vllm engine, got {:?}",
            policy.engine
        );
    }
    validate_serving_hub_config(policy)?;
    let mut args = vec!["serve".to_string(), model.to_string()];
    if policy.max_loras > 0 {
        args.extend([
            "--enable-lora".into(),
            "--max-loras".into(),
            policy.max_loras.to_string(),
            "--max-lora-rank".into(),
            policy.max_lora_rank.to_string(),
        ]);
    }
    if kv_cache_fp8 {
        args.extend(["--kv-cache-dtype".into(), "fp8".into()]);
    }
    Ok(args)
}

/// Target modules configured for Activated LoRA (`aLoRA`) adaptation (`CANARY-07`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AloraTargetModules {
    AllLinear,
    AttentionOnly,
}

/// Configuration for late-prompted `aLoRA` KV prefix sharing on `vLLM >= 0.35.0` (`CANARY-07`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AloraLatePromptConfig {
    pub vllm_version: String,
    pub promoted_spoke_count: usize,
    pub lora_rank: usize,
    pub target_modules: AloraTargetModules,
    pub invocation_token_index: usize,
    pub pre_invocation_adapter_id: Option<String>,
}

/// Validate `aLoRA` physical prefix KV sharing invariants (`CANARY-07`).
pub fn validate_alora_kv_sharing_config(cfg: &AloraLatePromptConfig) -> Result<()> {
    let ver = parse_hub_semver(&cfg.vllm_version).ok_or_else(|| {
        anyhow::anyhow!(
            "invalid vLLM version '{}'; expected >= 0.35.0",
            cfg.vllm_version
        )
    })?;
    if ver < (0, 35, 0) {
        anyhow::bail!(
            "vLLM {} is below minimum 0.35.0 required for aLoRA KV prefix sharing",
            cfg.vllm_version
        );
    }
    if cfg.promoted_spoke_count < 2 {
        anyhow::bail!(
            "aLoRA physical prefix KV sharing requires promoted_spoke_count >= 2, got {}",
            cfg.promoted_spoke_count
        );
    }
    if cfg.lora_rank < 16 {
        anyhow::bail!("aLoRA requires lora_rank >= 16, got {}", cfg.lora_rank);
    }
    if cfg.target_modules != AloraTargetModules::AllLinear {
        anyhow::bail!("aLoRA requires target_modules == AllLinear; AttentionOnly is rejected");
    }
    if cfg.invocation_token_index == 0 {
        anyhow::bail!("aLoRA requires invocation_token_index > 0");
    }
    if let Some(ref adapter_id) = cfg.pre_invocation_adapter_id {
        anyhow::bail!(
            "aLoRA causal decoder invariance requires pre_invocation_adapter_id == None, got '{}'",
            adapter_id
        );
    }
    Ok(())
}

/// A single adapter slot tracked by the client.
#[derive(Debug, Clone)]
pub struct AdapterEntry {
    pub name: String,
    pub path: PathBuf,
    pub card: AdapterCard,
}

/// In-memory LRU tracker for adapters loaded into a vLLM instance.
///
/// The client does NOT make HTTP calls directly — callers are responsible for
/// issuing the actual `/v1/load_lora_adapter` and `/v1/unload_lora_adapter`
/// requests. This struct tracks which adapters the instance currently holds and
/// enforces provenance + capacity invariants.
#[derive(Debug)]
pub struct VllmLoraClient {
    /// Base URL of the vLLM server (e.g., "http://localhost:8000").
    pub base_url: String,
    /// Names of currently-loaded adapters in LRU order (front = oldest).
    lru_order: VecDeque<String>,
    /// The actual entries, keyed by adapter name.
    loaded: HashMap<String, AdapterEntry>,
    /// Maximum number of adapters the vLLM instance can hold simultaneously.
    max_loaded: usize,
}

impl VllmLoraClient {
    /// Create a new client pointed at `base_url` with the given adapter capacity.
    ///
    /// `max_loaded` is clamped to `>= 1` so release builds never construct a zero-capacity LRU.
    pub fn new(base_url: String, max_loaded: usize) -> Self {
        let max_loaded = max_loaded.max(1);
        Self {
            base_url,
            lru_order: VecDeque::new(),
            loaded: HashMap::new(),
            max_loaded,
        }
    }

    /// Returns the name of the adapter that would be evicted next (the LRU entry), if any.
    pub fn lru_eviction_candidate(&self) -> Option<&str> {
        self.lru_order.front().map(String::as_str)
    }

    /// Returns `true` if the named adapter is currently tracked as loaded.
    pub fn is_loaded(&self, name: &str) -> bool {
        self.loaded.contains_key(name)
    }

    /// How many adapters are currently tracked as loaded.
    pub fn loaded_count(&self) -> usize {
        self.loaded.len()
    }

    /// Idempotent load: if the adapter is already tracked, refresh its LRU position
    /// and return `Ok(())`. Otherwise verify provenance compatibility, evict the LRU
    /// entry if at capacity, and insert the new entry.
    ///
    /// Returns `Err` if `card.is_compatible_with(serve_rung, serve_quant)` is false.
    ///
    /// # Note on HTTP
    /// Callers are expected to issue the actual HTTP load/unload calls to vLLM
    /// *around* this method. The evicted name (if any) can be retrieved via
    /// [`Self::lru_eviction_candidate`] *before* calling `ensure_adapter_loaded` when
    /// `loaded_count() == max_loaded` and the adapter is not yet tracked.
    pub fn ensure_adapter_loaded(
        &mut self,
        name: &str,
        path: &Path,
        card: &AdapterCard,
        serve_rung: &str,
        serve_quant: &str,
    ) -> Result<()> {
        // Provenance check first — even for idempotent re-loads.
        if !card.is_compatible_with(serve_rung, serve_quant) {
            anyhow::bail!(
                "adapter '{}' provenance mismatch: card rung={} quant={}, serve expects rung={} quant={}",
                name,
                card.base_rung,
                card.quantization,
                serve_rung,
                serve_quant,
            );
        }

        if self.loaded.contains_key(name) {
            // Already loaded: refresh LRU position (move to back = most recently used).
            self.lru_order.retain(|n| n != name);
            self.lru_order.push_back(name.to_string());
            return Ok(());
        }

        // Evict LRU entry if at capacity.
        if self.loaded.len() >= self.max_loaded
            && let Some(evict_name) = self.lru_order.pop_front()
        {
            self.loaded.remove(&evict_name);
        }

        // Insert new entry.
        self.lru_order.push_back(name.to_string());
        self.loaded.insert(
            name.to_string(),
            AdapterEntry {
                name: name.to_string(),
                path: path.to_path_buf(),
                card: card.clone(),
            },
        );

        Ok(())
    }

    /// Build a vLLM `/v1/chat/completions` request JSON for the given task and adapter.
    ///
    /// Sets `model` to `adapter_name` (how vLLM selects the LoRA) and merges
    /// `guided_json` from `tool_schema` for constrained decoding.
    ///
    /// The guided-decoding field is embedded inline (vox-orchestrator-mcp is not a
    /// dependency of vox-populi; the schema is merged directly per the vLLM API).
    pub fn build_chat(&self, task: &str, adapter_name: &str, tool_schema: &Value) -> Value {
        serde_json::json!({
            "model": adapter_name,
            "messages": [
                { "role": "user", "content": task }
            ],
            "guided_json": tool_schema,
            "temperature": 0.0,
            "max_tokens": 512,
        })
    }

    /// Build a late-prompted `aLoRA` `/v1/chat/completions` request JSON (`CANARY-07`).
    ///
    /// Places `shared_system_prompt` and `history` verbatim at the front of `messages`
    /// with zero spoke-specific header mutation at token 0 so prefix KV blocks before
    /// `t_invoke` hash with `prefix_adapter_id = null` and are physically shared across
    /// the base model and all co-resident `aLoRA` spokes.
    pub fn build_alora_late_prompt_chat(
        &self,
        shared_system_prompt: &str,
        history: &[(String, String)],
        invocation_trigger: &str,
        adapter_name: &str,
        cfg: &AloraLatePromptConfig,
    ) -> Result<Value> {
        validate_alora_kv_sharing_config(cfg)?;
        if adapter_name.trim().is_empty() {
            anyhow::bail!("aLoRA adapter_name must not be empty");
        }
        if invocation_trigger.trim().is_empty() {
            anyhow::bail!("aLoRA invocation_trigger must not be empty");
        }
        if !history.len().is_multiple_of(2) {
            anyhow::bail!(
                "aLoRA history must contain complete user/assistant turn pairs before invocation_trigger"
            );
        }
        for (idx, (role, _)) in history.iter().enumerate() {
            let expected = if idx % 2 == 0 { "user" } else { "assistant" };
            if role != expected {
                anyhow::bail!(
                    "aLoRA history role at index {idx} must be '{expected}', got '{role}'"
                );
            }
        }

        let mut messages = Vec::with_capacity(2 + history.len());
        messages.push(serde_json::json!({
            "role": "system",
            "content": shared_system_prompt,
        }));
        for (role, content) in history {
            messages.push(serde_json::json!({
                "role": role,
                "content": content,
            }));
        }
        messages.push(serde_json::json!({
            "role": "user",
            "content": invocation_trigger,
        }));

        Ok(serde_json::json!({
            "model": adapter_name,
            "messages": messages,
            "alora": {
                "adapter": adapter_name,
                "t_invoke": cfg.invocation_token_index,
                "prefix_adapter_id": null,
                "rank": cfg.lora_rank,
                "target_modules": "all-linear",
            },
            "temperature": 0.0,
            "max_tokens": 512,
        }))
    }

    /// Multi-spoke dispatch: one late-prompted aLoRA request per spoke adapter, all sharing the same
    /// prefix so vLLM reuses the KV blocks. `cfg.promoted_spoke_count` is set to `spokes.len()`.
    pub fn build_alora_spoke_requests(
        &self,
        shared_system_prompt: &str,
        history: &[(String, String)],
        invocation_trigger: &str,
        spokes: &[&str],
        cfg: &AloraLatePromptConfig,
    ) -> Result<Vec<Value>> {
        let cfg = AloraLatePromptConfig {
            promoted_spoke_count: spokes.len(),
            ..cfg.clone()
        };
        spokes
            .iter()
            .map(|s| {
                self.build_alora_late_prompt_chat(
                    shared_system_prompt,
                    history,
                    invocation_trigger,
                    s,
                    &cfg,
                )
            })
            .collect()
    }

    /// Multi-spoke dispatch: build the aLoRA requests (gated by [`validate_alora_kv_sharing_config`])
    /// and POST each to `{base_url}/v1/chat/completions`, returning the responses in spoke order.
    /// Sequential on purpose: the first request warms the shared prefix KV blocks.
    ///
    /// UNVERIFIED against real vLLM: the `alora` request field (`adapter`, `t_invoke`,
    /// `prefix_adapter_id`, `rank`, `target_modules`) is this repo's schema, checked only against a
    /// loopback mock. Operator check: run against `vllm>=0.35.0` with two promoted aLoRA adapters and
    /// confirm prefix-cache hits in `/metrics` before relying on KV sharing.
    #[cfg(feature = "mens-hf-hub")]
    pub async fn dispatch_alora_spokes(
        &self,
        shared_system_prompt: &str,
        history: &[(String, String)],
        invocation_trigger: &str,
        spokes: &[&str],
        cfg: &AloraLatePromptConfig,
    ) -> Result<Vec<Value>> {
        let reqs = self.build_alora_spoke_requests(
            shared_system_prompt,
            history,
            invocation_trigger,
            spokes,
            cfg,
        )?;
        let url = format!(
            "{}/v1/chat/completions",
            self.base_url.trim_end_matches('/')
        );
        let http = reqwest::Client::new();
        let mut out = Vec::with_capacity(reqs.len());
        for body in reqs {
            let resp = http
                .post(&url)
                .json(&body)
                .send()
                .await?
                .error_for_status()?;
            out.push(resp.json::<Value>().await?);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_card(rung: &str, quant: &str) -> AdapterCard {
        AdapterCard::for_test(rung, quant)
    }

    fn fake_path() -> &'static Path {
        Path::new("/fake/adapter_model.safetensors")
    }

    // ── B6.1 Test 1: idempotent load ────────────────────────────────────────

    #[test]
    fn ensure_adapter_loaded_is_idempotent() {
        let mut client = VllmLoraClient::new("http://localhost:8000".into(), 4);
        let card = make_card("qwen3_16g", "qlora");

        client
            .ensure_adapter_loaded("vox-lang", fake_path(), &card, "qwen3_16g", "qlora")
            .expect("first load must succeed");
        client
            .ensure_adapter_loaded("vox-lang", fake_path(), &card, "qwen3_16g", "qlora")
            .expect("second load must succeed (idempotent)");

        assert_eq!(
            client.loaded_count(),
            1,
            "loading the same adapter twice must not create two entries"
        );
    }

    // ── B6.1 Test 2: rung mismatch ───────────────────────────────────────────

    #[test]
    fn load_rejects_rung_mismatch() {
        let mut client = VllmLoraClient::new("http://localhost:8000".into(), 4);
        let card = make_card("qwen3_16g", "qlora"); // card says 16g

        let result = client.ensure_adapter_loaded(
            "vox-lang",
            fake_path(),
            &card,
            "qwen3_24g", // serve expects 24g → mismatch
            "qlora",
        );

        assert!(
            result.is_err(),
            "loading with serve_rung != card.base_rung must return Err"
        );
        assert_eq!(
            client.loaded_count(),
            0,
            "failed load must not insert an entry"
        );
    }

    // ── B6.1 Test 3: quant mismatch ─────────────────────────────────────────

    #[test]
    fn load_rejects_quant_mismatch() {
        let mut client = VllmLoraClient::new("http://localhost:8000".into(), 4);
        let card = make_card("qwen3_16g", "qlora"); // card says qlora

        let result = client.ensure_adapter_loaded(
            "vox-lang",
            fake_path(),
            &card,
            "qwen3_16g",
            "lora", // serve expects lora → mismatch
        );

        assert!(
            result.is_err(),
            "loading with serve_quant != card.quantization must return Err"
        );
        assert_eq!(
            client.loaded_count(),
            0,
            "failed load must not insert an entry"
        );
    }

    // ── B6.1 Test 4: build_chat sets model and guided_json ──────────────────

    #[test]
    fn build_chat_sets_model_and_guided_json() {
        let client = VllmLoraClient::new("http://localhost:8000".into(), 4);
        let schema = serde_json::json!({
            "type": "object",
            "properties": { "result": { "type": "string" } },
            "required": ["result"]
        });

        let req = client.build_chat("Write a hello world in Vox", "vox-lang-adapter", &schema);

        assert_eq!(
            req["model"].as_str(),
            Some("vox-lang-adapter"),
            "model field must equal the adapter name"
        );
        assert!(
            req.get("guided_json").is_some(),
            "guided_json key must be present"
        );
        assert_eq!(
            req["guided_json"]["type"].as_str(),
            Some("object"),
            "guided_json must embed the provided schema"
        );
    }

    // ── B6.1 Test 5: LRU eviction ───────────────────────────────────────────

    #[test]
    fn lru_evicts_oldest_on_overflow() {
        let mut client = VllmLoraClient::new("http://localhost:8000".into(), 1);
        let card = make_card("qwen3_16g", "qlora");

        // Load adapter A — fills capacity.
        client
            .ensure_adapter_loaded(
                "adapter-a",
                Path::new("/a/adapter_model.safetensors"),
                &card,
                "qwen3_16g",
                "qlora",
            )
            .expect("load A");

        assert!(client.is_loaded("adapter-a"), "A should be loaded");
        assert_eq!(client.loaded_count(), 1);

        // Load adapter B — A is LRU and must be evicted.
        client
            .ensure_adapter_loaded(
                "adapter-b",
                Path::new("/b/adapter_model.safetensors"),
                &card,
                "qwen3_16g",
                "qlora",
            )
            .expect("load B");

        assert!(
            !client.is_loaded("adapter-a"),
            "adapter-a (LRU) must have been evicted when adapter-b was loaded at max_loaded=1"
        );
        assert!(client.is_loaded("adapter-b"), "adapter-b must be loaded");
        assert_eq!(client.loaded_count(), 1);
    }

    // ── Extra: LRU order after refresh ──────────────────────────────────────

    #[test]
    fn lru_refresh_on_second_access_updates_order() {
        let mut client = VllmLoraClient::new("http://localhost:8000".into(), 2);
        let card = make_card("qwen3_16g", "qlora");

        // Load A then B.
        client
            .ensure_adapter_loaded(
                "adapter-a",
                Path::new("/a/adapter_model.safetensors"),
                &card,
                "qwen3_16g",
                "qlora",
            )
            .unwrap();
        client
            .ensure_adapter_loaded(
                "adapter-b",
                Path::new("/b/adapter_model.safetensors"),
                &card,
                "qwen3_16g",
                "qlora",
            )
            .unwrap();

        // Re-access A → A becomes MRU.
        client
            .ensure_adapter_loaded(
                "adapter-a",
                Path::new("/a/adapter_model.safetensors"),
                &card,
                "qwen3_16g",
                "qlora",
            )
            .unwrap();

        // Now load C at max_loaded=2 → B should be evicted (it is LRU now).
        let mut client2 = VllmLoraClient::new("http://localhost:8000".into(), 2);
        let card2 = make_card("qwen3_16g", "qlora");
        client2
            .ensure_adapter_loaded(
                "adapter-a",
                Path::new("/a/adapter_model.safetensors"),
                &card2,
                "qwen3_16g",
                "qlora",
            )
            .unwrap();
        client2
            .ensure_adapter_loaded(
                "adapter-b",
                Path::new("/b/adapter_model.safetensors"),
                &card2,
                "qwen3_16g",
                "qlora",
            )
            .unwrap();
        // Re-access A so B becomes LRU.
        client2
            .ensure_adapter_loaded(
                "adapter-a",
                Path::new("/a/adapter_model.safetensors"),
                &card2,
                "qwen3_16g",
                "qlora",
            )
            .unwrap();
        client2
            .ensure_adapter_loaded(
                "adapter-c",
                Path::new("/c/adapter_model.safetensors"),
                &card2,
                "qwen3_16g",
                "qlora",
            )
            .unwrap();

        assert!(
            !client2.is_loaded("adapter-b"),
            "B must be evicted because A was refreshed (B is LRU)"
        );
        assert!(client2.is_loaded("adapter-a"), "A must still be loaded");
        assert!(client2.is_loaded("adapter-c"), "C must be loaded");
    }

    fn policy(engine: ServingEngineKind, engine_version: &str) -> ServingHubPolicy {
        ServingHubPolicy {
            engine,
            engine_version: engine_version.to_string(),
            max_loras: 0,
            max_lora_rank: 0,
            deployed_lora_rank: 0,
            grammar_constrained: false,
            alora: None,
        }
    }

    #[test]
    fn validate_serving_hub_config_accepts_compliant_engines() {
        let mut vllm = policy(ServingEngineKind::Vllm, "0.35.0");
        vllm.max_loras = 4;
        vllm.max_lora_rank = 16;
        vllm.deployed_lora_rank = 16;
        validate_serving_hub_config(&vllm).expect("vLLM 0.35.0 rank 16");

        vllm.max_lora_rank = 32;
        vllm.deployed_lora_rank = 32;
        validate_serving_hub_config(&vllm).expect("vLLM 0.35.0 rank 32");

        let sglang = policy(ServingEngineKind::Sglang, "1.0.0");
        validate_serving_hub_config(&sglang).expect("SGLang 1.0.0");

        validate_serving_hub_config(&policy(
            ServingEngineKind::MlxLocalServer,
            "mlx>=0.32.5,mlx-lm>=0.32.2",
        ))
        .expect("MLX compound versions");
        validate_serving_hub_config(&policy(ServingEngineKind::MlxLocalServer, "0.32.2"))
            .expect("MLX single semver");

        for ver in ["post-55abc39", ">55abc39", "pr-18993+", "b4500", "b5000"] {
            validate_serving_hub_config(&policy(ServingEngineKind::LlamaCpp, ver))
                .unwrap_or_else(|e| panic!("expected LlamaCpp '{ver}' to pass: {e}"));
        }

        validate_serving_hub_config(&policy(ServingEngineKind::CandleNative, "0.1.0"))
            .expect("CandleNative allowed cleanly");
        validate_serving_hub_config(&policy(ServingEngineKind::Ollama, "0.5.0"))
            .expect("Ollama zero-config fallback allowed");
    }

    #[test]
    fn validate_serving_hub_config_rejects_non_compliant_configs() {
        // vLLM version, max_loras, and rank constraints (including pre-release and trailing dots)
        for bad_vllm in ["0.34.9", "0.35.0-rc1", "0.35.0+meta", "0.35.0."] {
            assert!(
                validate_serving_hub_config(&policy(ServingEngineKind::Vllm, bad_vllm)).is_err(),
                "expected vLLM '{bad_vllm}' to be rejected"
            );
        }

        let mut too_many_loras = policy(ServingEngineKind::Vllm, "0.35.0");
        too_many_loras.max_loras = 5;
        too_many_loras.max_lora_rank = 16;
        too_many_loras.deployed_lora_rank = 16;
        assert!(validate_serving_hub_config(&too_many_loras).is_err());

        let mut mismatched_rank = policy(ServingEngineKind::Vllm, "0.35.0");
        mismatched_rank.max_loras = 2;
        mismatched_rank.max_lora_rank = 32;
        mismatched_rank.deployed_lora_rank = 16;
        assert!(validate_serving_hub_config(&mismatched_rank).is_err());

        let mut unsupported_rank = policy(ServingEngineKind::Vllm, "0.35.0");
        unsupported_rank.max_loras = 1;
        unsupported_rank.max_lora_rank = 64;
        unsupported_rank.deployed_lora_rank = 64;
        assert!(validate_serving_hub_config(&unsupported_rank).is_err());

        // SGLang < 1.0.0
        assert!(validate_serving_hub_config(&policy(ServingEngineKind::Sglang, "0.9.9")).is_err());

        // MlxLocalServer 0.31.0 and < 0.32.2 / mlx < 0.32.5
        for bad_mlx in [
            "0.31.0",
            "0.32.1",
            "mlx>=0.32.4,mlx-lm>=0.32.2",
            "mlx>=0.32.5,mlx-lm>=0.31.0",
            "mlx>=0.32.5",
        ] {
            assert!(
                validate_serving_hub_config(&policy(ServingEngineKind::MlxLocalServer, bad_mlx))
                    .is_err(),
                "expected MlxLocalServer '{bad_mlx}' to be rejected"
            );
        }

        // LlamaCpp unpatched / pre-PR #18993 / arbitrary hex
        for bad_llama in [
            "55abc39",
            "unpatched",
            "b4000",
            "b4499",
            "pre-18993",
            "deadbeef1234",
            "1234567",
        ] {
            assert!(
                validate_serving_hub_config(&policy(ServingEngineKind::LlamaCpp, bad_llama))
                    .is_err(),
                "expected LlamaCpp '{bad_llama}' to be rejected"
            );
        }

        // Ollama rejects multi-LoRA and grammar constraints
        let mut ollama_lora = policy(ServingEngineKind::Ollama, "0.5.0");
        ollama_lora.max_loras = 1;
        assert!(validate_serving_hub_config(&ollama_lora).is_err());

        let mut ollama_grammar = policy(ServingEngineKind::Ollama, "0.5.0");
        ollama_grammar.grammar_constrained = true;
        assert!(validate_serving_hub_config(&ollama_grammar).is_err());
    }

    fn valid_alora_config() -> AloraLatePromptConfig {
        AloraLatePromptConfig {
            vllm_version: "0.35.0".to_string(),
            promoted_spoke_count: 2,
            lora_rank: 32,
            target_modules: AloraTargetModules::AllLinear,
            invocation_token_index: 1024,
            pre_invocation_adapter_id: None,
        }
    }

    #[test]
    fn validate_alora_kv_sharing_config_accepts_v0_35_r32_all_linear() {
        let cfg = valid_alora_config();
        validate_alora_kv_sharing_config(&cfg).expect("vLLM 0.35.0 r=32 all-linear should pass");
    }

    #[test]
    fn validate_alora_kv_sharing_config_rejects_fewer_than_two_spokes() {
        for count in [0, 1] {
            let mut cfg = valid_alora_config();
            cfg.promoted_spoke_count = count;
            assert!(
                validate_alora_kv_sharing_config(&cfg).is_err(),
                "promoted_spoke_count={count} must be rejected"
            );
        }
    }

    #[test]
    fn validate_alora_kv_sharing_config_rejects_attention_only() {
        let mut cfg = valid_alora_config();
        cfg.target_modules = AloraTargetModules::AttentionOnly;
        assert!(
            validate_alora_kv_sharing_config(&cfg).is_err(),
            "AttentionOnly must be rejected"
        );
    }

    #[test]
    fn validate_alora_kv_sharing_config_rejects_low_rank() {
        let mut cfg = valid_alora_config();
        cfg.lora_rank = 8;
        assert!(
            validate_alora_kv_sharing_config(&cfg).is_err(),
            "lora_rank < 16 must be rejected"
        );
    }

    #[test]
    fn validate_alora_kv_sharing_config_rejects_pre_invocation_adapter_id() {
        let mut cfg = valid_alora_config();
        cfg.pre_invocation_adapter_id = Some("vox-lang".to_string());
        assert!(
            validate_alora_kv_sharing_config(&cfg).is_err(),
            "Some(pre_invocation_adapter_id) must be rejected"
        );
    }

    #[test]
    fn validate_alora_kv_sharing_config_rejects_vllm_below_0_35_0() {
        for bad_ver in ["0.34.9", "0.34.0", "invalid"] {
            let mut cfg = valid_alora_config();
            cfg.vllm_version = bad_ver.to_string();
            assert!(
                validate_alora_kv_sharing_config(&cfg).is_err(),
                "vLLM '{bad_ver}' must be rejected"
            );
        }
    }

    #[test]
    fn build_alora_late_prompt_chat_keeps_prefix_invariant_across_adapters() {
        let client = VllmLoraClient::new("http://localhost:8000".into(), 4);
        let cfg = valid_alora_config();
        let system_prompt = "You are the Vox orchestrator base model.";
        let history = vec![
            ("user".to_string(), "Inspect crate graph.".to_string()),
            ("assistant".to_string(), "Checked layers.toml.".to_string()),
        ];

        let req_lang = client
            .build_alora_late_prompt_chat(
                system_prompt,
                &history,
                "<invoke:vox-lang> emit fn main",
                "vox-lang",
                &cfg,
            )
            .expect("vox-lang late-prompt request should succeed");

        let req_arch = client
            .build_alora_late_prompt_chat(
                system_prompt,
                &history,
                "<invoke:vox-arch> check boundaries",
                "vox-arch",
                &cfg,
            )
            .expect("vox-arch late-prompt request should succeed");

        assert_eq!(req_lang["messages"][0], req_arch["messages"][0]);
        assert_eq!(req_lang["messages"][0]["role"], "system");
        assert_eq!(req_lang["messages"][0]["content"], system_prompt);
        assert_eq!(req_lang["messages"][1], req_arch["messages"][1]);
        assert_eq!(req_lang["messages"][2], req_arch["messages"][2]);
        assert_eq!(req_lang["messages"][3]["role"], "user");
        assert_eq!(
            req_lang["messages"][3]["content"],
            "<invoke:vox-lang> emit fn main"
        );
        assert_eq!(req_arch["messages"][3]["role"], "user");
        assert_eq!(
            req_arch["messages"][3]["content"],
            "<invoke:vox-arch> check boundaries"
        );

        assert_eq!(req_lang["model"], "vox-lang");
        assert_eq!(req_lang["alora"]["adapter"], "vox-lang");
        assert_eq!(req_lang["alora"]["t_invoke"], 1024);
        assert!(req_lang["alora"]["prefix_adapter_id"].is_null());
        assert_eq!(req_lang["alora"]["rank"], 32);
        assert_eq!(req_lang["alora"]["target_modules"], "all-linear");

        assert_eq!(req_arch["model"], "vox-arch");
        assert_eq!(req_arch["alora"]["adapter"], "vox-arch");
        assert!(req_arch["alora"]["prefix_adapter_id"].is_null());
    }

    #[test]
    fn alora_rejects_zero_invocation_index_empty_fields_and_invalid_history_roles() {
        let client = VllmLoraClient::new("http://localhost:8000".into(), 0);
        assert_eq!(client.loaded_count(), 0);
        let card = make_card("qwen3_16g", "qlora");
        let mut client_clamped = client;
        client_clamped
            .ensure_adapter_loaded("a1", fake_path(), &card, "qwen3_16g", "qlora")
            .expect("max_loaded=0 clamps to 1");
        assert_eq!(client_clamped.loaded_count(), 1);

        let mut bad_idx = valid_alora_config();
        bad_idx.invocation_token_index = 0;
        assert!(validate_alora_kv_sharing_config(&bad_idx).is_err());

        let cfg = valid_alora_config();
        let valid_hist = vec![
            ("user".to_string(), "hi".to_string()),
            ("assistant".to_string(), "hello".to_string()),
        ];
        assert!(
            client_clamped
                .build_alora_late_prompt_chat("sys", &valid_hist, "go", "  ", &cfg)
                .is_err()
        );
        assert!(
            client_clamped
                .build_alora_late_prompt_chat("sys", &valid_hist, "  ", "vox-lang", &cfg)
                .is_err()
        );
        let odd_hist = vec![("user".to_string(), "hi".to_string())];
        assert!(
            client_clamped
                .build_alora_late_prompt_chat("sys", &odd_hist, "go", "vox-lang", &cfg)
                .is_err()
        );
        let bad_role_hist = vec![
            ("assistant".to_string(), "hi".to_string()),
            ("user".to_string(), "hello".to_string()),
        ];
        assert!(
            client_clamped
                .build_alora_late_prompt_chat("sys", &bad_role_hist, "go", "vox-lang", &cfg)
                .is_err()
        );
    }

    #[test]
    fn serving_policy_validates_alora_and_serve_args_fp8_is_opt_in() {
        let mut p = policy(ServingEngineKind::Vllm, "0.35.0");
        p.max_loras = 4;
        p.max_lora_rank = 32;
        p.deployed_lora_rank = 32;
        p.alora = Some(valid_alora_config());
        let args = vllm_serve_args(&p, "ns/model", false).unwrap();
        assert!(args.contains(&"--max-loras".to_string()));
        assert!(!args.contains(&"--kv-cache-dtype".to_string()));
        let fp8 = vllm_serve_args(&p, "ns/model", true).unwrap();
        assert_eq!(fp8[fp8.len() - 2..], ["--kv-cache-dtype", "fp8"]);

        // aLoRA misconfig is rejected through the serving-policy path, and the launch never builds.
        p.alora.as_mut().unwrap().target_modules = AloraTargetModules::AttentionOnly;
        assert!(validate_serving_hub_config(&p).is_err());
        assert!(vllm_serve_args(&p, "ns/model", false).is_err());
        let mut sg = policy(ServingEngineKind::Sglang, "1.0.0");
        sg.alora = Some(valid_alora_config());
        assert!(validate_serving_hub_config(&sg).is_err());
    }

    #[test]
    fn multi_spoke_alora_requests_share_prefix() {
        let client = VllmLoraClient::new("http://localhost:8000".into(), 4);
        let reqs = client
            .build_alora_spoke_requests("sys", &[], "go", &["a", "b"], &valid_alora_config())
            .unwrap();
        assert_eq!(reqs.len(), 2);
        assert_eq!(reqs[0]["messages"], reqs[1]["messages"]);
        assert_ne!(reqs[0]["model"], reqs[1]["model"]);
        assert!(
            client
                .build_alora_spoke_requests("sys", &[], "go", &["a"], &valid_alora_config())
                .is_err(),
            "single spoke cannot share a prefix"
        );
    }

    /// Loopback mock: one canned JSON reply per connection; records each request body.
    #[cfg(feature = "mens-hf-hub")]
    fn mock_vllm(n: usize) -> (String, std::thread::JoinHandle<Vec<Value>>) {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let h = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for _ in 0..n {
                let (mut s, _) = l.accept().unwrap();
                let mut buf = Vec::new();
                let mut chunk = [0u8; 4096];
                let body = loop {
                    let k = s.read(&mut chunk).unwrap();
                    buf.extend_from_slice(&chunk[..k]);
                    let text = String::from_utf8_lossy(&buf).to_string();
                    if let Some(i) = text.find("\r\n\r\n") {
                        let len = text[..i]
                            .lines()
                            .find_map(|l| {
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|v| v.trim().parse::<usize>().unwrap())
                            })
                            .unwrap_or(0);
                        if buf.len() >= i + 4 + len {
                            break text[i + 4..i + 4 + len].to_string();
                        }
                    }
                };
                seen.push(serde_json::from_str(&body).unwrap());
                let reply = r#"{"choices":[{"message":{"content":"ok"}}]}"#;
                write!(s, "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{reply}", reply.len()).unwrap();
            }
            seen
        });
        (url, h)
    }

    #[cfg(feature = "mens-hf-hub")]
    #[tokio::test(flavor = "multi_thread")]
    async fn dispatch_alora_spokes_posts_one_request_per_spoke_to_loopback() {
        let (url, h) = mock_vllm(2);
        let client = VllmLoraClient::new(url, 4);
        let out = client
            .dispatch_alora_spokes("sys", &[], "go", &["a", "b"], &valid_alora_config())
            .await
            .unwrap();
        assert_eq!(out.len(), 2);
        let seen = h.join().unwrap();
        assert_eq!(seen[0]["model"], "a");
        assert_eq!(seen[1]["alora"]["adapter"], "b");
        // Invalid config never reaches the wire.
        let mut bad = valid_alora_config();
        bad.vllm_version = "0.34.0".into();
        assert!(
            client
                .dispatch_alora_spokes("sys", &[], "go", &["a", "b"], &bad)
                .await
                .is_err()
        );
    }
}
