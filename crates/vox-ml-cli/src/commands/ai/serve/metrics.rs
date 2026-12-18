//! Process-lifetime serving counters, rendered as Prometheus text on `GET /metrics`.
//!
//! Sums and counts only (no buckets): a scraper derives averages from `_sum / _count`.
// ponytail: no histograms; add buckets if p95/p99 latency is needed.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use super::worker::Generation;

#[derive(Debug, Default)]
pub struct ServeMetrics {
    requests_total: AtomicU64,
    requests_streamed_total: AtomicU64,
    requests_failed_total: AtomicU64,
    in_flight: AtomicU64,
    request_ms_sum: AtomicU64,
    request_ms_count: AtomicU64,
    ttft_ms_sum: AtomicU64,
    ttft_ms_count: AtomicU64,
    generations_total: AtomicU64,
    prompt_tokens_total: AtomicU64,
    completion_tokens_total: AtomicU64,
    kv_prefix_cache_hit_tokens_total: AtomicU64,
    prefill_ms_sum: AtomicU64,
    decode_ms_sum: AtomicU64,
    stop_eos: AtomicU64,
    stop_max_tokens: AtomicU64,
    stop_cancelled: AtomicU64,
    stop_other: AtomicU64,
}

/// Counts a request as in flight until dropped, then records its latency.
pub struct RequestGuard {
    metrics: Arc<ServeMetrics>,
    start: std::time::Instant,
}

impl Drop for RequestGuard {
    fn drop(&mut self) {
        self.metrics.in_flight.fetch_sub(1, Relaxed);
        self.metrics
            .request_ms_sum
            .fetch_add(self.start.elapsed().as_millis() as u64, Relaxed);
        self.metrics.request_ms_count.fetch_add(1, Relaxed);
    }
}

impl ServeMetrics {
    pub fn begin_request(self: &Arc<Self>, streamed: bool) -> RequestGuard {
        self.requests_total.fetch_add(1, Relaxed);
        if streamed {
            self.requests_streamed_total.fetch_add(1, Relaxed);
        }
        self.in_flight.fetch_add(1, Relaxed);
        RequestGuard {
            metrics: Arc::clone(self),
            start: std::time::Instant::now(),
        }
    }

    pub fn record_failure(&self) {
        self.requests_failed_total.fetch_add(1, Relaxed);
    }

    /// Time from request arrival to the first streamed piece.
    pub fn record_ttft(&self, ms: u64) {
        self.ttft_ms_sum.fetch_add(ms, Relaxed);
        self.ttft_ms_count.fetch_add(1, Relaxed);
    }

    pub fn record_generation(&self, g: &Generation) {
        self.generations_total.fetch_add(1, Relaxed);
        let add = |c: &AtomicU64, key| {
            c.fetch_add(g.stat_u64(key).unwrap_or(0), Relaxed);
        };
        add(&self.prompt_tokens_total, "prompt_tokens");
        add(&self.completion_tokens_total, "completion_tokens");
        add(
            &self.kv_prefix_cache_hit_tokens_total,
            "kv_prefix_cache_hit_tokens",
        );
        add(&self.prefill_ms_sum, "prefill_ms");
        add(&self.decode_ms_sum, "decode_ms");
        let stop = match g.stop_reason() {
            Some("eos") => &self.stop_eos,
            Some("max_tokens") => &self.stop_max_tokens,
            Some("cancelled") => &self.stop_cancelled,
            _ => &self.stop_other,
        };
        stop.fetch_add(1, Relaxed);
    }

