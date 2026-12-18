//! The engine's tier hook: this host's own stored measurement decides what is served (PRED-02).
//!
//! `check` reads the per-host file on every call, so a file edited or deleted while the process
//! runs takes effect, and expiry is judged against the `now_ms` the caller passes. A host with no
//! valid measurement is `Unmeasured` for every kind, and the first such request starts exactly one
//! background self-benchmark (backed off after a failure). Nothing here reads a claim about speed.

use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use vox_populi::mens::predict_base::PREDICT_BASE_PIN;
use vox_populi::mens::predict_tier::{Sharing, embedded_tiers};
use vox_populi::mens::predict_tier_policy::{
    HostKey, Invalid, Measurement, Policy, Thresholds, Tier, TierFile, detect_host, embedded,
    read_valid, tier_from_measurement, write,
};

use super::PredictKind;
pub use super::refusal::TierRefusal;
use super::route::{EndpointSource, PredictPrivacyCfg};
use super::telemetry;

/// Wall-clock milliseconds since the Unix epoch (the clock the stored measurement uses).
#[must_use]
pub fn unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// One self-benchmark run: a measurement, or the slug of why it failed.
pub type BenchFuture = Pin<Box<dyn Future<Output = Result<Measurement, &'static str>> + Send>>;
/// The injected benchmark. Production runs `benchmark::run_self_benchmark`.
pub type BenchFn = Arc<dyn Fn() -> BenchFuture + Send + Sync>;
/// Builds the benchmark for one privacy configuration, so it measures that configuration's endpoint.
pub type BenchFactory = Arc<dyn Fn(PredictPrivacyCfg) -> BenchFn + Send + Sync>;

/// How many other endpoints keep their own benchmark state before the table is cleared.
const MAX_OTHER_ENDPOINTS: usize = 16;

/// What the status surface reports about the tier (plan 08 builds its DTO from this).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TierStatus {
    /// `local-live`, `local-turn-end` or `off`; `off` also when unmeasured.
    pub tier: &'static str,
    pub measured: bool,
    /// Why the stored measurement was not trusted, when it was not.
    pub invalid: Option<&'static str>,
    pub measured_at_unix_ms: Option<u64>,
    /// The valid stored measurement (counts and milliseconds only), when there is one.
    pub measurement: Option<Measurement>,
    /// The tracked budgets this host is judged against; `None` is the file's `null`.
    pub budgets: Thresholds,
    /// `idle`, `running` or `backoff`: the state of the one background self-benchmark.
    pub benchmark: &'static str,
    /// S1's recorded verdict: `shared` or `dedicated` (D-664-1).
    pub sharing_verdict: &'static str,
    /// Where the measured endpoint came from: `configured`, `dedicated_default`, `shared_chat`.
    pub endpoint_source: &'static str,
    /// Live use ran over the live budget too often; `live_ghost` waits for a new measurement.
    pub demoted: bool,
    pub benchmark_in_flight: bool,
    /// Slug of the last failed benchmark, cleared by a success.
    pub last_benchmark_error: Option<&'static str>,
}

fn invalid_slug(i: Invalid) -> &'static str {
    match i {
        Invalid::Missing => "missing",
        Invalid::Unreadable => "unreadable",
        Invalid::Schema => "schema",
        Invalid::HostKey => "host_key",
        Invalid::Thresholds => "thresholds",
        Invalid::Expired => "expired",
        Invalid::FromTheFuture => "from_the_future",
    }
}

#[derive(Default)]
struct State {
    in_flight: bool,
    last_attempt_ms: Option<u64>,
    last_error: Option<&'static str>,
    demoted: bool,
    /// Consecutive live requests over the live budget.
    over_budget: u32,
}

