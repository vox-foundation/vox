//! Newest-request-wins registry (D-664-9), keyed by session and kind.
//!
//! A request registers with an id (the client's, or `latest + 1`). A higher id cancels the one
//! before it; an id that is not higher is [`Stale`] and cancels nothing. [`SupersedeRegistry::guarded`]
//! runs a future under that rule and removes its entry on every exit, including a drop or a panic.

use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tokio::sync::Notify;

use super::PredictKind;

/// Most entries the table keeps; past it the oldest registration is forgotten.
const MAX_ENTRIES: usize = 256;

/// The request is not the newest for its session and kind (or a newer one replaced it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stale;

/// Handle a request holds to learn whether a newer one replaced it.
#[derive(Debug, Clone)]
pub struct SupersedeToken {
    id: u64,
    cancelled: Arc<AtomicBool>,
    notify: Arc<Notify>,
}

impl SupersedeToken {
    /// The id this request was registered under.
    #[must_use]
    pub fn id(&self) -> u64 {
        self.id
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// Resolves once a newer request has replaced this one.
    pub async fn cancelled(&self) {
        // Created before the flag check: a cancel between the check and the await is not lost.
        let notified = self.notify.notified();
        if !self.is_cancelled() {
            notified.await;
        }
    }

    fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }
}

type Key = (String, PredictKind);

#[derive(Debug, Default)]
struct Table {
    entries: HashMap<Key, SupersedeToken>,
    order: VecDeque<Key>,
}

/// Process-wide record of the newest request per session and kind.
#[derive(Debug, Default)]
pub struct SupersedeRegistry {
    table: Mutex<Table>,
}

/// Removes the registration when dropped, whatever way the work ended.
struct Finish<'a> {
    registry: &'a SupersedeRegistry,
    session: &'a str,
    kind: PredictKind,
    id: u64,
}

impl Drop for Finish<'_> {
    fn drop(&mut self) {
        self.registry.finish(self.session, self.kind, self.id);
    }
}

impl SupersedeRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Table> {
        self.table.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Register a request. A higher id (or `None`, which is `latest + 1`) cancels the previous
    /// one for the same session and kind; an id that is not higher returns [`Stale`].
    pub fn register(
        &self,
        session: &str,
        kind: PredictKind,
        id: Option<u64>,
    ) -> Result<SupersedeToken, Stale> {
        let mut t = self.lock();
        let key = (session.to_string(), kind);
        let latest = t.entries.get(&key).map_or(0, SupersedeToken::id);
        let id = id.unwrap_or(latest.saturating_add(1));
        if id <= latest {
            return Err(Stale);
        }
        let token = SupersedeToken {
            id,
            cancelled: Arc::default(),
            notify: Arc::default(),
        };
        if let Some(old) = t.entries.insert(key.clone(), token.clone()) {
            old.cancel();
        } else {
            t.order.push_back(key);
            if t.order.len() > MAX_ENTRIES
                && let Some(oldest) = t.order.pop_front()
            {
                t.entries.remove(&oldest);
            }
        }
        Ok(token)
    }

