use std::pin::Pin;

use futures_util::{Stream, StreamExt};

use crate::ai::constants::*;
use crate::ai::error::AiError;
use crate::ai::fallback::deterministic_response;
use crate::ai::keys::{resolve_gemini_key, resolve_openrouter_key};
use crate::ai::provider::FreeAiProvider;

use super::{
    AiReportFn, CostReportFn, FreeAiClient, LudusStreamBackend, StreamRoute, is_mens_local_model,
};

impl FreeAiClient {
    /// Create a client with an explicit provider list.
    pub fn new(providers: Vec<FreeAiProvider>) -> Self {
        let http = vox_http_client::client_builder()
            .timeout(std::time::Duration::from_secs(HTTP_TIMEOUT_SECS))
            .build()
            .unwrap_or_else(|_| vox_http_client::client());
        Self {
            providers,
            http,
            reporter: None,
            cost_reporter: None,
        }
    }

    /// Set a reporter to receive provider events.
    pub fn with_reporter(mut self, reporter: AiReportFn) -> Self {
        self.reporter = Some(reporter);
        self
    }

    /// Set a cost reporter.
    pub fn with_cost_reporter(mut self, cost_reporter: CostReportFn) -> Self {
        self.cost_reporter = Some(cost_reporter);
        self
    }

    /// Auto-discover available providers and build a fallback chain.
    ///
    /// Order: Ollama (if reachable) → Pollinations → Gemini (if key set) → OpenRouter (if key set) → Deterministic.
    /// When `VOX_INFERENCE_PRIVACY=local_only`, all cloud providers (`Pollinations`, `Gemini`,
    /// `OpenRouter`) are excluded so only local `Ollama` (if reachable) and `Deterministic` remain.
    pub async fn auto_discover() -> Self {
        let local_only = std::env::var("VOX_INFERENCE_PRIVACY")
            .map(|v| v.trim().eq_ignore_ascii_case("local_only"))
            .unwrap_or(false);

        let ollama_url = ollama_default_url();
        let ollama_reachable = Self::probe_ollama(&ollama_url).await;

        let (gemini_key, openrouter_key) = if local_only {
            (String::new(), String::new())
        } else {
            (resolve_gemini_key(""), resolve_openrouter_key(""))
        };

        let providers = Self::discovered_providers_for_mode(
            ollama_url,
            ollama_reachable,
            local_only,
            gemini_key,
            openrouter_key,
        );
        Self::new(providers)
    }

    fn discovered_providers_for_mode(
        ollama_url: String,
        ollama_reachable: bool,
        local_only: bool,
        gemini_key: String,
        openrouter_key: String,
    ) -> Vec<FreeAiProvider> {
        let mut providers = Vec::new();

        // 1. Local Ollama (if reachable)
        if ollama_reachable {
            providers.push(FreeAiProvider::Ollama {
                url: ollama_url,
                model: OLLAMA_DEFAULT_MODEL.to_string(),
            });
        }

        if !local_only {
            // 2. Pollinations is always available (network permitting)
            providers.push(FreeAiProvider::Pollinations);

            // 3. Gemini if API key is set (Clavis + documented env aliases)
            if !gemini_key.is_empty() {
                providers.push(FreeAiProvider::Gemini {
                    api_key: gemini_key,
                    model: GEMINI_DEFAULT_MODEL.to_string(),
                });
            }

            // 4. OpenRouter free tier if key is set
            if !openrouter_key.is_empty() {
                providers.push(FreeAiProvider::OpenRouter {
                    api_key: openrouter_key,
                    models: Vec::new(), // use default free model list
                });
            }
        }

        // 5. Deterministic always last — never fails
        providers.push(FreeAiProvider::Deterministic);

        providers
    }

    /// Return the `(provider, model)` for the highest-priority active provider.
    ///
    /// Used for cost/telemetry tagging. Falls back to `("deterministic", "none")`.
    pub fn active_provider_info(&self) -> (String, String) {
        self.providers
            .first()
            .map(|p| p.provider_and_model())
            .unwrap_or_else(|| ("deterministic".to_string(), "none".to_string()))
    }

