//! Tauri commands for the local-first prediction engine (664-09). Served by the daemon through
//! the `vox_predict_complete`, `vox_predict_status` and `vox_predict_feedback` MCP tools.
//!
//! Client half of "newest request wins": every `predict_complete` call takes the next id for its
//! (session, kind) pair and sends it as `request_id`; a newer call for the same pair makes the
//! older one return a `superseded` result at once and drops its in-flight daemon request (the
//! backend registry and the serve process react to that drop). A reply that arrives after a
//! newer request was registered is also reported as `superseded`, so a stale answer never
//! reaches the UI. Nothing here can carry a cloud setting: cloud fallback is a configuration
//! key only.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use crate::remote::backend::BackendState;
use crate::remote::calls::{BackendCalls, tool_data};
use serde_json::{Value, json};
use tauri::State;
use tokio::sync::watch;
pub use vox_orchestrator_mcp::gui_ops::dto::predict::{PredictCompleteDto, PredictStatusDto};
use vox_orchestrator_mcp::predict::context::tail_draft;

const COMPLETE_TOOL: &str = "vox_predict_complete";
const STATUS_TOOL: &str = "vox_predict_status";
const FEEDBACK_TOOL: &str = "vox_predict_feedback";
const KINDS: [&str; 3] = ["next_prompt", "live_ghost", "reply_chips"];

type Key = (String, String);

/// Latest request id per (session, kind). Ids come from one counter, so they strictly increase
/// per key (and never repeat after a key's entry is removed).
///
/// The daemon keeps the highest id per key while a request runs, and a restarted GUI must not
/// issue ids below one the previous process sent (it would be answered `superseded`), so the
/// process counter starts from the wall clock, `1024` ids per millisecond.
#[derive(Default)]
pub(crate) struct Tracker {
    next: AtomicU64,
    latest: Mutex<HashMap<Key, Arc<watch::Sender<u64>>>>,
}

/// One registered request; dropping it removes the key's entry if no newer request exists.
struct Ticket<'a> {
    tracker: &'a Tracker,
    key: Key,
    seq: u64,
    tx: Arc<watch::Sender<u64>>,
    rx: watch::Receiver<u64>,
}

impl Tracker {
    /// A tracker whose first id is above every id a tracker seeded earlier than `unix_ms` could
    /// have issued, as long as that one sent fewer than 1024 requests per elapsed millisecond.
    fn seeded_at(unix_ms: u64) -> Self {
        Self {
            next: AtomicU64::new(unix_ms.saturating_mul(1024)),
            ..Self::default()
        }
    }

    fn for_this_process() -> Self {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
        Self::seeded_at(now)
    }

    fn register(&self, key: Key) -> Ticket<'_> {
        let mut map = self.latest.lock().unwrap_or_else(|e| e.into_inner());
        let seq = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let tx = map
            .entry(key.clone())
            .or_insert_with(|| Arc::new(watch::channel(0).0))
            .clone();
        tx.send_replace(seq);
        let rx = tx.subscribe();
        Ticket {
            tracker: self,
            key,
            seq,
            tx,
            rx,
        }
    }
}

impl Ticket<'_> {
    fn is_superseded(&self) -> bool {
        *self.tx.borrow() > self.seq
    }

    /// Resolves once a newer request exists for this key.
    async fn newer(&mut self) {
        let seq = self.seq;
        if self.rx.wait_for(|latest| *latest > seq).await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

impl Drop for Ticket<'_> {
    fn drop(&mut self) {
        let mut map = self
            .tracker
            .latest
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if *self.tx.borrow() == self.seq {
            map.remove(&self.key);
        }
    }
}

static TRACKER: LazyLock<Tracker> = LazyLock::new(Tracker::for_this_process);

fn superseded(kind: &str) -> PredictCompleteDto {
    PredictCompleteDto {
        status: "superseded".to_string(),
        kind: kind.to_string(),
        source: None,
        tier: None,
        latency_ms: None,
        text: None,
        chips: None,
        reason: None,
    }
}

