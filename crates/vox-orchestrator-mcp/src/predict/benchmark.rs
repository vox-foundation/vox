//! The self-benchmark: one measured time-to-first-token per host, on synthetic text only (PRED-02).
//!
//! It takes no history, no session and no draft from the caller. Every byte it sends comes from
//! the fixed corpus below, through the engine's own prompt builder and the loopback route. It
//! never builds a cloud route: the cloud flag is forced off for its requests, and it measures
//! only an endpoint that serves the pinned model.

use std::time::Duration;

use vox_orchestrator::models::ModelRegistry;
use vox_populi::mens::predict_base::{PREDICT_BASE_PIN, served_model_name_of};
use vox_populi::mens::predict_tier::summarize;
use vox_populi::mens::predict_tier_policy::{Measurement, Policy};

use super::PredictKind;
use super::context::{PredictContext, TurnRef, build_context, scrub_draft};
use super::dispatch::{DispatchRequest, dispatch};
use super::model_check::{ModelCheck, ModelCheckCache, verify};
use super::route::{PredictPrivacyCfg, RouteRefusal, select_local_route};

/// Per request. A host that cannot answer in this time has no usable tier anyway.
const REQUEST_DEADLINE: Duration = Duration::from_secs(5);
const VERIFY_DEADLINE: Duration = Duration::from_millis(1500);

/// Neutral prose the size of the engine's worst-case context (the context cap is 1500
/// characters). Nothing here comes from a user.
const CORPUS: &str = "The migration finished without errors. The team moved the reporting \
tables to the new storage layout over the weekend, and the nightly jobs ran cleanly on Monday \
morning. Query times for the weekly summary dropped, the backup finished faster than before, \
and the old tables were kept read only for one more week so that nothing could be lost by \
accident. Next steps are to update the runbook, remove the temporary views that were created \
during the move, and write a short note for the support team that explains what changed and \
who to ask if something looks different. If anything unexpected shows up in the monitoring \
dashboards, the first thing to check is the schedule of the nightly jobs, because several of \
them were shifted by an hour to avoid overlapping with the backup window. After that, compare \
the row counts of the new tables with the archived copies and record the result in the shared \
checklist so that the review on Friday has the numbers in front of it. Questions about the new \
layout can go to the platform channel, and larger requests should be written up with an \
example so that they can be planned for the next cycle. Finally, keep the checklist short, put \
the most urgent items first, mark each item with the name of the person who will do it so that \
nobody has to guess who is responsible for what, and note any item that was moved to the \
following week together with the reason for the move.";

