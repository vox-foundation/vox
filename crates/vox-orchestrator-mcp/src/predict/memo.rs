//! Per-turn memo of finished predictions, so a repeated request in the same turn costs no
//! model call. Keyed by session, kind, the last assistant turn's id and the draft: a new agent
//! turn changes the key by construction, and a typed character is a new request (live ghost).
//! Only a filtered, non-empty prediction is ever stored.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use super::PredictKind;
use super::engine::Prediction;

const DEFAULT_CAP: usize = 64;
const DEFAULT_TTL_MS: u64 = 10 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MemoKey {
    pub session: String,
    pub kind: PredictKind,
    pub turn_id: String,
    pub draft: String,
}

#[derive(Debug, Default)]
struct Inner {
    entries: HashMap<MemoKey, (Prediction, u64)>,
    order: VecDeque<MemoKey>,
}

/// Bounded first-in-first-out table with an expiry on read. Time is passed in, never read.
#[derive(Debug)]
pub struct Memo {
    inner: Mutex<Inner>,
    cap: usize,
    ttl_ms: u64,
}

impl Default for Memo {
    fn default() -> Self {
        Self::with_limits(DEFAULT_CAP, DEFAULT_TTL_MS)
    }
}

impl Memo {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn with_limits(cap: usize, ttl_ms: u64) -> Self {
        Self {
            inner: Mutex::new(Inner::default()),
            cap: cap.max(1),
            ttl_ms,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The stored prediction, unless it is older than the TTL (it is then dropped).
    #[must_use]
    pub fn get(&self, key: &MemoKey, now_ms: u64) -> Option<Prediction> {
        let mut g = self.lock();
        let (_, stored_at) = g.entries.get(key)?;
        if now_ms.saturating_sub(*stored_at) >= self.ttl_ms {
            g.entries.remove(key);
            g.order.retain(|k| k != key);
            return None;
        }
        g.entries.get(key).map(|(p, _)| p.clone())
    }

    pub fn put(&self, key: &MemoKey, value: Prediction, now_ms: u64) {
        let mut g = self.lock();
        if g.entries.insert(key.clone(), (value, now_ms)).is_none() {
            g.order.push_back(key.clone());
        }
        while g.entries.len() > self.cap {
            let Some(oldest) = g.order.pop_front() else {
                break;
            };
            g.entries.remove(&oldest);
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::predict::engine::PredictSource;

    fn key(session: &str, draft: &str) -> MemoKey {
        MemoKey {
            session: session.into(),
            kind: PredictKind::NextPrompt,
            turn_id: "t1".into(),
            draft: draft.into(),
        }
    }

    fn value(text: &str) -> Prediction {
        Prediction {
            kind: PredictKind::NextPrompt,
            text: Some(text.into()),
            chips: vec![],
            source: PredictSource::Local,
            tier: "local-live",
            model_id: "m".into(),
            latency_ms: 1,
        }
    }

    #[test]
    fn a_stored_value_is_returned_until_it_expires() {
        let m = Memo::with_limits(8, 1000);
        m.put(&key("s", ""), value("a"), 100);
        assert_eq!(
            m.get(&key("s", ""), 1099).and_then(|p| p.text).as_deref(),
            Some("a")
        );
        assert!(
            m.get(&key("s", ""), 1100).is_none(),
            "expired at exactly the TTL"
        );
        assert!(m.is_empty(), "an expired entry is dropped");
    }

    #[test]
    fn every_key_field_matters() {
        let m = Memo::new();
        m.put(&key("s", "d"), value("a"), 0);
        assert!(m.get(&key("other", "d"), 1).is_none());
        assert!(m.get(&key("s", "d2"), 1).is_none());
        let mut k = key("s", "d");
        k.kind = PredictKind::ReplyChips;
        assert!(m.get(&k, 1).is_none());
        let mut k = key("s", "d");
        k.turn_id = "t2".into();
        assert!(m.get(&k, 1).is_none());
        assert!(m.get(&key("s", "d"), 1).is_some());
    }

    #[test]
    fn the_table_holds_at_most_the_cap_and_evicts_the_oldest_first() {
        let m = Memo::with_limits(64, u64::MAX);
        for i in 0..70 {
            m.put(&key("s", &i.to_string()), value("v"), 0);
        }
        assert_eq!(m.len(), 64);
        assert!(m.get(&key("s", "0"), 1).is_none(), "oldest evicted");
        assert!(m.get(&key("s", "5"), 1).is_none());
        assert!(m.get(&key("s", "6"), 1).is_some());
        assert!(m.get(&key("s", "69"), 1).is_some());
    }

    #[test]
    fn re_putting_a_key_replaces_it_without_growing_the_table() {
        let m = Memo::with_limits(2, u64::MAX);
        m.put(&key("s", "a"), value("1"), 0);
        m.put(&key("s", "a"), value("2"), 0);
        assert_eq!(m.len(), 1);
        assert_eq!(
            m.get(&key("s", "a"), 1).and_then(|p| p.text).as_deref(),
            Some("2")
        );
    }
}
