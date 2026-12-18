//! Gemini Deep Research agent lane (asynchronous Interactions API).
//!
//! Documented flow (aistudio.google.com/docs/deep-research, checked 2026-12-18): `POST
//! /v1beta/interactions` with `background: true` returns an interaction id, then `GET
//! /v1beta/interactions/{id}` is polled until `status` is `completed` (or `failed` /
//! `cancelled`). The report is the text of the last `model_output` step; sources arrive as
//! `url_citation` annotations on its text blocks. Auth is the same `x-goog-api-key` header the
//! rest of the Gemini bridge uses.
//!
//! Every failure (HTTP error, failed/cancelled/unknown status, timeout, empty report) is an
//! `Err`; this lane never returns an empty report as success.

use std::time::Duration;

use serde_json::Value;

use super::types::ProviderCitation;
use crate::llm_bridge::error::HttpInferError;

const API_REVISION: &str = "2026-05-20";

/// Polling schedule: delay starts at `poll_initial`, grows 1.5x per poll up to `poll_max`.
#[derive(Debug, Clone)]
pub(crate) struct DeepResearchOptions {
    pub poll_initial: Duration,
    pub poll_max: Duration,
    /// Give up (with an error) once this much time has passed since the job started.
    pub timeout: Duration,
}

impl Default for DeepResearchOptions {
    fn default() -> Self {
        // Docs: most tasks finish within 20 minutes, hard cap 60.
        Self {
            poll_initial: Duration::from_secs(5),
            poll_max: Duration::from_secs(30),
            timeout: Duration::from_secs(30 * 60),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeepResearchReport {
    pub interaction_id: String,
    pub text: String,
    pub citations: Vec<ProviderCitation>,
}

fn err(status: u16, message: impl Into<String>) -> HttpInferError {
    HttpInferError {
        status,
        message: message.into(),
        is_capability_gap: false,
    }
}

/// Starts a Deep Research job and polls it to completion.
///
/// `base_url` is `https://generativelanguage.googleapis.com` in production (a mock in tests).
/// `agent` is the Deep Research agent id; Google documents no "latest" alias, so the caller
/// supplies it from configuration rather than this module pinning a version.
#[allow(dead_code)] // library lane; no product caller picks an agent id yet
pub(crate) async fn run_gemini_deep_research(
    client: &reqwest::Client,
    base_url: &str,
    api_key: &str,
    agent: &str,
    input: &str,
    opts: &DeepResearchOptions,
) -> Result<DeepResearchReport, HttpInferError> {
    let base = base_url.trim_end_matches('/');
    let started = tokio::time::Instant::now();

    let res = client
        .post(format!("{base}/v1beta/interactions"))
        .header("x-goog-api-key", api_key)
        .header("Api-Revision", API_REVISION)
        .json(&serde_json::json!({ "input": input, "agent": agent, "background": true }))
        .send()
        .await
        .map_err(|e| err(0, format!("Gemini deep research create: {e}")))?;
    let mut body = read_json(res, "create").await?;
    let id = body
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| err(0, "Gemini deep research create: response has no `id`"))?
        .to_string();

    let mut delay = opts.poll_initial;
    loop {
        match body.get("status").and_then(Value::as_str).unwrap_or("") {
            "completed" => return parse_report(&id, &body),
            "failed" | "cancelled" => {
                let detail = body
                    .get("error")
                    .or_else(|| body.get("errors"))
                    .map_or_else(String::new, |e| format!(": {e}"));
                return Err(err(
                    0,
                    format!(
                        "Gemini deep research {id} {}{detail}",
                        body["status"].as_str().unwrap_or("failed")
                    ),
                ));
            }
            "queued" | "in_progress" => {}
            other => {
                return Err(err(
                    0,
                    format!("Gemini deep research {id}: unexpected status {other:?}"),
                ));
            }
        }
        if started.elapsed() + delay > opts.timeout {
            return Err(err(
                0,
                format!(
                    "Gemini deep research {id} timed out after {:?} (still running)",
                    opts.timeout
                ),
            ));
        }
        tokio::time::sleep(delay).await;
        delay = delay.mul_f64(1.5).min(opts.poll_max);

        let res = client
            .get(format!("{base}/v1beta/interactions/{id}"))
            .header("x-goog-api-key", api_key)
            .header("Api-Revision", API_REVISION)
            .send()
            .await
            .map_err(|e| err(0, format!("Gemini deep research poll: {e}")))?;
        body = read_json(res, "poll").await?;
    }
}

async fn read_json(res: reqwest::Response, what: &str) -> Result<Value, HttpInferError> {
    let status = res.status();
    if !status.is_success() {
        let t = res.text().await.unwrap_or_default();
        return Err(err(
            status.as_u16(),
            format!("Gemini deep research {what}: HTTP {status}: {t}"),
        ));
    }
    res.json().await.map_err(|e| {
        err(
            status.as_u16(),
            format!("Gemini deep research {what} JSON: {e}"),
        )
    })
}

fn text_blocks(content: &Value) -> impl Iterator<Item = &Value> {
    content
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c.get("type").and_then(Value::as_str) == Some("text"))
}

/// Report text and `url_citation` sources from a completed interaction.
fn parse_report(id: &str, body: &Value) -> Result<DeepResearchReport, HttpInferError> {
    let last_output = body.get("steps").and_then(Value::as_array).and_then(|s| {
        s.iter()
            .rev()
            .find(|s| s.get("type").and_then(Value::as_str) == Some("model_output"))
    });
    let mut text = String::new();
    let mut citations: Vec<ProviderCitation> = Vec::new();
    if let Some(step) = last_output {
        for block in text_blocks(&step["content"]) {
            if let Some(t) = block.get("text").and_then(Value::as_str) {
                text.push_str(t);
            }
            for a in block
                .get("annotations")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let Some(url) = a
                    .get("url")
                    .and_then(Value::as_str)
                    .filter(|_| a.get("type").and_then(Value::as_str) == Some("url_citation"))
                else {
                    continue;
                };
                let idx = |k| {
                    a.get(k)
                        .and_then(Value::as_u64)
                        .and_then(|v| u32::try_from(v).ok())
                };
                let c = ProviderCitation {
                    url: url.to_string(),
                    title: a
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    cited_text: String::new(),
                    start_index: idx("start_index"),
                    end_index: idx("end_index"),
                };
                if !citations.contains(&c) {
                    citations.push(c);
                }
            }
        }
    }
    if text.trim().is_empty() {
        text = body
            .get("output_text")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
    }
    if text.trim().is_empty() {
        return Err(err(
            0,
            format!("Gemini deep research {id} completed with an empty report"),
        ));
    }
    Ok(DeepResearchReport {
        interaction_id: id.to_string(),
        text,
        citations,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{body_partial_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn fast() -> DeepResearchOptions {
        DeepResearchOptions {
            poll_initial: Duration::from_millis(5),
            poll_max: Duration::from_millis(10),
            timeout: Duration::from_millis(200),
        }
    }

    const COMPLETED: &str = r#"{
      "id": "int_1", "status": "completed",
      "steps": [
        {"type": "user_input", "content": [{"type": "text", "text": "q"}]},
        {"type": "thought", "content": []},
        {"type": "model_output", "content": [
          {"type": "text", "text": "Report: TPUs began in 2015.",
           "annotations": [
             {"type": "url_citation", "url": "https://cloud.google.com/tpu", "title": "TPU", "start_index": 10, "end_index": 26},
             {"type": "url_citation", "url": "https://cloud.google.com/tpu", "title": "TPU", "start_index": 10, "end_index": 26}
           ]}
        ]}
      ]
    }"#;

    async fn run(server: &MockServer) -> Result<DeepResearchReport, HttpInferError> {
        run_gemini_deep_research(
            &reqwest::Client::new(),
            &server.uri(),
            "test-key",
            "agent-under-test",
            "research TPUs",
            &fast(),
        )
        .await
    }

    async fn mount_create(server: &MockServer, status: &str) {
        Mock::given(method("POST"))
            .and(path("/v1beta/interactions"))
            .and(header("x-goog-api-key", "test-key"))
            .and(body_partial_json(serde_json::json!({
                "agent": "agent-under-test", "background": true, "input": "research TPUs"
            })))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"id": "int_1", "status": status})),
            )
            .mount(server)
            .await;
    }

    #[tokio::test]
    async fn polls_until_completed_and_parses_report_and_sources() {
        let server = MockServer::start().await;
        mount_create(&server, "in_progress").await;
        Mock::given(method("GET"))
            .and(path("/v1beta/interactions/int_1"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"id": "int_1", "status": "in_progress"})),
            )
            .up_to_n_times(2)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/v1beta/interactions/int_1"))
            .respond_with(ResponseTemplate::new(200).set_body_string(COMPLETED))
            .mount(&server)
            .await;

        let report = run(&server).await.expect("completes");
        assert_eq!(report.interaction_id, "int_1");
        assert!(report.text.contains("TPUs began in 2015"));
        assert_eq!(report.citations.len(), 1, "duplicate annotation deduped");
        assert_eq!(report.citations[0].url, "https://cloud.google.com/tpu");
        assert_eq!(report.citations[0].start_index, Some(10));
        let polls = server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .filter(|r| r.method.as_str() == "GET")
            .count();
        assert_eq!(polls, 3, "two in_progress polls then the completed one");
    }

    #[tokio::test]
    async fn times_out_with_an_error_when_job_never_finishes() {
        let server = MockServer::start().await;
        mount_create(&server, "in_progress").await;
        Mock::given(method("GET"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"id": "int_1", "status": "in_progress"})),
            )
            .mount(&server)
            .await;
        let e = run(&server).await.expect_err("must time out");
        assert!(e.message.contains("timed out"), "{}", e.message);
    }

    #[tokio::test]
    async fn failed_job_surfaces_the_error_detail() {
        let server = MockServer::start().await;
        mount_create(&server, "in_progress").await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "id": "int_1", "status": "failed", "error": {"message": "quota"}
            })))
            .mount(&server)
            .await;
        let e = run(&server).await.expect_err("failed job is an error");
        assert!(
            e.message.contains("failed") && e.message.contains("quota"),
            "{}",
            e.message
        );
    }

    #[tokio::test]
    async fn completed_with_empty_report_is_an_error_not_empty_success() {
        let server = MockServer::start().await;
        mount_create(&server, "in_progress").await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "id": "int_1", "status": "completed",
                "steps": [{"type": "model_output", "content": [{"type": "text", "text": "  "}]}]
            })))
            .mount(&server)
            .await;
        let e = run(&server)
            .await
            .expect_err("empty report must not succeed");
        assert!(e.message.contains("empty report"), "{}", e.message);
    }

    #[tokio::test]
    async fn http_errors_on_create_and_poll_surface_status() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(403).set_body_string("denied"))
            .mount(&server)
            .await;
        let e = run(&server).await.expect_err("create 403");
        assert_eq!(e.status, 403);

        let server = MockServer::start().await;
        mount_create(&server, "queued").await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
            .mount(&server)
            .await;
        let e = run(&server).await.expect_err("poll 500");
        assert_eq!(e.status, 500);
    }

    #[tokio::test]
    async fn already_completed_create_response_needs_no_poll() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_string(COMPLETED))
            .mount(&server)
            .await;
        let report = run(&server).await.expect("completed on create");
        assert!(report.text.contains("Report"));
    }

    #[tokio::test]
    async fn unknown_status_is_an_error() {
        // Guards against looping forever on a status we do not understand.
        let server = MockServer::start().await;
        mount_create(&server, "exploded").await;
        let e = run(&server).await.expect_err("unknown status");
        assert!(e.message.contains("unexpected status"), "{}", e.message);
    }
}
