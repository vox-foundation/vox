use serde::{Deserialize, Serialize};
use vox_secrets::{SecretId, resolve_secret};

/// AI provider for code review — superset of `AiProvider`, with OpenRouter
/// and OpenAI-compatible endpoints added.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "provider", rename_all = "lowercase")]
pub enum ReviewProvider {
    /// OpenRouter — aggregator supporting Claude, GPT-4o, Gemini Pro, and free models.
    /// Uses the OpenAI-compatible `/chat/completions` API.
    /// Set `OPENROUTER_API_KEY` env var or provide `api_key` directly.
    OpenRouter {
        /// API key; empty means resolve from `OPENROUTER_API_KEY` when the client runs.
        #[serde(default, skip_serializing)]
        api_key: String,
        /// Model identifier, e.g. `"anthropic/claude-sonnet-4.6"`.
        #[serde(default = "default_openrouter_model")]
        model: String,
        /// Your site URL (required by OpenRouter TOS, used in `HTTP-Referer`).
        #[serde(default = "default_site_url")]
        site_url: String,
    },
    /// OpenAI-compatible endpoint — defaults to api.openai.com but can be
    /// overridden for local servers (LMStudio, vLLM, etc.).
    OpenAi {
        /// API key; empty means resolve from `OPENAI_API_KEY` when the client runs.
        #[serde(default, skip_serializing)]
        api_key: String,
        /// Chat model id (e.g. `gpt-5-mini`) passed to `/chat/completions`.
        #[serde(default = "default_openai_model")]
        model: String,
        /// Base URL, e.g. `"https://api.openai.com/v1"`.
        #[serde(default = "default_openai_base_url")]
        base_url: String,
    },
    /// Google Gemini Flash free tier.
    Gemini {
        #[serde(default, skip_serializing)]
        /// Google AI Studio key; empty means resolve from `GEMINI_API_KEY` when the client runs.
        api_key: String,
        #[serde(default = "default_gemini_model")]
        /// Gemini model id (e.g. `gemini-3-flash`).
        model: String,
    },
    /// Local Ollama instance — zero auth, zero cost.
    Ollama {
        #[serde(default = "default_ollama_url")]
        /// Base URL for Ollama (no `/v1` suffix); resolved via `local_ollama_populi_base_url()`.
        url: String,
        #[serde(default = "default_ollama_model")]
        /// Tag pulled into Ollama (e.g. `codellama`).
        model: String,
    },
    /// Pollinations.ai — always available, no auth.
    Pollinations {
        #[serde(default = "default_pollinations_model")]
        /// Pollinations model slug (their API’s `model` parameter).
        model: String,
    },
}

fn contract_default_model_for_role(role: &str) -> Option<&'static str> {
    static DEFAULTS: std::sync::OnceLock<std::collections::HashMap<String, String>> =
        std::sync::OnceLock::new();
    let map = DEFAULTS.get_or_init(|| {
        let raw = include_str!("../../../../contracts/orchestration/model-defaults.v1.yaml");
        let mut out = std::collections::HashMap::new();
        if let Ok(doc) = serde_yaml::from_str::<serde_yaml::Value>(raw)
            && let Some(seq) = doc["defaults"].as_sequence()
        {
            for entry in seq {
                if let (Some(r), Some(m)) = (entry["role"].as_str(), entry["model"].as_str()) {
                    out.insert(r.to_string(), m.to_string());
                }
            }
        }
        out
    });
    map.get(role).map(String::as_str)
}

/// Default OpenRouter model when `OPENROUTER_MODEL` is unset — contract role
/// `code_review` (`contracts/orchestration/model-defaults.v1.yaml`).
pub fn default_openrouter_model() -> String {
    contract_default_model_for_role("code_review")
        .unwrap_or("openrouter/auto")
        .to_string()
}
/// `HTTP-Referer` value required by OpenRouter; embedded in serde defaults for configs.
pub fn default_site_url() -> String {
    "https://github.com/vox-foundation/vox".to_string()
}
/// Default OpenAI chat model when `OPENAI_MODEL` is unset — contract role
/// `openai_direct`.
pub fn default_openai_model() -> String {
    contract_default_model_for_role("openai_direct")
        .unwrap_or_default()
        .to_string()
}

/// Default OpenAI API base (`https://api.openai.com/v1`) when `OPENAI_BASE_URL` is unset.
pub fn default_openai_base_url() -> String {
    "https://api.openai.com/v1".to_string()
}
/// Default Gemini model id when `GEMINI_MODEL` is unset — contract role
/// `gemini_direct` (Google-native id).
pub fn default_gemini_model() -> String {
    "gemini-flash-latest".to_string()
}
/// Default Ollama listen URL. Resolves through `VOX_POPULI_LOCAL_OLLAMA_URL` -> `POPULI_URL` -> `OLLAMA_URL` -> default.
pub fn default_ollama_url() -> String {
    if let Some(secret) =
        vox_secrets::resolve_secret(vox_secrets::SecretId::VoxPopuliLocalOllamaUrl)
            .expose()
            .map(std::string::ToString::to_string)
    {
        return secret;
    }
    if let Ok(populi) = std::env::var("POPULI_URL")
        && !populi.is_empty()
    {
        return populi;
    }
    if let Ok(ollama) = std::env::var("OLLAMA_URL")
        && !ollama.is_empty()
    {
        return ollama;
    }
    "http://127.0.0.1:11434".to_string()
}
/// Default Ollama model tag when `OLLAMA_MODEL` is unset.
pub fn default_ollama_model() -> String {
    "codellama".to_string()
}
/// Default Pollinations model slug for zero-auth fallback reviews.
pub fn default_pollinations_model() -> String {
    "openai".to_string()
}