    /// Remove the entry, but only while `id` is still the current one for its session and kind.
    pub fn finish(&self, session: &str, kind: PredictKind, id: u64) {
        let mut t = self.lock();
        let key = (session.to_string(), kind);
        if t.entries.get(&key).is_some_and(|t| t.id == id) {
            t.entries.remove(&key);
            t.order.retain(|k| *k != key);
        }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.lock().entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Run `work` while it is the newest request for its session and kind. A stale arrival never
    /// polls `work`; a request replaced mid-flight drops `work` (and with it the model stream).
    /// The registration is removed on every exit.
    pub async fn guarded<F: Future>(
        &self,
        session: &str,
        kind: PredictKind,
        id: Option<u64>,
        work: F,
    ) -> Result<F::Output, Stale> {
        let token = self.register(session, kind, id)?;
        let _finish = Finish {
            registry: self,
            session,
            kind,
            id: token.id(),
        };
        tokio::select! {
            biased;
            () = token.cancelled() => Err(Stale),
            out = work => Ok(out),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const K: PredictKind = PredictKind::NextPrompt;

    #[test]
    fn a_higher_id_cancels_the_previous_token_and_a_stale_id_cancels_nothing() {
        let r = SupersedeRegistry::new();
        let a = r.register("s", K, Some(1)).expect("first registration");
        assert!(!a.is_cancelled());
        let b = r.register("s", K, Some(2)).expect("newer registration");
        assert!(a.is_cancelled(), "the older token must be cancelled");
        assert!(!b.is_cancelled());
        assert_eq!(r.register("s", K, Some(1)).unwrap_err(), Stale);
        assert_eq!(r.register("s", K, Some(2)).unwrap_err(), Stale, "equal id");
        assert!(!b.is_cancelled(), "a stale arrival cancels nothing");
        assert_eq!(r.len(), 1);
    }

    #[test]
    fn none_takes_the_next_id_and_cancels_the_previous() {
        let r = SupersedeRegistry::new();
        let a = r.register("s", K, None).unwrap();
        let b = r.register("s", K, None).unwrap();
        assert!(a.is_cancelled() && !b.is_cancelled());
        let c = r.register("s", K, Some(10)).unwrap();
        assert!(b.is_cancelled());
        let d = r.register("s", K, None).unwrap();
        assert!(c.is_cancelled(), "None after id 10 is 11");
        assert!(!d.is_cancelled());
    }

    #[test]
    fn sessions_and_kinds_are_independent() {
        let r = SupersedeRegistry::new();
        let a = r.register("s1", K, Some(1)).unwrap();
        let other_session = r.register("s2", K, Some(1)).unwrap();
        let other_kind = r.register("s1", PredictKind::ReplyChips, Some(1)).unwrap();
        assert!(!a.is_cancelled() && !other_session.is_cancelled() && !other_kind.is_cancelled());
        assert_eq!(r.len(), 3);
    }

    #[test]
    fn finish_removes_the_entry_only_when_that_id_is_still_current() {
        let r = SupersedeRegistry::new();
        let _a = r.register("s", K, Some(1)).unwrap();
        let _b = r.register("s", K, Some(2)).unwrap();
        r.finish("s", K, 1);
        assert_eq!(r.len(), 1, "an older id must not remove the newer entry");
        assert_eq!(
            r.register("s", K, Some(2)).unwrap_err(),
            Stale,
            "the newer entry is still registered"
        );
        r.finish("s", K, 2);
        assert!(r.is_empty());
    }

    #[test]
    fn the_table_never_holds_more_than_256_entries_and_drops_the_oldest() {
        let r = SupersedeRegistry::new();
        for i in 0..300 {
            let _ = r.register(&format!("s{i}"), K, Some(1)).unwrap();
        }
        assert_eq!(r.len(), 256);
        // s0 was dropped (a fresh registration is accepted); s299 is still held.
        assert!(r.register("s299", K, Some(1)).is_err());
        assert!(r.register("s0", K, Some(1)).is_ok());
        assert!(r.len() <= 256);
    }

    #[tokio::test]
    async fn an_awaiting_cancelled_resolves_when_a_newer_request_registers() {
        let r = SupersedeRegistry::new();
        let a = r.register("s", K, Some(1)).unwrap();
        let waiting = tokio::spawn({
            let a = a.clone();
            async move { a.cancelled().await }
        });
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert!(!waiting.is_finished());
        let _b = r.register("s", K, Some(2)).unwrap();
        tokio::time::timeout(Duration::from_secs(2), waiting)
            .await
            .expect("cancelled() never resolved")
            .unwrap();
        // Already cancelled: resolves at once, no wakeup needed.
        tokio::time::timeout(Duration::from_millis(100), a.cancelled())
            .await
            .expect("a cancelled token resolves immediately");
    }

    #[tokio::test]
    async fn guarded_cancels_the_older_work_and_refuses_a_stale_arrival_without_polling_it() {
        let r = Arc::new(SupersedeRegistry::new());
        let polled = Arc::new(AtomicBool::new(false));
        let older = tokio::spawn({
            let r = r.clone();
            async move {
                r.guarded("s", K, Some(1), async {
                    tokio::time::sleep(Duration::from_secs(30)).await;
                    "done"
                })
                .await
            }
        });
        tokio::time::sleep(Duration::from_millis(30)).await;
        let started = std::time::Instant::now();
        let newer = r.guarded("s", K, Some(2), async { "newer" }).await;
        assert_eq!(newer, Ok("newer"));
        assert_eq!(older.await.unwrap(), Err(Stale));
        assert!(started.elapsed() < Duration::from_secs(5));

        let _hold = r.register("s", PredictKind::LiveGhost, Some(5)).unwrap();
        let p = polled.clone();
        let late = r
            .guarded("s", PredictKind::LiveGhost, Some(4), async move {
                p.store(true, std::sync::atomic::Ordering::SeqCst);
            })
            .await;
        assert_eq!(late, Err(Stale));
        assert!(!polled.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[tokio::test]
    async fn guarded_leaves_no_entry_on_success_supersede_drop_or_panic() {
        let r = Arc::new(SupersedeRegistry::new());
        assert_eq!(r.guarded("s", K, Some(1), async { 1 }).await, Ok(1));
        assert!(r.is_empty(), "success");

        let t = tokio::spawn({
            let r = r.clone();
            async move {
                r.guarded("s", K, Some(2), async {
                    if true {
                        panic!("boom");
                    }
                })
                .await
            }
        });
        assert!(t.await.unwrap_err().is_panic());
        assert!(r.is_empty(), "panic in the work");

        let t = tokio::spawn({
            let r = r.clone();
            async move {
                r.guarded("s", K, Some(3), std::future::pending::<()>())
                    .await
            }
        });
        tokio::time::sleep(Duration::from_millis(30)).await;
        assert_eq!(r.len(), 1);
        t.abort();
        let _ = t.await;
        assert!(r.is_empty(), "the caller dropped the future");
    }
}
