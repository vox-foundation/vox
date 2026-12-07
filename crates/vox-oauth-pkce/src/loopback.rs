//! Generic RFC 8252 §7.3 ephemeral loopback HTTP callback listener for desktop OAuth.

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Html;
use axum::routing::get;
use serde::Deserialize;
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use crate::openrouter::OAuthError;

/// Validated authorization code and CSRF state returned on the loopback callback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopbackCallback {
    pub code: String,
    pub state: String,
}

#[derive(Debug, Deserialize)]
struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

struct LoopbackState {
    expected_state: String,
    tx: std::sync::Mutex<Option<oneshot::Sender<Result<LoopbackCallback, OAuthError>>>>,
    shutdown_tx: std::sync::Mutex<Option<oneshot::Sender<()>>>,
}

async fn handle_callback(
    State(state): State<Arc<LoopbackState>>,
    Query(q): Query<CallbackQuery>,
) -> (StatusCode, Html<&'static str>) {
    // Verify CSRF state before consuming the oneshot channel or shutting down the
    // listener so stray/attacker requests cannot DoS an active sign-in attempt.
    if q.state.as_deref() != Some(state.expected_state.as_str()) {
        return (
            StatusCode::BAD_REQUEST,
            Html(
                "<html><body><h3>Sign-in failed</h3><p>Invalid or missing OAuth state.</p></body></html>",
            ),
        );
    }

    let result = if let Some(err) = q.error {
        let detail = q
            .error_description
            .filter(|d| !d.is_empty())
            .map(|d| format!("{err}: {d}"))
            .unwrap_or(err);
        Err(OAuthError::TokenExchange(format!(
            "provider returned error: {detail}"
        )))
    } else {
        match q.code {
            Some(code) if !code.is_empty() => Ok(LoopbackCallback {
                code,
                state: state.expected_state.clone(),
            }),
            _ => Err(OAuthError::TokenExchange(
                "missing code in callback".to_string(),
            )),
        }
    };

    let (status, html) = if result.is_ok() {
        (
            StatusCode::OK,
            "<html><body><h3>Sign-in complete</h3><p>You can close this tab and return to Vox.</p></body></html>",
        )
    } else {
        (
            StatusCode::BAD_REQUEST,
            "<html><body><h3>Sign-in failed</h3><p>Return to Vox for details.</p></body></html>",
        )
    };

    if let Some(tx) = state
        .tx
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take()
    {
        let _ = tx.send(result);
    }
    if let Some(shutdown_tx) = state
        .shutdown_tx
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take()
    {
        let _ = shutdown_tx.send(());
    }
    (status, Html(html))
}

/// Bound ephemeral `127.0.0.1:0` HTTP listener awaiting a single OAuth callback.
pub struct LoopbackListener {
    listener: TcpListener,
    port: u16,
    callback_path: String,
}

impl LoopbackListener {
    /// Bind an ephemeral loopback TCP port (`127.0.0.1:0`) for `callback_path`.
    pub async fn bind(callback_path: &str) -> Result<Self, OAuthError> {
        let normalized = if callback_path.starts_with('/') {
            callback_path.to_string()
        } else {
            format!("/{callback_path}")
        };
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(OAuthError::Bind)?;
        let port = listener.local_addr().map_err(OAuthError::Bind)?.port();
        Ok(Self {
            listener,
            port,
            callback_path: normalized,
        })
    }

    #[must_use]
    pub fn port(&self) -> u16 {
        self.port
    }

    #[must_use]
    pub fn redirect_uri(&self) -> String {
        format!("http://127.0.0.1:{}{}", self.port, self.callback_path)
    }