impl ReviewProvider {
    /// Human-readable name.
    pub fn name(&self) -> &str {
        match self {
            ReviewProvider::OpenRouter { model, .. } => model.as_str(),
            ReviewProvider::OpenAi { model, .. } => model.as_str(),
            ReviewProvider::Gemini { .. } => "Gemini Flash (free)",
            ReviewProvider::Ollama { model, .. } => model.as_str(),
            ReviewProvider::Pollinations { .. } => "Pollinations.ai (free)",
        }
    }

    /// Whether this provider requires an API key.
    pub fn requires_key(&self) -> bool {
        matches!(
            self,
            ReviewProvider::OpenRouter { .. }
                | ReviewProvider::OpenAi { .. }
                | ReviewProvider::Gemini { .. }
        )
    }
}

/// Build the provider cascade from environment variables and local probing.
/// Returns providers in priority order.
pub fn auto_discover_providers() -> Vec<ReviewProvider> {
    let mut providers = Vec::new();

    fn secrets_opt(id: SecretId) -> Option<String> {
        resolve_secret(id)
            .expose()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    // 1. OpenRouter (supports Claude, free models, etc.)
    if let Some(or_key) = secrets_opt(SecretId::OpenRouterApiKey) {
        let model = secrets_opt(SecretId::OpenRouterModel).unwrap_or_else(default_openrouter_model);
        providers.push(ReviewProvider::OpenRouter {
            api_key: or_key,
            model,
            site_url: default_site_url(),
        });
    }

    // 2. OpenAI-compatible
    if let Some(oai_key) = secrets_opt(SecretId::OpenaiApiKey) {
        let model = secrets_opt(SecretId::OpenaiModel).unwrap_or_else(default_openai_model);
        let base_url = secrets_opt(SecretId::OpenaiBaseUrl).unwrap_or_else(default_openai_base_url);
        providers.push(ReviewProvider::OpenAi {
            api_key: oai_key,
            model,
            base_url,
        });
    }

    // 3. Gemini
    if let Some(gem_key) = secrets_opt(SecretId::GeminiApiKey) {
        let model = secrets_opt(SecretId::GeminiModel).unwrap_or_else(default_gemini_model);
        providers.push(ReviewProvider::Gemini {
            api_key: gem_key,
            model,
        });
    }

    // 4. Ollama (probe with a short timeout)
    let ollama_url = secrets_opt(SecretId::OllamaUrl).unwrap_or_else(default_ollama_url);
    if probe_ollama(&ollama_url) {
        let model = secrets_opt(SecretId::OllamaModel).unwrap_or_else(default_ollama_model);
        providers.push(ReviewProvider::Ollama {
            url: ollama_url,
            model,
        });
    }

    // 5. Pollinations — always available
    providers.push(ReviewProvider::Pollinations {
        model: default_pollinations_model(),
    });

    providers
}

/// Returns true if `{url}/api/tags` responds with HTTP 200 within ~2s (uses `curl` subprocess).
pub fn probe_ollama(url: &str) -> bool {
    let probe_url = format!("{}/api/tags", url);
    std::process::Command::new("curl")
        .args([
            "--silent",
            "--max-time",
            "2",
            "-o",
            "NUL", // Use NUL on Windows
            "-w",
            "%{http_code}",
            &probe_url,
        ])
        .output()
        .map(|o| {
            let code = String::from_utf8_lossy(&o.stdout);
            code.trim() == "200"
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    /// Env-free: a config that omits Ollama's url/model gets the serde
    /// defaults, and the url default is the config SSOT's value.
    #[test]
    fn ollama_config_defaults_come_from_the_ssot() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let p: ReviewProvider = serde_json::from_str(r#"{"provider":"ollama"}"#).unwrap();
        let ReviewProvider::Ollama { url, model } = p else {
            panic!("expected Ollama, got {p:?}");
        };
        assert_eq!(url, default_ollama_url());
        assert_eq!(model, default_ollama_model());
    }

    #[test]
    #[allow(unsafe_code)] // test-only env mutation (Rust 2024 set_var); see SAFETY below
    fn ollama_default_url_resolves_through_the_config_ssot() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: serialized via ENV_LOCK; the var is restored below.
        unsafe { std::env::set_var("OLLAMA_URL", "http://ssot-probe:1234") };
        let got = default_ollama_url();
        unsafe { std::env::remove_var("OLLAMA_URL") };
        assert_eq!(got, "http://ssot-probe:1234");
    }
}