/// Cheap to clone; clones share the benchmark state. The engine's tier hook must own one
/// (`'static`).
#[derive(Clone)]
pub struct TierRuntime {
    /// `None` when the user data directory cannot be resolved: nothing is ever measured.
    dir: Option<PathBuf>,
    host: HostKey,
    thresholds: Thresholds,
    policy: Policy,
    source: EndpointSource,
    /// `None`: this runtime never benchmarks (tests that are not about the trigger).
    bench: Option<BenchFn>,
    /// Builds `bench` for another configuration (`for_privacy`); `None` keeps `bench` as is.
    bench_factory: Option<BenchFactory>,
    state: Arc<Mutex<State>>,
    /// Benchmark state of the endpoints `for_privacy` was asked about besides this runtime's own.
    other_endpoints: Arc<Mutex<HashMap<String, Arc<Mutex<State>>>>>,
}

fn lock(m: &Mutex<State>) -> MutexGuard<'_, State> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Held for the life of one benchmark. Dropped before `finish`, it means the benchmark closure or
/// future panicked (or the runtime shut down mid-run): the in-flight flag is cleared and the
/// failure recorded, so a panic cannot stop every later benchmark (IN-04).
struct InFlight {
    state: Arc<Mutex<State>>,
    finished: bool,
}

impl InFlight {
    /// Mark the benchmark settled; the caller already holds the state lock and updates it.
    fn finish(&mut self) {
        self.finished = true;
    }
}

impl Drop for InFlight {
    fn drop(&mut self) {
        if !self.finished {
            let mut st = lock(&self.state);
            st.in_flight = false;
            st.last_error = Some("panicked");
        }
    }
}

impl TierRuntime {
    /// A runtime over an explicit state directory. Tests pass a temporary one.
    #[must_use]
    pub fn new(dir: &Path, host: HostKey, bench: Option<BenchFn>) -> Self {
        let (thresholds, policy) = embedded();
        Self {
            dir: Some(dir.to_path_buf()),
            host,
            thresholds,
            policy,
            source: EndpointSource::Configured,
            bench,
            bench_factory: None,
            state: Arc::default(),
            other_endpoints: Arc::default(),
        }
    }

    #[must_use]
    pub fn with_endpoint_source(mut self, source: EndpointSource) -> Self {
        self.source = source;
        self
    }

