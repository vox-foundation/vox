//! The one-shot benchmark trigger and the runtime demotion, with an injected benchmark and an
//! injected clock (no real time and no model are involved).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use tokio::sync::Notify;
use vox_populi::mens::predict_tier_policy::{Measurement, TierFile, tier_from_measurement, write};

use super::*;

const NOW: u64 = 1_800_000_000_000;
const BACKOFF_MS: u64 = 300_000;
const TTL_MS: u64 = 168 * 3_600_000;

fn host() -> HostKey {
    HostKey {
        os: "macos".into(),
        arch: "aarch64".into(),
        chip: "Apple M5 Max".into(),
        base_pin: PREDICT_BASE_PIN.into(),
        endpoint: "http://127.0.0.1:11436".into(),
    }
}

fn m(live_p95: u32, turn_end_p95: u32) -> Measurement {
    Measurement {
        n: 20,
        live_p95,
        turn_end_p95,
        live_p50: live_p95 / 2,
        turn_end_p50: turn_end_p95 / 2,
    }
}

/// A benchmark that counts its starts, optionally waits for `gate`, then returns `result`.
fn bench(
    result: Result<Measurement, &'static str>,
    gate: Option<Arc<Notify>>,
) -> (BenchFn, Arc<AtomicUsize>) {
    let starts = Arc::new(AtomicUsize::new(0));
    let counter = starts.clone();
    let f: BenchFn = Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
        let gate = gate.clone();
        Box::pin(async move {
            if let Some(g) = gate {
                g.notified().await;
            }
            result
        })
    });
    (f, starts)
}

fn runtime(
    stored: Option<Measurement>,
    bench: Option<BenchFn>,
) -> (TierRuntime, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    if let Some(stored) = stored {
        let (th, policy) = embedded();
        write(
            dir.path(),
            &TierFile::new(&host(), &th, &policy, stored, NOW),
        )
        .unwrap();
    }
    (TierRuntime::new(dir.path(), host(), bench), dir)
}