pub(crate) async fn complete_impl<B: BackendCalls>(
    b: &B,
    tracker: &Tracker,
    session_id: String,
    kind: String,
    draft: Option<String>,
) -> Result<PredictCompleteDto, String> {
    if !KINDS.contains(&kind.as_str()) {
        return Err(format!("predict_complete: unknown kind `{}`", clip(&kind)));
    }
    if session_id.trim().is_empty() {
        return Err("predict_complete: session_id must not be empty".to_string());
    }
    let mut ticket = tracker.register((session_id.clone(), kind.clone()));
    let mut args = json!({ "session_id": session_id, "kind": kind, "request_id": ticket.seq });
    if kind == "live_ghost"
        && let Some(d) = draft.filter(|d| !d.trim().is_empty())
    {
        args["draft"] = Value::String(tail_draft(&d).to_string());
    }
    let call = async {
        let envelope = b.call_tool(COMPLETE_TOOL, args).await?;
        tool_data::<PredictCompleteDto>(COMPLETE_TOOL, envelope)
    };
    tokio::select! {
        biased;
        () = ticket.newer() => Ok(superseded(&kind)),
        reply = call => {
            if ticket.is_superseded() { Ok(superseded(&kind)) } else { reply }
        }
    }
}

pub(crate) async fn status_impl<B: BackendCalls>(
    b: &B,
    run_benchmark: bool,
) -> Result<PredictStatusDto, String> {
    let args = if run_benchmark {
        json!({ "run_benchmark": true })
    } else {
        json!({})
    };
    tool_data(STATUS_TOOL, b.call_tool(STATUS_TOOL, args).await?)
}

pub(crate) async fn feedback_impl<B: BackendCalls>(
    b: &B,
    kind: String,
    outcome: String,
) -> Result<(), String> {
    if !KINDS.contains(&kind.as_str()) {
        return Err(format!("predict_feedback: unknown kind `{}`", clip(&kind)));
    }
    if outcome != "accepted" && outcome != "dismissed" {
        return Err(format!(
            "predict_feedback: outcome must be accepted or dismissed, got `{}`",
            clip(&outcome)
        ));
    }
    let args = json!({ "kind": kind, "outcome": outcome });
    tool_data::<Value>(FEEDBACK_TOOL, b.call_tool(FEEDBACK_TOOL, args).await?).map(|_| ())
}

fn clip(s: &str) -> String {
    s.chars().take(40).collect()
}

/// One prediction for `kind` in `session_id`; `draft` only counts for `live_ghost`.
#[tauri::command]
pub async fn predict_complete(
    backend: State<'_, Arc<BackendState>>,
    session_id: String,
    kind: String,
    draft: Option<String>,
) -> Result<PredictCompleteDto, String> {
    complete_impl(&backend.current().await, &TRACKER, session_id, kind, draft).await
}

/// The measured tier, per-kind enablement, recorded offline rates, sharing verdict and endpoint
/// source. `run_benchmark` starts the one background latency benchmark; it never waits for it.
#[tauri::command]
pub async fn predict_status(
    backend: State<'_, Arc<BackendState>>,
    run_benchmark: Option<bool>,
) -> Result<PredictStatusDto, String> {
    status_impl(&backend.current().await, run_benchmark.unwrap_or(false)).await
}

/// Count one accepted or dismissed prediction (counts only; no text crosses this command).
#[tauri::command]
pub async fn predict_feedback(
    backend: State<'_, Arc<BackendState>>,
    kind: String,
    outcome: String,
) -> Result<(), String> {
    feedback_impl(&backend.current().await, kind, outcome).await
}