    pub fn render(&self, model: &str) -> String {
        let model = model.replace('\\', "\\\\").replace('"', "\\\"");
        let l = format!("{{model=\"{model}\"}}");
        let g = |c: &AtomicU64| c.load(Relaxed);
        let mut out = String::new();
        let mut metric = |name: &str, kind: &str, help: &str, lines: &[(&str, u64)]| {
            out.push_str(&format!("# HELP {name} {help}\n# TYPE {name} {kind}\n"));
            for (suffix, v) in lines {
                out.push_str(&format!("{name}{suffix} {v}\n"));
            }
        };
        let stop = |reason: &str| format!("{{model=\"{model}\",reason=\"{reason}\"}}");
        metric(
            "vox_serve_requests_total",
            "counter",
            "Inference requests received.",
            &[(&l, g(&self.requests_total))],
        );
        metric(
            "vox_serve_requests_streamed_total",
            "counter",
            "Requests answered as SSE streams.",
            &[(&l, g(&self.requests_streamed_total))],
        );
        metric(
            "vox_serve_requests_failed_total",
            "counter",
            "Requests that ended in an error.",
            &[(&l, g(&self.requests_failed_total))],
        );
        metric(
            "vox_serve_requests_in_flight",
            "gauge",
            "Requests queued or running.",
            &[(&l, g(&self.in_flight))],
        );
        let (sum, count) = (format!("_sum{l}"), format!("_count{l}"));
        metric(
            "vox_serve_request_duration_ms",
            "summary",
            "End-to-end request latency.",
            &[
                (&sum, g(&self.request_ms_sum)),
                (&count, g(&self.request_ms_count)),
            ],
        );
        metric(
            "vox_serve_time_to_first_token_ms",
            "summary",
            "Arrival to first streamed piece.",
            &[
                (&sum, g(&self.ttft_ms_sum)),
                (&count, g(&self.ttft_ms_count)),
            ],
        );
        metric(
            "vox_serve_generations_total",
            "counter",
            "Backend generations (repair retries count separately).",
            &[(&l, g(&self.generations_total))],
        );
        metric(
            "vox_serve_prompt_tokens_total",
            "counter",
            "Prompt tokens prefilled.",
            &[(&l, g(&self.prompt_tokens_total))],
        );
        metric(
            "vox_serve_completion_tokens_total",
            "counter",
            "Tokens generated.",
            &[(&l, g(&self.completion_tokens_total))],
        );
        metric(
            "vox_serve_kv_prefix_cache_hit_tokens_total",
            "counter",
            "Prompt tokens served from the prefix cache instead of prefilled.",
            &[(&l, g(&self.kv_prefix_cache_hit_tokens_total))],
        );
        metric(
            "vox_serve_prefill_ms_total",
            "counter",
            "Milliseconds spent in prefill.",
            &[(&l, g(&self.prefill_ms_sum))],
        );
        metric(
            "vox_serve_decode_ms_total",
            "counter",
            "Milliseconds spent decoding.",
            &[(&l, g(&self.decode_ms_sum))],
        );
        let (eos, max, cancelled, other) = (
            stop("eos"),
            stop("max_tokens"),
            stop("cancelled"),
            stop("other"),
        );
        metric(
            "vox_serve_stop_reason_total",
            "counter",
            "Generations by stop reason.",
            &[
                (&eos, g(&self.stop_eos)),
                (&max, g(&self.stop_max_tokens)),
                (&cancelled, g(&self.stop_cancelled)),
                (&other, g(&self.stop_other)),
            ],
        );
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(text: &str, line_prefix: &str) -> u64 {
        text.lines()
            .find(|l| l.starts_with(line_prefix))
            .unwrap_or_else(|| panic!("missing {line_prefix}\n{text}"))
            .rsplit(' ')
            .next()
            .unwrap()
            .parse()
            .unwrap()
    }

    #[test]
    fn records_requests_generations_and_renders_prometheus_text() {
        let m = Arc::new(ServeMetrics::default());
        {
            let _g = m.begin_request(true);
            assert!(
                m.render("m")
                    .contains("vox_serve_requests_in_flight{model=\"m\"} 1")
            );
            m.record_ttft(40);
            m.record_generation(&Generation::parse(
                r#"{"generated_text":"hi","prompt_tokens":12,"completion_tokens":5,"prefill_ms":30,"decode_ms":70,"stop_reason":"eos"}"#,
            ).unwrap());
        }
        let _g = m.begin_request(false);
        m.record_failure();
        m.record_generation(&Generation::from_text("x"));
        drop(_g);

        let t = m.render("m");
        assert_eq!(value(&t, "vox_serve_requests_total{"), 2);
        assert_eq!(value(&t, "vox_serve_requests_streamed_total{"), 1);
        assert_eq!(value(&t, "vox_serve_requests_failed_total{"), 1);
        assert_eq!(value(&t, "vox_serve_requests_in_flight{"), 0);
        assert_eq!(value(&t, "vox_serve_request_duration_ms_count{"), 2);
        assert_eq!(value(&t, "vox_serve_time_to_first_token_ms_sum{"), 40);
        assert_eq!(value(&t, "vox_serve_completion_tokens_total{"), 5);
        assert_eq!(value(&t, "vox_serve_prompt_tokens_total{"), 12);
        assert_eq!(value(&t, "vox_serve_decode_ms_total{"), 70);
        assert_eq!(
            value(
                &t,
                "vox_serve_stop_reason_total{model=\"m\",reason=\"eos\"}"
            ),
            1
        );
        assert_eq!(
            value(
                &t,
                "vox_serve_stop_reason_total{model=\"m\",reason=\"other\"}"
            ),
            1
        );
        assert!(t.contains("# TYPE vox_serve_requests_total counter"));
    }

    #[test]
    fn kv_prefix_cache_hit_tokens_are_summed_and_rendered_as_a_counter() {
        let m = ServeMetrics::default();
        for text in [
            r#"{"generated_text":"a","kv_prefix_cache_hit_tokens":40}"#,
            r#"{"generated_text":"b","kv_prefix_cache_hit_tokens":2}"#,
        ] {
            m.record_generation(&Generation::parse(text).unwrap());
        }
        m.record_generation(&Generation::from_text("c"));
        let t = m.render("m");
        assert_eq!(value(&t, "vox_serve_kv_prefix_cache_hit_tokens_total{"), 42);
        assert!(t.contains("# TYPE vox_serve_kv_prefix_cache_hit_tokens_total counter"));
        assert!(t.contains("vox_serve_kv_prefix_cache_hit_tokens_total{model=\"m\"} 42"));
    }

    #[test]
    fn model_label_is_escaped() {
        let t = ServeMetrics::default().render("a\"b");
        assert!(t.contains("{model=\"a\\\"b\"}"), "{t}");
    }
}
