//! Correlation-scoped question routing between agents (`ask` / `answer`).
//!
//! [`QARouter`](crate::qa::QARouter) stores pending prompts keyed by [`CorrelationId`](crate::types::CorrelationId) so asynchronous
//! replies can find the original asker without a global mailbox.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::Instant;

use crate::sync_lock;
use crate::types::{AgentId, CorrelationId, CorrelationIdGenerator};

const MAX_RESOLVED_ANSWERS: usize = 128;

/// Question waiting for a correlated answer from another agent.
pub struct PendingQuestion {
    /// Agent that asked the question.
    pub from: AgentId,
    /// Agent expected to answer (unicast).
    pub to: AgentId,
    /// Full question text.
    pub question: String,
    /// When the question was registered (for timeouts).
    pub asked_at: Instant,
}

struct QARouterInner {
    pending: HashMap<CorrelationId, PendingQuestion>,
    resolved: VecDeque<(CorrelationId, AgentId, AgentId, String)>,
}

/// In-memory ask queue with monotonic correlation ids and bounded resolved answers.
#[derive(Clone)]
pub struct QARouter {
    inner: Arc<std::sync::RwLock<QARouterInner>>,
    correlator: Arc<CorrelationIdGenerator>,
}

impl QARouter {
    /// Empty router; correlations start from a fresh generator.
    pub fn new() -> Self {
        Self {
            inner: Arc::new(std::sync::RwLock::new(QARouterInner {
                pending: HashMap::new(),
                resolved: VecDeque::new(),
            })),
            correlator: Arc::new(CorrelationIdGenerator::new()),
        }
    }

    /// Registers a pending question and returns its id for later `answer`.
    pub fn ask(&self, from: AgentId, to: AgentId, question: impl Into<String>) -> CorrelationId {
        let corr_id = self.correlator.next();
        let q = PendingQuestion {
            from,
            to,
            question: question.into(),
            asked_at: Instant::now(),
        };
        sync_lock::rw_write(&self.inner).pending.insert(corr_id, q);
        corr_id
    }

    /// Completes a round-trip, persists `answer` in the bounded resolved ring under the
    /// single internal lock, and returns the original asker if the id was valid.
    pub fn answer(&self, corr_id: CorrelationId, answer: &str) -> Option<AgentId> {
        let mut inner = sync_lock::rw_write(&self.inner);
        let q = inner.pending.remove(&corr_id)?;
        if inner.resolved.len() >= MAX_RESOLVED_ANSWERS {
            inner.resolved.pop_front();
        }
        inner
            .resolved
            .push_back((corr_id, q.from, q.to, answer.to_string()));
        Some(q.from)
    }

    /// Looks up a previously stored answer for `corr_id`.
    #[must_use]
    pub fn lookup_answer(&self, corr_id: CorrelationId) -> Option<String> {
        sync_lock::rw_read(&self.inner)
            .resolved
            .iter()
            .rev()
            .find(|(id, _, _, _)| *id == corr_id)
            .map(|(_, _, _, answer)| answer.clone())
    }

    /// Lists open questions addressed to `to_agent` (for inbox UIs).
    pub fn pending_questions(&self, to_agent: AgentId) -> Vec<(CorrelationId, String)> {
        sync_lock::rw_read(&self.inner)
            .pending
            .iter()
            .filter(|(_, q)| q.to == to_agent)
            .map(|(k, q)| (*k, q.question.clone()))
            .collect()
    }
}

impl Default for QARouter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answer_persists_and_lookup_retrieves_bounded_history() {
        let router = QARouter::new();
        let cid = router.ask(AgentId(1), AgentId(0), "Proceed?");
        assert_eq!(router.lookup_answer(cid), None);
        assert_eq!(router.answer(cid, "Yes, proceed."), Some(AgentId(1)));
        assert_eq!(router.lookup_answer(cid).as_deref(), Some("Yes, proceed."));
        assert!(router.pending_questions(AgentId(0)).is_empty());

        for i in 0..(MAX_RESOLVED_ANSWERS + 10) {
            let id = router.ask(AgentId(1), AgentId(0), format!("q-{i}"));
            let _ = router.answer(id, &format!("a-{i}"));
        }
        assert!(sync_lock::rw_read(&router.inner).resolved.len() <= MAX_RESOLVED_ANSWERS);
    }
}