    /// Accept one callback request matching `expected_state`, then shut down gracefully.
    pub async fn wait_for_callback(
        self,
        expected_state: &str,
        timeout: Duration,
    ) -> Result<LoopbackCallback, OAuthError> {
        let (tx, rx) = oneshot::channel();
        let (shutdown_tx, shutdown_rx) = oneshot::channel();
        let state = Arc::new(LoopbackState {
            expected_state: expected_state.to_string(),
            tx: std::sync::Mutex::new(Some(tx)),
            shutdown_tx: std::sync::Mutex::new(Some(shutdown_tx)),
        });

        let app = Router::new()
            .route(&self.callback_path, get(handle_callback))
            .with_state(state);

        let server = axum::serve(self.listener, app).with_graceful_shutdown(async {
            let _ = shutdown_rx.await;
        });

        let mut server_handle = tokio::spawn(async move {
            let _ = server.await;
        });

        let (rx_resolved, outcome) = match tokio::time::timeout(timeout, rx).await {
            Ok(Ok(res)) => (true, res),
            Ok(Err(_)) => (
                false,
                Err(OAuthError::TokenExchange(
                    "callback channel dropped before response".to_string(),
                )),
            ),
            Err(_) => (false, Err(OAuthError::TimedOut(timeout))),
        };

        if rx_resolved {
            // Wait briefly for graceful shutdown so the HTML page flushes cleanly before aborting.
            let _ = tokio::time::timeout(Duration::from_millis(250), &mut server_handle).await;
        }
        server_handle.abort();
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn google_loopback_callback_roundtrip() {
        let listener = LoopbackListener::bind("/oauth/callback")
            .await
            .expect("bind");
        let redirect = listener.redirect_uri();
        assert!(redirect.starts_with("http://127.0.0.1:"));
        assert!(redirect.ends_with("/oauth/callback"));

        let handle = tokio::spawn(async move {
            listener
                .wait_for_callback("state-g-1", Duration::from_secs(5))
                .await
        });

        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let resp = client
            .get(format!("{redirect}?code=g123&state=state-g-1"))
            .send()
            .await
            .expect("callback GET");
        assert!(resp.status().is_success());

        let cb = handle.await.expect("join").expect("callback result");
        assert_eq!(cb.code, "g123");
        assert_eq!(cb.state, "state-g-1");
    }

    #[tokio::test]
    async fn github_loopback_callback_roundtrip() {
        let listener = LoopbackListener::bind("callback").await.expect("bind");
        let redirect = listener.redirect_uri();
        assert!(redirect.ends_with("/callback"));

        let handle = tokio::spawn(async move {
            listener
                .wait_for_callback("state-gh-2", Duration::from_secs(5))
                .await
        });

        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let resp = client
            .get(format!("{redirect}?code=gh456&state=state-gh-2"))
            .send()
            .await
            .expect("callback GET");
        assert!(resp.status().is_success());

        let cb = handle.await.expect("join").expect("callback result");
        assert_eq!(cb.code, "gh456");
        assert_eq!(cb.state, "state-gh-2");
    }

    #[tokio::test]
    async fn rejects_missing_state_with_400_and_keeps_listener_running() {
        let listener = LoopbackListener::bind("/callback").await.expect("bind");
        let redirect = listener.redirect_uri();
        let handle = tokio::spawn(async move {
            listener
                .wait_for_callback("expected", Duration::from_secs(5))
                .await
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let bad = client
            .get(format!("{redirect}?code=abc"))
            .send()
            .await
            .expect("get");
        assert_eq!(bad.status(), reqwest::StatusCode::BAD_REQUEST);

        let good = client
            .get(format!("{redirect}?code=real&state=expected"))
            .send()
            .await
            .expect("good get");
        assert!(good.status().is_success());
        let cb = handle.await.expect("join").expect("callback succeeds");
        assert_eq!(cb.code, "real");
        assert_eq!(cb.state, "expected");
    }

    #[tokio::test]
    async fn rejects_wrong_state_with_400_and_keeps_listener_running() {
        let listener = LoopbackListener::bind("/callback").await.expect("bind");
        let redirect = listener.redirect_uri();
        let handle = tokio::spawn(async move {
            listener
                .wait_for_callback("expected", Duration::from_secs(5))
                .await
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let bad_code = client
            .get(format!("{redirect}?code=abc&state=wrong"))
            .send()
            .await
            .expect("get");
        assert_eq!(bad_code.status(), reqwest::StatusCode::BAD_REQUEST);

        let bad_err = client
            .get(format!("{redirect}?error=access_denied&state=wrong"))
            .send()
            .await
            .expect("get error");
        assert_eq!(bad_err.status(), reqwest::StatusCode::BAD_REQUEST);

        let good = client
            .get(format!("{redirect}?code=valid&state=expected"))
            .send()
            .await
            .expect("good get");
        assert!(good.status().is_success());
        let cb = handle.await.expect("join").expect("callback succeeds");
        assert_eq!(cb.code, "valid");
    }

    #[tokio::test]
    async fn surfaces_provider_error_param() {
        let listener = LoopbackListener::bind("/callback").await.expect("bind");
        let redirect = listener.redirect_uri();
        let handle = tokio::spawn(async move {
            listener
                .wait_for_callback("expected", Duration::from_secs(5))
                .await
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let _ = client
            .get(format!("{redirect}?error=access_denied&state=expected"))
            .send()
            .await
            .expect("get");
        let err = handle.await.expect("join").unwrap_err();
        assert!(matches!(err, OAuthError::TokenExchange(ref m) if m.contains("access_denied")));
    }

    #[tokio::test]
    async fn times_out_when_no_callback_arrives() {
        let listener = LoopbackListener::bind("/callback").await.expect("bind");
        let err = listener
            .wait_for_callback("expected", Duration::from_millis(50))
            .await
            .unwrap_err();
        assert!(matches!(err, OAuthError::TimedOut(_)));
    }
}