    /// Check if Ollama is reachable at the given URL.
    pub(crate) async fn probe_ollama(url: &str) -> bool {
        let probe_client = vox_http_client::client_builder()
            .timeout(std::time::Duration::from_secs(OLLAMA_PROBE_TIMEOUT_SECS))
            .build()
            .unwrap_or_else(|_| vox_http_client::client());
        probe_client
            .get(format!("{}/api/version", url))
            .send()
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false)
    }

    /// Generate text using the fallback chain.
    ///
    /// Tries each provider in order. Returns the first successful response.
    /// If all providers fail, returns the deterministic fallback.
    pub async fn generate(&self, prompt: &str) -> Result<String, AiError> {
        let mut _last_error = String::new();

        for provider in &self.providers {
            match self.call_provider(provider, prompt).await {
                Ok(text) if !text.trim().is_empty() => return Ok(text),
                Err(AiError::RateLimited {
                    provider,
                    retry_after_secs,
                }) => {
                    if let Some(ref r) = self.reporter {
                        r(&provider, retry_after_secs);
                    }
                    _last_error = format!("{}: rate limited", provider);
                    continue;
                }
                Ok(_) => {
                    _last_error = format!("{}: empty response", provider.name());
                }
                Err(e) => {
                    _last_error = format!("{}: {}", provider.name(), e);
                }
            }
        }

        // Should not reach here if Deterministic is in the chain, but just in case:
        Ok(deterministic_response(prompt))
    }

    fn cascade_stream(
        providers: Vec<FreeAiProvider>,
        http: reqwest::Client,
        prompt: String,
        reporter: Option<AiReportFn>,
        cost_reporter: Option<CostReportFn>,
    ) -> Pin<Box<dyn Stream<Item = Result<String, AiError>> + Send>> {
        Box::pin(async_stream::try_stream! {
            for provider in providers {
                match provider {
                    FreeAiProvider::Ollama { ref url, ref model } => {
                        let mut stream = Self::stream_ollama(&http, url, model, &prompt).await;
                        let mut saw_rate_limit = false;
                        while let Some(chunk) = stream.next().await {
                            match chunk {
                                Ok(t) => yield t,
                                Err(AiError::RateLimited { provider, retry_after_secs }) => {
                                    if let Some(ref r) = reporter {
                                        r(&provider, retry_after_secs);
                                    }
                                    saw_rate_limit = true;
                                    break;
                                }
                                Err(e) => Err(e)?,
                            }
                        }
                        if !saw_rate_limit {
                            return;
                        }
                    }
                    FreeAiProvider::Gemini { ref api_key, ref model } => {
                        let mut stream = Self::stream_gemini(&http, api_key, model, &prompt).await;
                        let mut saw_rate_limit = false;
                        while let Some(chunk) = stream.next().await {
                            match chunk {
                                Ok(t) => yield t,
                                Err(AiError::RateLimited { provider, retry_after_secs }) => {
                                    if let Some(ref r) = reporter {
                                        r(&provider, retry_after_secs);
                                    }
                                    saw_rate_limit = true;
                                    break;
                                }
                                Err(e) => Err(e)?,
                            }
                        }
                        if !saw_rate_limit {
                            return;
                        }
                    }
                    FreeAiProvider::OpenRouter { ref api_key, ref models } => {
                        let model_list: Vec<String> = if models.is_empty() {
                            OPENROUTER_FREE_MODELS
                                .iter()
                                .map(|s| (*s).to_string())
                                .collect()
                        } else {
                            models.clone()
                        };
                        'or_try: for m in model_list {
                            let mut stream =
                                Self::stream_openrouter(&http, api_key, &m, &prompt, cost_reporter.clone());
                            let mut saw_rate_limit = false;
                            let mut yielded = false;
                            while let Some(chunk) = stream.next().await {
                                match chunk {
                                    Ok(t) => {
                                        yielded = true;
                                        yield t;
                                    }
                                    Err(AiError::RateLimited {
                                        provider,
                                        retry_after_secs,
                                    }) => {
                                        if let Some(ref r) = reporter {
                                            r(&provider, retry_after_secs);
                                        }
                                        saw_rate_limit = true;
                                        break;
                                    }
                                    Err(_) => break,
                                }
                            }
                            if saw_rate_limit {
                                continue 'or_try;
                            }
                            if yielded {
                                return;
                            }
                        }
                    }
                    _ => {
                        match Self::call_provider_static(&http, &provider, &prompt).await {
                            Ok(text) if !text.trim().is_empty() => {
                                yield text;
                                return;
                            }
                            Err(AiError::RateLimited { provider, retry_after_secs }) => {
                                if let Some(ref r) = reporter {
                                    r(&provider, retry_after_secs);
                                }
                                continue;
                            }
                            _ => continue,
                        }
                    }
                }
            }
            yield deterministic_response(&prompt);
        })
    }

    fn gemini_key_from_providers(providers: &[FreeAiProvider]) -> String {
        for p in providers {
            if let FreeAiProvider::Gemini { api_key, .. } = p {
                if !api_key.is_empty() {
                    return api_key.clone();
                }
            }
        }
        resolve_gemini_key("")
    }

    fn ollama_base_from_providers(providers: &[FreeAiProvider]) -> String {
        for p in providers {
            if let FreeAiProvider::Ollama { url, .. } = p {
                if !url.is_empty() {
                    return url.clone();
                }
            }
        }
        ollama_default_url()
    }

    fn openrouter_key_from_providers(providers: &[FreeAiProvider]) -> String {
        for p in providers {
            if let FreeAiProvider::OpenRouter { api_key, .. } = p {
                if !api_key.is_empty() {
                    return api_key.clone();
                }
            }
        }
        resolve_openrouter_key("")
    }

    /// Generate a stream of tokens.
    ///
    /// Cascades through providers. If a provider doesn't support streaming,
    /// it will be called as a single block and yielded as a single chunk.
    pub async fn generate_stream(
        &self,
        prompt: &str,
    ) -> Pin<Box<dyn Stream<Item = Result<String, AiError>> + Send>> {
        Self::cascade_stream(
            self.providers.clone(),
            self.http.clone(),
            prompt.to_string(),
            self.reporter.clone(),
            self.cost_reporter.clone(),
        )
    }

    /// Like [`Self::generate_stream`], but can target a specific backend + model or honor a user override.
    pub async fn generate_stream_routed(
        &self,
        prompt: &str,
        route: StreamRoute<'_>,
    ) -> Pin<Box<dyn Stream<Item = Result<String, AiError>> + Send>> {
        let http = self.http.clone();
        let prompt_owned = prompt.to_string();
        let providers = self.providers.clone();
        let reporter = self.reporter.clone();
        let cost_reporter = self.cost_reporter.clone();

        match route {
            StreamRoute::Cascade => {
                Self::cascade_stream(providers, http, prompt_owned, reporter, cost_reporter)
            }
            StreamRoute::Registry {
                backend: LudusStreamBackend::Ollama,
                model,
            } => {
                let url = Self::ollama_base_from_providers(&providers);
                let model = model.to_string();
                Box::pin(async_stream::try_stream! {
                    let mut stream = Self::stream_ollama(&http, &url, &model, &prompt_owned).await;
                    while let Some(chunk) = stream.next().await {
                        match chunk {
                            Ok(t) => yield t,
                            Err(e) => Err(e)?,
                        }
                    }
                })
            }
            StreamRoute::Registry {
                backend: LudusStreamBackend::Gemini,
                model,
            } => {
                let api_key = Self::gemini_key_from_providers(&providers);
                if api_key.is_empty() {
                    return Self::cascade_stream(
                        providers,
                        http,
                        prompt_owned,
                        reporter,
                        cost_reporter,
                    );
                }
                let model = model.to_string();
                Box::pin(async_stream::try_stream! {
                    let mut stream =
                        Self::stream_gemini(&http, &api_key, &model, &prompt_owned).await;
                    while let Some(chunk) = stream.next().await {
                        match chunk {
                            Ok(t) => yield t,
                            Err(e) => Err(e)?,
                        }
                    }
                })
            }
            StreamRoute::Registry {
                backend: LudusStreamBackend::VoxLocal,
                model,
            } => {
                let model = model.to_string();
                Box::pin(async_stream::try_stream! {
                    let mut stream = Self::stream_vox_local(&http, &prompt_owned, Some(&model)).await;
                    while let Some(chunk) = stream.next().await {
                        match chunk {
                            Ok(t) => yield t,
                            Err(e) => Err(e)?,
                        }
                    }
                })
            }
            StreamRoute::Registry {
                backend: LudusStreamBackend::OpenRouter,
                model,
            } => {
                let api_key = Self::openrouter_key_from_providers(&providers);
                if api_key.is_empty() {
                    return Self::cascade_stream(
                        providers,
                        http,
                        prompt_owned,
                        reporter,
                        cost_reporter,
                    );
                }
                let model = model.to_string();
                Box::pin(async_stream::try_stream! {
                    let mut stream =
                        Self::stream_openrouter(&http, &api_key, &model, &prompt_owned, cost_reporter);
                    let mut any = false;
                    while let Some(chunk) = stream.next().await {
                        match chunk {
                            Ok(t) => {
                                any = true;
                                yield t;
                            }
                            Err(e) => Err(e)?,
                        }
                    }
                    if !any {
                        yield deterministic_response(&prompt_owned);
                    }
                })
            }
            StreamRoute::UserModelOverride(model) => {
                let model = model.to_string();
                if is_mens_local_model(&model) {
                    return Box::pin(async_stream::try_stream! {
                        let mut stream =
                            Self::stream_vox_local(&http, &prompt_owned, Some(&model)).await;
                        while let Some(chunk) = stream.next().await {
                            match chunk {
                                Ok(t) => yield t,
                                Err(e) => Err(e)?,
                            }
                        }
                    });
                }
                Box::pin(async_stream::try_stream! {
                    let url = Self::ollama_base_from_providers(&providers);
                    let mut stream = Self::stream_ollama(&http, &url, &model, &prompt_owned).await;
                    let mut any = false;
                    let mut rate_limited = false;
                    while let Some(chunk) = stream.next().await {
                        match chunk {
                            Ok(t) => {
                                any = true;
                                yield t;
                            }
                            Err(AiError::RateLimited { provider, retry_after_secs }) => {
                                if let Some(ref r) = reporter {
                                    r(&provider, retry_after_secs);
                                }
                                rate_limited = true;
                                break;
                            }
                            Err(_) => break,
                        }
                    }
                    if any && !rate_limited {
                        return;
                    }

                    let or_key = Self::openrouter_key_from_providers(&providers);
                    if !or_key.is_empty() {
                        let mut stream =
                            Self::stream_openrouter(&http, &or_key, &model, &prompt_owned, cost_reporter.clone());
                        let mut any_or = false;
                        while let Some(chunk) = stream.next().await {
                            match chunk {
                                Ok(t) => {
                                    any_or = true;
                                    yield t;
                                }
                                Err(AiError::RateLimited { .. }) => break,
                                Err(_) => break,
                            }
                        }
                        if any_or {
                            return;
                        }
                    }

                    let gem_key = Self::gemini_key_from_providers(&providers);
                    if !gem_key.is_empty() && !is_claude_model(&model) {
                        let mut stream =
                            Self::stream_gemini(&http, &gem_key, &model, &prompt_owned).await;
                        while let Some(chunk) = stream.next().await {
                            match chunk {
                                Ok(t) => yield t,
                                Err(e) => Err(e)?,
                            }
                        }
                        return;
                    }

                    let mut fallback = Self::cascade_stream(
                        providers,
                        http,
                        prompt_owned,
                        reporter,
                        cost_reporter,
                    );
                    while let Some(item) = fallback.next().await {
                        match item {
                            Ok(t) => yield t,
                            Err(e) => Err(e)?,
                        }
                    }
                })
            }
        }
    }
}