/// Drafts for the live cell: the context stays identical, only these change.
const DRAFTS: [&str; 6] = [
    "Let me check the ",
    "I think we should ",
    "Could you also ",
    "That sounds good, but ",
    "Before we move on ",
    "One more thing about ",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BenchError {
    /// No loopback route could be built; nothing was sent.
    Route(RouteRefusal),
    /// The endpoint does not serve the pinned model (or its model list cannot be read); no
    /// completion request was sent.
    Model(ModelCheck),
    /// The fixed corpus was refused by the privacy filter (a bug in this file).
    Corpus,
    /// A request failed, timed out, or answered without any content.
    Request(&'static str),
    /// Fewer measured samples than the cells need.
    NoSamples,
}

impl BenchError {
    /// A closed slug: the only part of a failure that is ever stored or shown.
    #[must_use]
    pub fn slug(&self) -> &'static str {
        match self {
            Self::Route(_) => "route",
            Self::Model(ModelCheck::Mismatch) => "model_mismatch",
            Self::Model(_) => "model_unverified",
            Self::Corpus => "corpus",
            Self::Request(slug) => slug,
            Self::NoSamples => "no_samples",
        }
    }
}

/// The context the engine would build from a turn of `variant` followed by the corpus. Going
/// through `build_context` gives the benchmark the engine's own scrubbing and cap.
fn synthetic_context(variant: &str) -> Result<PredictContext, BenchError> {
    let text = format!("{variant}{CORPUS}");
    build_context(&[TurnRef {
        id: "bench",
        role: "assistant",
        content: &text,
    }])
    .map_err(|_| BenchError::Corpus)
}

/// A letters-only marker, distinct for every (run, request): the turn-end cell must miss the
/// prefix cache every time.
fn marker(salt: u64, i: usize) -> String {
    let mut n = salt.wrapping_add(i as u64);
    let mut s = String::from("Reference ");
    for _ in 0..12 {
        s.push(char::from(b'a' + (n % 26) as u8));
        n /= 26;
    }
    s.push_str(". ");
    s
}

fn run_salt() -> u64 {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    u64::try_from(ms).unwrap_or(0).wrapping_mul(1000)
}

async fn one(
    kind: PredictKind,
    context: &PredictContext,
    draft: Option<&str>,
    registry: &ModelRegistry,
    privacy: &PredictPrivacyCfg,
) -> Result<u32, BenchError> {
    let out = dispatch(&DispatchRequest {
        kind,
        context,
        draft,
        registry,
        privacy,
        deadline: REQUEST_DEADLINE,
        skip_local: false,
    })
    .await
    .map_err(|_| BenchError::Request("request_failed"))?;
    out.first_chunk_ms
        .ok_or(BenchError::Request("no_first_chunk"))
}

/// Measure this host: `warmup` discarded then `samples` measured requests for each of two cells,
/// a live cell (the context never changes, the draft does: the prefix is cached) and a turn-end
/// cell (the context starts differently every time: the prefix is not). Any failed request or
/// missing first chunk fails the whole run; a partial result is never returned.
pub async fn run_self_benchmark(
    cfg: &PredictPrivacyCfg,
    registry: &ModelRegistry,
    policy: &Policy,
) -> Result<Measurement, BenchError> {
    // The route first: a non-loopback endpoint stops here with nothing sent.
    select_local_route(registry, cfg).map_err(BenchError::Route)?;
    // Never a cloud attempt, whatever the user's flag says.
    let local = PredictPrivacyCfg {
        cloud_fallback: false,
        ..cfg.clone()
    };
    // Identity before traffic: a measurement of another model must never be stored under the
    // pinned base's host key.
    let served = served_model_name_of(PREDICT_BASE_PIN).expect("BUG: PREDICT_BASE_PIN malformed");
    match verify(
        &local.resolved_endpoint(),
        &served,
        0,
        &ModelCheckCache::new(),
        VERIFY_DEADLINE,
    )
    .await
    {
        ModelCheck::Confirmed => {}
        other => return Err(BenchError::Model(other)),
    }

    let warmup = policy.benchmark_warmup as usize;
    let total = warmup + policy.benchmark_samples as usize;

    let live_context = synthetic_context("Reference live. ")?;
    let mut live = Vec::new();
    for i in 0..total {
        let draft = scrub_draft(DRAFTS[i % DRAFTS.len()]).map_err(|_| BenchError::Corpus)?;
        let ms = one(
            PredictKind::LiveGhost,
            &live_context,
            Some(&draft),
            registry,
            &local,
        )
        .await?;
        if i >= warmup {
            live.push(u64::from(ms));
        }
    }

    let salt = run_salt();
    let mut turn_end = Vec::new();
    for i in 0..total {
        let context = synthetic_context(&marker(salt, i))?;
        let ms = one(PredictKind::NextPrompt, &context, None, registry, &local).await?;
        if i >= warmup {
            turn_end.push(u64::from(ms));
        }
    }

    match (summarize(&live), summarize(&turn_end)) {
        (Some(l), Some(t)) => Ok(Measurement::from_cells(&l, &t)),
        _ => Err(BenchError::NoSamples),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_corpus_passes_the_privacy_filter_at_the_worst_case_size_for_every_variant() {
        let live = synthetic_context("Reference live. ").unwrap();
        assert!(live.last_turn.starts_with("Reference live. "));
        assert!(
            live.last_turn.chars().count() >= 1200,
            "{}",
            live.last_turn.len()
        );
        assert!(live.last_turn.chars().count() <= 1500);
        assert_eq!(live.redactions, 0, "the corpus must not trip the redactor");
        for i in 0..50 {
            let m = marker(123_456_789_000, i);
            let c = synthetic_context(&m).unwrap();
            assert!(c.last_turn.starts_with(&m), "the marker was trimmed away");
            assert_eq!(c.redactions, 0, "{m}");
        }
    }

    #[test]
    fn markers_are_distinct_across_requests_and_across_runs() {
        let mut seen = std::collections::BTreeSet::new();
        for salt in [1_800_000_000_000_000_u64, 1_800_000_060_000_000] {
            for i in 0..64 {
                assert!(seen.insert(marker(salt, i)), "duplicate marker");
            }
        }
    }

    #[test]
    fn the_drafts_pass_the_draft_scrub_unchanged() {
        for d in DRAFTS {
            assert_eq!(scrub_draft(d).unwrap(), d);
        }
    }

    #[test]
    fn error_slugs_are_closed_words() {
        let all = [
            BenchError::Route(RouteRefusal::NotLoopback),
            BenchError::Model(ModelCheck::Mismatch),
            BenchError::Model(ModelCheck::Unverified),
            BenchError::Corpus,
            BenchError::Request("request_failed"),
            BenchError::NoSamples,
        ];
        for e in all {
            let s = e.slug();
            assert!(s.chars().all(|c| c.is_ascii_lowercase() || c == '_'), "{s}");
        }
    }
}