#[cfg(test)]
mod restart_tests;

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    use super::*;
    use crate::remote::calls::fake::FakeBackend;

    fn ok_reply(kind: &str, text: &str) -> Value {
        json!({ "success": true, "data": {
            "status": "ok", "kind": kind, "source": "local", "tier": "local-live",
            "latency_ms": 41, "text": text
        }})
    }

    /// Answers the first call only after `release` fires; records the ids it was sent and
    /// whether its pending future was dropped.
    struct GateBackend {
        release: tokio::sync::Notify,
        ids: Mutex<Vec<u64>>,
        dropped: AtomicBool,
        replies: Mutex<Vec<Value>>,
    }

    struct DropFlag<'a>(&'a AtomicBool, bool);
    impl Drop for DropFlag<'_> {
        fn drop(&mut self) {
            if !self.1 {
                self.0.store(true, Ordering::SeqCst);
            }
        }
    }

    impl GateBackend {
        fn new(replies: Vec<Value>) -> Self {
            Self {
                release: tokio::sync::Notify::new(),
                ids: Mutex::new(Vec::new()),
                dropped: AtomicBool::new(false),
                replies: Mutex::new(replies),
            }
        }
    }

    impl BackendCalls for GateBackend {
        async fn call_tool(&self, _tool: &str, args: Value) -> Result<Value, String> {
            let first = {
                let mut ids = self.ids.lock().unwrap();
                ids.push(args["request_id"].as_u64().unwrap());
                ids.len() == 1
            };
            let mut done = DropFlag(&self.dropped, !first);
            if first {
                self.release.notified().await;
            }
            done.1 = true;
            let mut r = self.replies.lock().unwrap();
            Ok(r.remove(0))
        }
        async fn api_v2_get(&self, _p: &str) -> Result<Value, String> {
            Err("unused".to_string())
        }
    }

    async fn go<B: BackendCalls>(
        b: &B,
        t: &Tracker,
        session: &str,
        kind: &str,
        draft: Option<&str>,
    ) -> Result<PredictCompleteDto, String> {
        complete_impl(b, t, session.into(), kind.into(), draft.map(str::to_string)).await
    }

    #[tokio::test]
    async fn complete_sends_the_closed_arguments_and_the_draft_only_for_live_ghost() {
        let b = FakeBackend::new().on_tool(COMPLETE_TOOL, Ok(ok_reply("live_ghost", "world")));
        let t = Tracker::default();
        let r = go(&b, &t, "s1", "live_ghost", Some("hello "))
            .await
            .unwrap();
        assert_eq!(r.text.as_deref(), Some("world"));
        go(&b, &t, "s1", "live_ghost", Some("   ")).await.unwrap();
        go(&b, &t, "s1", "next_prompt", Some("ignored"))
            .await
            .unwrap();
        go(&b, &t, "s1", "reply_chips", None).await.unwrap();
        let calls = b.calls();
        assert_eq!(calls[0].0, format!("tool:{COMPLETE_TOOL}"));
        assert_eq!(calls[0].1["draft"], "hello ");
        assert_eq!(calls[0].1["kind"], "live_ghost");
        assert_eq!(calls[0].1["session_id"], "s1");
        for c in &calls[1..] {
            assert!(c.1.get("draft").is_none(), "no draft expected: {}", c.1);
        }
        for c in &calls {
            let mut keys: Vec<_> = c.1.as_object().unwrap().keys().cloned().collect();
            keys.sort();
            assert!(
                keys.iter()
                    .all(|k| ["draft", "kind", "request_id", "session_id"].contains(&k.as_str())),
                "unexpected argument in {keys:?}"
            );
        }
    }

    #[tokio::test]
    async fn an_unknown_kind_or_blank_session_fails_before_any_call() {
        let b = FakeBackend::new();
        let t = Tracker::default();
        let e = go(&b, &t, "s", "poem", None).await.unwrap_err();
        assert!(e.contains("unknown kind"), "{e}");
        assert!(go(&b, &t, "  ", "next_prompt", None).await.is_err());
        assert!(b.calls().is_empty());
    }

    #[tokio::test]
    async fn refused_empty_and_superseded_replies_pass_through_and_errors_name_the_tool() {
        let reply = |status: &str, extra: Value| {
            let mut d = json!({ "status": status, "kind": "next_prompt" });
            d.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            Ok(json!({ "success": true, "data": d }))
        };
        let b = FakeBackend::new()
            .on_tool(
                COMPLETE_TOOL,
                reply("refused", json!({ "reason": "gate_no_offline_result" })),
            )
            .on_tool(COMPLETE_TOOL, reply("empty", json!({})))
            .on_tool(COMPLETE_TOOL, reply("superseded", json!({})))
            .on_tool(COMPLETE_TOOL, Err("daemon unreachable".to_string()));
        let t = Tracker::default();
        let r = go(&b, &t, "s", "next_prompt", None).await.unwrap();
        assert_eq!(
            (r.status.as_str(), r.reason.as_deref()),
            ("refused", Some("gate_no_offline_result"))
        );
        assert_eq!(
            go(&b, &t, "s", "next_prompt", None).await.unwrap().status,
            "empty"
        );
        assert_eq!(
            go(&b, &t, "s", "next_prompt", None).await.unwrap().status,
            "superseded"
        );
        let e = go(&b, &t, "s", "next_prompt", None).await.unwrap_err();
        assert!(e.contains("daemon unreachable"), "{e}");
        let denial = FakeBackend::new().on_tool(
            COMPLETE_TOOL,
            Ok(json!({ "success": false, "error": "boom" })),
        );
        let e = go(&denial, &t, "s", "next_prompt", None).await.unwrap_err();
        assert!(e.contains(COMPLETE_TOOL) && e.contains("boom"), "{e}");
    }

    #[tokio::test]
    async fn a_newer_call_supersedes_the_older_one_and_drops_its_backend_request() {
        let b = GateBackend::new(vec![ok_reply("live_ghost", "second")]);
        let t = Tracker::default();
        let first = go(&b, &t, "s1", "live_ghost", Some("a"));
        let second = async {
            tokio::time::sleep(Duration::from_millis(30)).await;
            go(&b, &t, "s1", "live_ghost", Some("ab")).await
        };
        let (first, second) = tokio::time::timeout(Duration::from_secs(5), async {
            tokio::join!(first, second)
        })
        .await
        .expect("the older call must not wait for its backend");
        assert_eq!(first.unwrap().status, "superseded");
        assert_eq!(second.unwrap().text.as_deref(), Some("second"));
        assert!(
            b.dropped.load(Ordering::SeqCst),
            "the older backend future must be dropped"
        );
        let ids = b.ids.lock().unwrap().clone();
        assert_eq!(ids.len(), 2);
        assert!(ids[1] > ids[0], "request ids must increase: {ids:?}");
    }

    /// Registers a newer request for the same key while its own call is still running, then
    /// answers successfully: the answer is stale by the time it is returned.
    struct NewerArrivesDuringCall<'a>(&'a Tracker);

    impl BackendCalls for NewerArrivesDuringCall<'_> {
        async fn call_tool(&self, _tool: &str, _args: Value) -> Result<Value, String> {
            drop(self.0.register(("s".into(), "next_prompt".into())));
            Ok(ok_reply("next_prompt", "stale"))
        }
        async fn api_v2_get(&self, _p: &str) -> Result<Value, String> {
            Err("unused".to_string())
        }
    }

    #[tokio::test]
    async fn a_reply_that_arrives_after_a_newer_registration_is_reported_superseded() {
        let t = Tracker::default();
        let r = go(&NewerArrivesDuringCall(&t), &t, "s", "next_prompt", None)
            .await
            .unwrap();
        assert_eq!(r.status, "superseded");
        assert!(r.text.is_none(), "a stale answer must not reach the UI");
    }

    #[tokio::test]
    async fn other_sessions_and_other_kinds_do_not_supersede() {
        for (s2, k2) in [("s2", "live_ghost"), ("s1", "next_prompt")] {
            let b = GateBackend::new(vec![
                ok_reply("live_ghost", "other"),
                ok_reply("live_ghost", "first"),
            ]);
            let t = Tracker::default();
            let first = go(&b, &t, "s1", "live_ghost", Some("a"));
            let second = async {
                tokio::time::sleep(Duration::from_millis(30)).await;
                let r = go(&b, &t, s2, k2, Some("b")).await;
                b.release.notify_one();
                r
            };
            let (first, second) = tokio::time::timeout(Duration::from_secs(5), async {
                tokio::join!(first, second)
            })
            .await
            .unwrap();
            assert_eq!(
                first.unwrap().status,
                "ok",
                "{s2}/{k2} must not supersede s1/live_ghost"
            );
            assert_eq!(second.unwrap().status, "ok");
        }
    }

    #[tokio::test]
    async fn ids_strictly_increase_per_key_and_the_table_does_not_grow() {
        let t = Tracker::default();
        let a = t.register(("s".into(), "next_prompt".into())).seq;
        let b = t.register(("s".into(), "next_prompt".into())).seq;
        let c = t.register(("s".into(), "next_prompt".into())).seq;
        assert!(a < b && b < c);
        assert!(
            t.latest.lock().unwrap().is_empty(),
            "finished requests leave no entry"
        );
    }

    #[tokio::test]
    async fn status_sends_run_benchmark_only_when_true() {
        let dto = json!({
            "tier": "off", "tier_reason": "unmeasured_no_file", "measurement": null,
            "budgets": { "live_p95_ttft_ms": null, "turn_end_p95_ttft_ms": null },
            "benchmark": "idle", "cloud_fallback": false,
            "sharing_verdict": "dedicated", "endpoint_source": "dedicated_default",
            "model": { "served_model": "qwen3.5-0.8b", "verified_by": "served_model_id", "revision_verified": false },
            "kinds": []
        });
        let b =
            FakeBackend::new().on_tool(STATUS_TOOL, Ok(json!({ "success": true, "data": dto })));
        let s = status_impl(&b, false).await.unwrap();
        status_impl(&b, true).await.unwrap();
        assert_eq!(
            (s.sharing_verdict.as_str(), s.endpoint_source.as_str()),
            ("dedicated", "dedicated_default")
        );
        let calls = b.calls();
        assert_eq!(calls[0].1, json!({}));
        assert_eq!(calls[1].1, json!({ "run_benchmark": true }));
    }

    #[tokio::test]
    async fn feedback_rejects_anything_but_accepted_or_dismissed_before_any_call() {
        let b = FakeBackend::new().on_tool(
            FEEDBACK_TOOL,
            Ok(json!({ "success": true, "data": { "recorded": true } })),
        );
        feedback_impl(&b, "next_prompt".into(), "accepted".into())
            .await
            .unwrap();
        feedback_impl(&b, "reply_chips".into(), "dismissed".into())
            .await
            .unwrap();
        for bad in ["shown", "", "ACCEPTED", "accepted "] {
            assert!(
                feedback_impl(&b, "next_prompt".into(), bad.into())
                    .await
                    .is_err(),
                "{bad:?}"
            );
        }
        assert!(
            feedback_impl(&b, "poem".into(), "accepted".into())
                .await
                .is_err()
        );
        assert_eq!(b.calls().len(), 2);
        assert_eq!(
            b.calls()[0].1,
            json!({ "kind": "next_prompt", "outcome": "accepted" })
        );
    }

    #[test]
    fn no_command_signature_can_carry_a_cloud_setting() {
        let src = include_str!("predict.rs");
        let code = src.split("#[cfg(test)]").next().unwrap();
        for word in ["cloud_fallback", "allow_cloud", "cloud:"] {
            assert!(
                !code.contains(word),
                "`{word}` must not appear in the command module"
            );
        }
    }
}