    /// The process-wide base runtime: this machine, the pinned base and the user data directory.
    /// Its endpoint is whatever the environment said when it was first built, so callers take
    /// [`Self::for_privacy`] of it with the configuration they are about to use. This is the only
    /// production place that resolves the user data directory; no test calls it.
    pub fn global() -> &'static Self {
        static GLOBAL: OnceLock<TierRuntime> = OnceLock::new();
        GLOBAL.get_or_init(|| {
            let cfg = PredictPrivacyCfg::from_env();
            let host = detect_host(PREDICT_BASE_PIN, &cfg.resolved_endpoint());
            let dir = vox_config::paths::data_dir().map(|d| d.join("predict"));
            let (thresholds, policy) = embedded();
            // The benchmark measures the endpoint of the configuration it is built for.
            let factory: BenchFactory = Arc::new(|cfg: PredictPrivacyCfg| {
                Arc::new(move || {
                    let cfg = cfg.clone();
                    Box::pin(async move {
                        super::benchmark::run_self_benchmark(
                            &cfg,
                            &super::candidate::local_registry(),
                            &embedded().1,
                        )
                        .await
                        .map_err(|e| e.slug())
                    }) as BenchFuture
                })
            });
            Self {
                dir,
                host,
                thresholds,
                policy,
                source: cfg.endpoint_source,
                bench: Some(factory(cfg)),
                bench_factory: Some(factory),
                state: Arc::default(),
                other_endpoints: Arc::default(),
            }
        })
    }

    /// Benchmarks are built per configuration by `factory` (see [`Self::for_privacy`]).
    #[must_use]
    pub fn with_bench_factory(mut self, factory: BenchFactory) -> Self {
        self.bench_factory = Some(factory);
        self
    }

    /// The endpoint this runtime's measurement is keyed on.
    #[must_use]
    pub fn endpoint(&self) -> &str {
        &self.host.endpoint
    }

    /// This runtime re-keyed on the endpoint `cfg` resolves to now (WR-06): the stored measurement
    /// is read for that endpoint, so one taken against another endpoint is not trusted, and a
    /// benchmark measures that endpoint. Runtimes for one endpoint share one benchmark state
    /// (the in-flight flag, the backoff, the demotion); a different endpoint gets its own.
    // ponytail: take this of the base runtime, not of a result; the table of other endpoints is
    // cleared when it passes MAX_OTHER_ENDPOINTS, which only loses a dedupe, never a measurement.
    #[must_use]
    pub fn for_privacy(&self, cfg: &PredictPrivacyCfg) -> Self {
        let endpoint = cfg.resolved_endpoint();
        let state = if endpoint == self.host.endpoint {
            self.state.clone()
        } else {
            let mut others = self
                .other_endpoints
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if others.len() >= MAX_OTHER_ENDPOINTS && !others.contains_key(&endpoint) {
                others.clear();
            }
            others.entry(endpoint.clone()).or_default().clone()
        };
        let mut host = self.host.clone();
        host.endpoint = endpoint;
        let bench = match &self.bench_factory {
            Some(factory) => Some(factory(cfg.clone())),
            None => self.bench.clone(),
        };
        Self {
            host,
            source: cfg.endpoint_source,
            bench,
            state,
            ..self.clone()
        }
    }

    /// The tier this host's stored measurement earns (after any demotion), or why it earns none.
    fn tier(&self, now_ms: u64) -> Result<(Tier, Measurement, u64), Invalid> {
        let dir = self.dir.as_deref().ok_or(Invalid::Missing)?;
        let file = read_valid(dir, &self.host, &self.thresholds, now_ms, &self.policy)?;
        let tier = tier_from_measurement(&file.measurement, &self.thresholds, &self.policy);
        let tier = match tier {
            Tier::LocalLive if lock(&self.state).demoted => Tier::LocalTurnEnd,
            t => t,
        };
        Ok((tier, file.measurement, file.measured_at_unix_ms))
    }

    /// `live_ghost` is served only at `local-live`; the other two at `local-live` or
    /// `local-turn-end`. No valid measurement is `Unmeasured` (and starts a benchmark), a measured
    /// slow host is `Off`.
    pub fn check(&self, kind: PredictKind, now_ms: u64) -> Result<&'static str, TierRefusal> {
        let served = self.servable(kind, now_ms);
        if served == Err(TierRefusal::Unmeasured) || lock(&self.state).demoted {
            self.maybe_start_benchmark(now_ms);
        }
        served
    }

    /// The answer of [`Self::check`] without its side effect: nothing is benchmarked. The status
    /// surface asks this, so reading status never starts a measurement.
    pub fn servable(&self, kind: PredictKind, now_ms: u64) -> Result<&'static str, TierRefusal> {
        let Ok((tier, _, _)) = self.tier(now_ms) else {
            return Err(TierRefusal::Unmeasured);
        };
        match (kind, tier) {
            (_, Tier::LocalLive) => Ok(Tier::LocalLive.slug()),
            (PredictKind::LiveGhost, _) | (_, Tier::Off) => Err(TierRefusal::Off),
            (_, Tier::LocalTurnEnd) => Ok(Tier::LocalTurnEnd.slug()),
        }
    }

    /// A fresh local `live_ghost` answer took `ttft_ms` to its first chunk. `policy` many
    /// consecutive ones over the live budget demote the host until a new measurement succeeds. A
    /// missing value is ignored: it neither counts nor resets. A request that ran out of its
    /// deadline is reported as `TIMEOUT_OBSERVATION_MS` (over every budget), so the slowest hosts
    /// are demoted too.
    pub fn observe(&self, kind: PredictKind, ttft_ms: Option<u32>, now_ms: u64) {
        let (PredictKind::LiveGhost, Some(ttft), Some(budget)) =
            (kind, ttft_ms, self.thresholds.live_p95_ttft_ms)
        else {
            return;
        };
        let demoted_now = {
            let mut st = lock(&self.state);
            if ttft > budget {
                st.over_budget += 1;
                if st.over_budget >= self.policy.demote_after_consecutive_over_budget {
                    st.demoted = true;
                }
            } else {
                st.over_budget = 0;
            }
            st.demoted
        };
        if demoted_now {
            self.maybe_start_benchmark(now_ms);
        }
    }

    /// Ask for the one background benchmark (the status tool's `run_benchmark`). Same guards as
    /// the automatic trigger: nothing starts while one runs or inside the backoff.
    pub fn request_benchmark(&self, now_ms: u64) {
        self.maybe_start_benchmark(now_ms);
    }

    /// Start the one background benchmark unless one is running or the last attempt is inside the
    /// backoff. Needs a running tokio runtime and a benchmark; otherwise it does nothing.
    fn maybe_start_benchmark(&self, now_ms: u64) {
        let (Some(bench), Some(dir)) = (self.bench.as_ref(), self.dir.clone()) else {
            return;
        };
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        {
            let mut st = lock(&self.state);
            let backoff = u64::from(self.policy.benchmark_retry_backoff_secs) * 1000;
            let inside_backoff = st
                .last_attempt_ms
                .is_some_and(|t| now_ms < t.saturating_add(backoff));
            if st.in_flight || inside_backoff {
                return;
            }
            st.in_flight = true;
            st.last_attempt_ms = Some(now_ms);
        }
        let mut guard = InFlight {
            state: self.state.clone(),
            finished: false,
        };
        let run = bench();
        let me = self.clone();
        runtime.spawn(async move {
            let outcome = run.await;
            let written = outcome.map(|m| -> Result<(), &'static str> {
                let file = TierFile::new(&me.host, &me.thresholds, &me.policy, m, now_ms);
                write(&dir, &file).map_err(|_| "write_failed")?;
                let tier = tier_from_measurement(&m, &me.thresholds, &me.policy);
                telemetry::emit(telemetry::benchmark_event(
                    tier.slug(),
                    m.live_p95,
                    m.turn_end_p95,
                ));
                Ok(())
            });
            let mut st = lock(&me.state);
            guard.finish();
            st.in_flight = false;
            match written {
                Ok(Ok(())) => {
                    st.demoted = false;
                    st.over_budget = 0;
                    st.last_error = None;
                }
                Ok(Err(slug)) | Err(slug) => st.last_error = Some(slug),
            }
        });
    }

    #[must_use]
    pub fn status(&self, now_ms: u64) -> TierStatus {
        let (tier, invalid, at, measurement) = match self.tier(now_ms) {
            Ok((t, m, at)) => (t, None, Some(at), Some(m)),
            Err(i) => (Tier::Off, Some(invalid_slug(i)), None, None),
        };
        let st = lock(&self.state);
        let backoff = u64::from(self.policy.benchmark_retry_backoff_secs) * 1000;
        let benchmark = if st.in_flight {
            "running"
        } else if st
            .last_attempt_ms
            .is_some_and(|t| now_ms < t.saturating_add(backoff))
        {
            "backoff"
        } else {
            "idle"
        };
        TierStatus {
            tier: tier.slug(),
            measured: invalid.is_none(),
            invalid,
            measured_at_unix_ms: at,
            measurement,
            budgets: self.thresholds,
            benchmark,
            sharing_verdict: match embedded_tiers().sharing_verdict {
                Sharing::Shared => "shared",
                Sharing::Dedicated => "dedicated",
            },
            endpoint_source: self.source.slug(),
            demoted: st.demoted,
            benchmark_in_flight: st.in_flight,
            last_benchmark_error: st.last_error,
        }
    }
}

#[cfg(test)]
#[path = "tier_runtime_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "tier_trigger_tests.rs"]
mod trigger_tests;