/// Wait (bounded) until no benchmark is in flight.
async fn settle(rt: &TierRuntime) {
    for _ in 0..400 {
        if !rt.status(NOW).benchmark_in_flight {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    panic!("the benchmark never finished");
}

fn state_file(dir: &tempfile::TempDir) -> std::path::PathBuf {
    dir.path().join("predict-tier-state.json")
}

#[tokio::test]
async fn ten_checks_on_an_unmeasured_host_start_one_benchmark_and_not_more() {
    let gate = Arc::new(Notify::new());
    let (f, starts) = bench(Ok(m(100, 900)), Some(gate.clone()));
    let (rt, _d) = runtime(None, Some(f));
    for _ in 0..10 {
        assert_eq!(
            rt.check(PredictKind::LiveGhost, NOW),
            Err(TierRefusal::Unmeasured)
        );
    }
    assert_eq!(starts.load(Ordering::SeqCst), 1);
    assert!(rt.status(NOW).benchmark_in_flight);
    // Still running long after the backoff window: the in-flight flag alone must hold it back.
    let _ = rt.check(PredictKind::LiveGhost, NOW + BACKOFF_MS + 5);
    assert_eq!(
        starts.load(Ordering::SeqCst),
        1,
        "a second benchmark started"
    );
    gate.notify_one();
    settle(&rt).await;
    assert_eq!(starts.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_successful_benchmark_writes_a_file_the_next_check_accepts_at_the_computed_tier() {
    let (f, starts) = bench(Ok(m(100, 900)), None);
    let (rt, d) = runtime(None, Some(f));
    assert_eq!(
        rt.check(PredictKind::NextPrompt, NOW),
        Err(TierRefusal::Unmeasured)
    );
    settle(&rt).await;
    assert!(state_file(&d).exists());
    let (th, policy) = embedded();
    let expected = tier_from_measurement(&m(100, 900), &th, &policy).slug();
    assert_eq!(rt.check(PredictKind::NextPrompt, NOW + 1), Ok(expected));
    assert_eq!(rt.check(PredictKind::LiveGhost, NOW + 1), Ok("local-live"));
    assert_eq!(
        starts.load(Ordering::SeqCst),
        1,
        "a valid file never triggers"
    );
}

#[tokio::test]
async fn a_failed_benchmark_writes_nothing_and_is_not_retried_before_its_backoff() {
    let (f, starts) = bench(Err("request_failed"), None);
    let (rt, d) = runtime(None, Some(f));
    let _ = rt.check(PredictKind::LiveGhost, NOW);
    settle(&rt).await;
    assert!(!state_file(&d).exists(), "a failed benchmark wrote a file");
    assert_eq!(rt.status(NOW).last_benchmark_error, Some("request_failed"));
    assert_eq!(starts.load(Ordering::SeqCst), 1);

    for t in [NOW + 1, NOW + BACKOFF_MS - 1] {
        assert_eq!(
            rt.check(PredictKind::LiveGhost, t),
            Err(TierRefusal::Unmeasured)
        );
        assert_eq!(
            starts.load(Ordering::SeqCst),
            1,
            "retried inside the backoff at {t}"
        );
    }
    let _ = rt.check(PredictKind::LiveGhost, NOW + BACKOFF_MS);
    assert_eq!(
        starts.load(Ordering::SeqCst),
        2,
        "no retry after the backoff"
    );
    settle(&rt).await;
}

#[tokio::test]
async fn a_valid_measurement_never_triggers_a_benchmark_and_an_expired_one_does() {
    let (f, starts) = bench(Ok(m(100, 900)), None);
    let (rt, _d) = runtime(Some(m(100, 900)), Some(f));
    for _ in 0..5 {
        assert!(rt.check(PredictKind::LiveGhost, NOW + 1).is_ok());
    }
    assert_eq!(starts.load(Ordering::SeqCst), 0);
    assert_eq!(
        rt.check(PredictKind::LiveGhost, NOW + TTL_MS + 1),
        Err(TierRefusal::Unmeasured)
    );
    assert_eq!(starts.load(Ordering::SeqCst), 1);
    settle(&rt).await;
}

#[tokio::test]
async fn a_host_over_budget_is_not_benchmarked_again_while_its_measurement_is_valid() {
    let (f, starts) = bench(Ok(m(100, 900)), None);
    let (rt, _d) = runtime(Some(m(100, 9000)), Some(f));
    assert_eq!(
        rt.check(PredictKind::NextPrompt, NOW + 1),
        Err(TierRefusal::Off)
    );
    assert_eq!(starts.load(Ordering::SeqCst), 0);
}

fn live(rt: &TierRuntime) -> Result<&'static str, TierRefusal> {
    rt.check(PredictKind::LiveGhost, NOW + 1)
}

/// A live host with no benchmark, so demotion is observed on its own.
fn live_host() -> (TierRuntime, tempfile::TempDir) {
    runtime(Some(m(100, 900)), None)
}

const SLOW: Option<u32> = Some(5000);
const FAST: Option<u32> = Some(50);

fn observe_all(rt: &TierRuntime, ttfts: &[Option<u32>]) {
    for t in ttfts {
        rt.observe(PredictKind::LiveGhost, *t, NOW + 1);
    }
}

#[test]
fn two_slow_observations_leave_a_live_host_live_and_a_third_demotes_it() {
    let (rt, _d) = live_host();
    observe_all(&rt, &[SLOW, SLOW]);
    assert_eq!(live(&rt), Ok("local-live"));
    observe_all(&rt, &[SLOW]);
    assert_eq!(live(&rt), Err(TierRefusal::Off));
    assert_eq!(
        rt.check(PredictKind::NextPrompt, NOW + 1),
        Ok("local-turn-end")
    );
    assert_eq!(
        rt.check(PredictKind::ReplyChips, NOW + 1),
        Ok("local-turn-end")
    );
    assert_eq!(rt.status(NOW + 1).tier, "local-turn-end");
    assert!(rt.status(NOW + 1).demoted);
}

#[test]
fn a_fast_observation_resets_the_consecutive_counter() {
    let (rt, _d) = live_host();
    observe_all(&rt, &[SLOW, SLOW, FAST, SLOW, SLOW]);
    assert_eq!(live(&rt), Ok("local-live"));
    observe_all(&rt, &[SLOW]);
    assert_eq!(live(&rt), Err(TierRefusal::Off));
}

#[test]
fn an_observation_without_a_first_chunk_does_not_count() {
    let (rt, _d) = live_host();
    observe_all(&rt, &[None, None, None, None, None]);
    assert_eq!(live(&rt), Ok("local-live"));
    observe_all(&rt, &[SLOW, SLOW, None]);
    assert_eq!(
        live(&rt),
        Ok("local-live"),
        "a missing value counted as slow"
    );
    observe_all(&rt, &[SLOW]);
    assert_eq!(live(&rt), Err(TierRefusal::Off));
}

#[test]
fn only_live_ghost_observations_count() {
    let (rt, _d) = live_host();
    for k in [PredictKind::NextPrompt, PredictKind::ReplyChips] {
        for _ in 0..6 {
            rt.observe(k, SLOW, NOW + 1);
        }
    }
    assert_eq!(live(&rt), Ok("local-live"));
}

#[tokio::test]
async fn a_later_successful_benchmark_clears_the_demotion() {
    let (f, starts) = bench(Ok(m(100, 900)), None);
    let (rt, _d) = runtime(Some(m(100, 900)), Some(f));
    observe_all(&rt, &[SLOW, SLOW, SLOW]);
    assert_eq!(
        starts.load(Ordering::SeqCst),
        1,
        "demotion marks a re-measurement"
    );
    settle(&rt).await;
    assert_eq!(live(&rt), Ok("local-live"));
    assert!(!rt.status(NOW + 1).demoted);
}

#[tokio::test]
async fn a_failed_benchmark_leaves_the_demotion_and_retries_only_after_the_backoff() {
    let (f, starts) = bench(Err("request_failed"), None);
    let (rt, _d) = runtime(Some(m(100, 900)), Some(f));
    observe_all(&rt, &[SLOW, SLOW, SLOW]);
    settle(&rt).await;
    assert_eq!(live(&rt), Err(TierRefusal::Off));
    assert_eq!(starts.load(Ordering::SeqCst), 1);
    let _ = rt.check(PredictKind::LiveGhost, NOW + BACKOFF_MS + 1);
    assert_eq!(starts.load(Ordering::SeqCst), 2);
    settle(&rt).await;
}

// ---- IN-04: a benchmark that panics must not leave the in-flight flag set ----------------------

#[tokio::test]
async fn a_panicking_benchmark_does_not_leave_the_in_flight_flag_stuck() {
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    let f: BenchFn = Arc::new(move || {
        if counter.fetch_add(1, Ordering::SeqCst) == 0 {
            Box::pin(async { panic!("the benchmark blew up") })
        } else {
            Box::pin(async { Ok(m(100, 900)) })
        }
    });
    let (rt, _d) = runtime(None, Some(f));
    let _ = rt.check(PredictKind::NextPrompt, NOW);
    settle(&rt).await;
    let st = rt.status(NOW);
    assert!(!st.benchmark_in_flight, "the flag stayed set after a panic");
    assert_eq!(st.last_benchmark_error, Some("panicked"));
    // Not stuck: once the backoff has passed the next check starts a new benchmark.
    let _ = rt.check(PredictKind::NextPrompt, NOW + BACKOFF_MS + 1);
    settle(&rt).await;
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn a_benchmark_closure_that_panics_before_returning_a_future_does_not_stick_either() {
    let f: BenchFn = Arc::new(|| panic!("the closure itself blew up"));
    let (rt, _d) = runtime(None, Some(f));
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = rt.check(PredictKind::NextPrompt, NOW);
    }));
    assert!(caught.is_err(), "control: the panic reaches the caller");
    assert!(
        !rt.status(NOW).benchmark_in_flight,
        "the flag stayed set after the closure panicked"
    );
}

// ---- WR-06: the measurement belongs to the endpoint that was measured --------------------------

const ENDPOINT_B: &str = "http://127.0.0.1:19999";

fn privacy_for(endpoint: &str) -> PredictPrivacyCfg {
    PredictPrivacyCfg {
        cloud_fallback: false,
        privacy_any: true,
        local_endpoint: Some(endpoint.to_string()),
        endpoint_source: EndpointSource::Configured,
    }
}

#[test]
fn a_measurement_of_one_endpoint_is_not_a_measurement_of_another() {
    // `runtime` stores a fast measurement for the host key's endpoint (A).
    let (rt, _d) = runtime(Some(m(100, 900)), None);
    let a = privacy_for(&host().endpoint);
    let b = PredictPrivacyCfg {
        endpoint_source: EndpointSource::DedicatedDefault,
        ..privacy_for(ENDPOINT_B)
    };
    assert_eq!(
        rt.for_privacy(&a).check(PredictKind::NextPrompt, NOW + 1),
        Ok("local-live"),
        "control: the measured endpoint is served"
    );
    assert_eq!(
        rt.for_privacy(&b).check(PredictKind::NextPrompt, NOW + 1),
        Err(TierRefusal::Unmeasured),
        "another endpoint inherited a measurement it never earned"
    );
    assert_eq!(rt.for_privacy(&b).endpoint(), ENDPOINT_B);
    assert_eq!(
        rt.for_privacy(&b).status(NOW).endpoint_source,
        "dedicated_default"
    );
}

#[tokio::test]
async fn the_benchmark_measures_the_endpoint_it_is_keyed_on_and_runtimes_for_it_share_one_run() {
    let seen = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let log = seen.clone();
    let factory: BenchFactory = Arc::new(move |cfg: PredictPrivacyCfg| {
        let (log, endpoint) = (log.clone(), cfg.resolved_endpoint());
        Arc::new(move || {
            log.lock().unwrap().push(endpoint.clone());
            Box::pin(async { Ok(m(100, 900)) }) as BenchFuture
        }) as BenchFn
    });
    let (rt, _d) = runtime(None, None);
    let rt = rt.with_bench_factory(factory);
    let b = privacy_for(ENDPOINT_B);
    // Two per-call runtimes for the same endpoint (production builds one per call).
    assert_eq!(
        rt.for_privacy(&b).check(PredictKind::NextPrompt, NOW),
        Err(TierRefusal::Unmeasured)
    );
    assert_eq!(
        rt.for_privacy(&b).check(PredictKind::NextPrompt, NOW),
        Err(TierRefusal::Unmeasured)
    );
    settle(&rt.for_privacy(&b)).await;
    assert_eq!(
        *seen.lock().unwrap(),
        [ENDPOINT_B],
        "one benchmark, of the endpoint asked about"
    );
    // The result is stored under B: B is served, the original endpoint is still unmeasured.
    assert_eq!(
        rt.for_privacy(&b).check(PredictKind::NextPrompt, NOW + 1),
        Ok("local-live")
    );
    assert_eq!(
        rt.for_privacy(&privacy_for(&host().endpoint))
            .check(PredictKind::NextPrompt, NOW + 1),
        Err(TierRefusal::Unmeasured)
    );
}

// ---- IN-03: asking whether a kind is servable never starts a benchmark -------------------------

#[tokio::test]
async fn servable_answers_like_check_but_never_starts_a_benchmark() {
    let (f, starts) = bench(Ok(m(100, 900)), None);
    let (rt, _d) = runtime(None, Some(f));
    for k in PredictKind::ALL {
        assert_eq!(rt.servable(k, NOW), Err(TierRefusal::Unmeasured), "{k:?}");
    }
    assert_eq!(starts.load(Ordering::SeqCst), 0, "servable started one");
    assert_eq!(
        rt.check(PredictKind::NextPrompt, NOW),
        Err(TierRefusal::Unmeasured)
    );
    settle(&rt).await;
    assert_eq!(starts.load(Ordering::SeqCst), 1, "control: check does");

    let (slow, _d2) = runtime(Some(m(900, 1000)), None);
    assert_eq!(
        slow.servable(PredictKind::LiveGhost, NOW + 1),
        Err(TierRefusal::Off)
    );
    assert_eq!(
        slow.servable(PredictKind::NextPrompt, NOW + 1),
        Ok("local-turn-end")
    );
}