/// Check whether a model ID refers to an Anthropic / Claude model.
/// Used to prevent UserModelOverride from forwarding Claude models to Gemini direct endpoints.
pub(crate) fn is_claude_model(model: &str) -> bool {
    let lower = model.to_ascii_lowercase();
    lower.contains("claude") || lower.contains("anthropic")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_claude_models() {
        assert!(is_claude_model("claude-3-5-sonnet-20241022"));
        assert!(is_claude_model("anthropic/claude-opus-4.7"));
        assert!(is_claude_model("Anthropic/Claude-3-Haiku"));
        assert!(is_claude_model("claude"));
        assert!(!is_claude_model("gemini-2.0-flash"));
        assert!(!is_claude_model("google/gemini-2.5-flash"));
        assert!(!is_claude_model("openai/gpt-4o"));
        assert!(!is_claude_model("ollama/llama3"));
    }

    #[test]
    fn explicit_provider_is_reported_as_active() {
        let client = FreeAiClient::new(vec![FreeAiProvider::Deterministic]);
        assert_eq!(
            client.active_provider_info(),
            ("deterministic".to_string(), "none".to_string())
        );
    }

    #[test]
    fn local_only_discovery_excludes_cloud_providers() {
        let offline_local = FreeAiClient::discovered_providers_for_mode(
            "http://127.0.0.1:11434".to_string(),
            false,
            true,
            "gem-key".to_string(),
            "or-key".to_string(),
        );
        assert_eq!(offline_local.len(), 1);
        assert!(matches!(offline_local[0], FreeAiProvider::Deterministic));

        let with_ollama = FreeAiClient::discovered_providers_for_mode(
            "http://127.0.0.1:11434".to_string(),
            true,
            true,
            "gem-key".to_string(),
            "or-key".to_string(),
        );
        assert_eq!(with_ollama.len(), 2);
        assert!(matches!(with_ollama[0], FreeAiProvider::Ollama { .. }));
        assert!(matches!(with_ollama[1], FreeAiProvider::Deterministic));
        assert!(!with_ollama.iter().any(|p| matches!(
            p,
            FreeAiProvider::Pollinations
                | FreeAiProvider::Gemini { .. }
                | FreeAiProvider::OpenRouter { .. }
        )));
    }

    #[tokio::test]
    #[allow(unsafe_code, clippy::await_holding_lock)]
    async fn auto_discover_respects_vox_inference_privacy_local_only() {
        static PRIVACY_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = PRIVACY_ENV_LOCK.lock().expect("privacy env lock");

        let prev_privacy = std::env::var("VOX_INFERENCE_PRIVACY").ok();
        unsafe {
            std::env::set_var("VOX_INFERENCE_PRIVACY", " Local_Only ");
        }

        let client = FreeAiClient::auto_discover().await;

        unsafe {
            match prev_privacy {
                Some(v) => std::env::set_var("VOX_INFERENCE_PRIVACY", v),
                None => std::env::remove_var("VOX_INFERENCE_PRIVACY"),
            }
        }

        assert!(
            client.providers().iter().all(|p| matches!(
                p,
                FreeAiProvider::Ollama { .. } | FreeAiProvider::Deterministic
            )),
            "VOX_INFERENCE_PRIVACY=local_only must exclude Pollinations, Gemini, and OpenRouter"
        );
        assert!(
            matches!(
                client.providers().last(),
                Some(FreeAiProvider::Deterministic)
            ),
            "Deterministic fallback must remain last"
        );
    }
}
