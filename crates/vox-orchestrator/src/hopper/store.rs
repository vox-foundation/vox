//! In-memory hopper store — Option A (Hp-T1).
//!
//! `InMemoryHopper` is the single-machine implementation. It uses a
//! `tokio::sync::RwLock<Vec<IntakeItem>>` so every method is async and the
//! API surface is identical to what Option B (persistent) would expose.
//!
//! Hp-T5 will introduce the vox-db `hopper_inbox` table; at that point the
//! dashboard adapter switches to the persistent impl by swapping the underlying
//! `Arc<dyn HopperIntake>` — the HTTP handlers don't change.

use std::sync::Arc;

use tokio::sync::RwLock;

use crate::events::{AgentEventKind, EventBus, HopperItemId};
use crate::types::{PrioritySource, TaskPriority};

use super::capability::DeveloperOverride;
use super::types::{
    IntakeItem, IntakeSource, ItemState, PriorityHint, PriorityOverrideRecord, now_micros,
};

// ── Errors ────────────────────────────────────────────────────────────────────

#[derive(Debug, thiserror::Error)]
pub enum HopperError {
    #[error("item not found: {0}")]
    NotFound(String),
    #[error("item is in terminal state and cannot be modified")]
    Terminal,
    #[error("storage error: {0}")]
    Storage(String),
}

// ── Mesh replication input ──────────────────────────────────────────────────────

/// A remote `HopperOpSync::ItemAdmitted` decoded into the fields `replay_admitted`
/// needs (B4). Built by `mesh_adapter::apply_op_fragment` after the envelope's
/// signature and the peer's trust tier have been verified.
#[derive(Debug, Clone)]
pub struct AdmittedReplay {
    /// Origin daemon's item id — preserved so both hoppers converge on one id.
    pub item_id: HopperItemId,
    pub classified_priority: TaskPriority,
    /// Admission time in unix micros (origin daemon's clock).
    pub submitted_at_micros: u64,
    pub task_kind: String,
    /// Origin daemon DID/scope-URI (provenance).
    pub origin_node_id: String,
}

// ── HopperIntake trait ────────────────────────────────────────────────────────

/// Public interface shared by the in-memory (Option A) and persistent (Option B)
/// implementations. Dashboard HTTP handlers program against this trait.
#[async_trait::async_trait]
pub trait HopperIntake: Send + Sync {
    /// Support downcasting to concrete hopper implementations.
    fn as_any(&self) -> &dyn std::any::Any;

    /// Submit a new intake item declaring an optional resource requirement (Phase 5 D-08).
    ///
    /// Required trait method: every hopper implementation must implement this.
    async fn submit_with_resource(
        &self,
        intent: String,
        affinity_hints: Vec<String>,
        priority_hint: PriorityHint,
        source: IntakeSource,
        session_id: Option<String>,
        resource_id: Option<String>,
    ) -> IntakeItem;

    /// Submit a new intake item with optional resource and project/repository scope.
    ///
    /// Provided method forwarding to [`HopperIntake::submit_with_resource`] and
    /// attaching `project_id` / `repository_id` when supported.
    #[allow(clippy::too_many_arguments)]
    async fn submit_with_scope(
        &self,
        intent: String,
        affinity_hints: Vec<String>,
        priority_hint: PriorityHint,
        source: IntakeSource,
        session_id: Option<String>,
        resource_id: Option<String>,
        project_id: Option<String>,
        repository_id: Option<String>,
    ) -> IntakeItem {
        let mut item = self
            .submit_with_resource(
                intent,
                affinity_hints,
                priority_hint,
                source,
                session_id,
                resource_id,
            )
            .await;
        item.project_id = project_id;
        item.repository_id = repository_id;
        item
    }

    /// Submit a new intake item without a resource requirement.
    ///
    /// Provided method forwarding to [`HopperIntake::submit_with_resource`] with `resource_id: None`.
    async fn submit(
        &self,
        intent: String,
        affinity_hints: Vec<String>,
        priority_hint: PriorityHint,
        source: IntakeSource,
        session_id: Option<String>,
    ) -> IntakeItem {
        self.submit_with_resource(
            intent,
            affinity_hints,
            priority_hint,
            source,
            session_id,
            None,
        )
        .await
    }

    /// Return all items in Inbox state.
    async fn inbox(&self) -> Vec<IntakeItem>;

    /// Return all items in Assigned state.
    async fn assigned(&self) -> Vec<IntakeItem>;

    /// Return all items in terminal states (Done | Overridden).
    async fn history(&self) -> Vec<IntakeItem>;

    /// Most-recent `limit` terminal (`Done` | `Cancelled`) items, newest first.
    async fn history_recent_terminal(&self, _limit: u32) -> Vec<IntakeItem> {
        vec![]
    }

    /// Rename a non-terminal hopper item's intent text.
    async fn rename(
        &self,
        _item_id: &HopperItemId,
        _new_intent: String,
    ) -> Result<IntakeItem, HopperError> {
        Err(HopperError::Storage(
            "rename unsupported by this hopper backend".to_string(),
        ))
    }

    /// Update the target `repository_id` of a non-terminal hopper item.
    async fn set_repository(
        &self,
        _item_id: &HopperItemId,
        _repository_id: Option<String>,
    ) -> Result<IntakeItem, HopperError> {
        Err(HopperError::Storage(
            "set_repository unsupported by this hopper backend".to_string(),
        ))
    }

    /// Link (or clear) the real orchestrator `orch_task_id` on a hopper item.
    async fn set_orch_task_id(
        &self,
        _item_id: &HopperItemId,
        _orch_task_id: Option<u64>,
    ) -> Result<IntakeItem, HopperError> {
        Err(HopperError::Storage(
            "set_orch_task_id unsupported by this hopper backend".to_string(),
        ))
    }

    /// Reopen a `Done` or `Cancelled` item back to `Inbox` in place.
    async fn reopen(&self, _item_id: &HopperItemId) -> Result<IntakeItem, HopperError> {
        Err(HopperError::Storage(
            "reopen unsupported by this hopper backend".to_string(),
        ))
    }

    /// Override the classified priority.
    ///
    /// Requires a `DeveloperOverride` capability token — the caller must have
    /// minted one via `DeveloperOverrideMint` before calling this method.
    async fn reprioritize(
        &self,
        item_id: &HopperItemId,
        new_priority: TaskPriority,
        cap: DeveloperOverride,
    ) -> Result<IntakeItem, HopperError>;

    /// Mark an item as assigned to an agent.
    async fn assign(
        &self,
        item_id: &HopperItemId,
        agent_id: String,
    ) -> Result<IntakeItem, HopperError>;

    /// Mark an item as done.
    async fn complete(&self, item_id: &HopperItemId) -> Result<IntakeItem, HopperError>;

    /// Cancel an item (terminal). Errors if already terminal.
    async fn cancel(&self, item_id: &HopperItemId) -> Result<IntakeItem, HopperError>;

    /// Idempotently apply a remote admission replicated from a peer daemon (B4).
    ///
    /// Preserves the origin `item_id`; a second apply of the same id is a no-op
    /// and returns the already-present item. Unlike `submit`, this does **not**
    /// emit a local `HopperItemAdmitted` bus event — the admission happened on
    /// the origin daemon, not here.
    async fn replay_admitted(&self, op: AdmittedReplay) -> IntakeItem;

    /// Idempotently apply a remote priority override replicated from a peer daemon (B4).
    async fn replay_overridden(
        &self,
        item_id: &HopperItemId,
        new_priority: TaskPriority,
        override_at_unix_ms: u64,
        override_by_node_id: String,
    ) -> Result<IntakeItem, HopperError>;

    /// Idempotently apply a remote state transition replicated from a peer daemon (B4).
    async fn replay_transitioned(
        &self,
        item_id: &HopperItemId,
        new_state: ItemState,
    ) -> Result<IntakeItem, HopperError>;
}

// ── SwappableHopper ────────────────────────────────────────────────────────────

pub struct SwappableHopper {
    inner: tokio::sync::RwLock<Arc<dyn HopperIntake>>,
}

impl SwappableHopper {
    pub fn new(initial: Arc<dyn HopperIntake>) -> Self {
        Self {
            inner: tokio::sync::RwLock::new(initial),
        }
    }

    pub async fn swap(&self, new_hopper: Arc<dyn HopperIntake>) {
        let mut guard = self.inner.write().await;
        *guard = new_hopper;
    }
}

#[async_trait::async_trait]
impl HopperIntake for SwappableHopper {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    async fn submit_with_resource(
        &self,
        intent: String,
        affinity_hints: Vec<String>,
        priority_hint: PriorityHint,
        source: IntakeSource,
        session_id: Option<String>,
        resource_id: Option<String>,
    ) -> IntakeItem {
        let inner = {
            let guard = self.inner.read().await;
            guard.clone()
        };
        inner
            .submit_with_resource(
                intent,
                affinity_hints,
                priority_hint,
                source,
                session_id,
                resource_id,
            )
            .await
    }

    async fn submit_with_scope(
        &self,
        intent: String,
        affinity_hints: Vec<String>,
        priority_hint: PriorityHint,
        source: IntakeSource,
        session_id: Option<String>,
        resource_id: Option<String>,
        project_id: Option<String>,
        repository_id: Option<String>,
    ) -> IntakeItem {
        let inner = {
            let guard = self.inner.read().await;
            guard.clone()
        };
        inner
            .submit_with_scope(
                intent,
                affinity_hints,
                priority_hint,
                source,
                session_id,
                resource_id,
                project_id,
                repository_id,
            )
            .await
    }

    async fn inbox(&self) -> Vec<IntakeItem> {
        let inner = {
            let guard = self.inner.read().await;
            guard.clone()
        };
        inner.inbox().await
    }

    async fn assigned(&self) -> Vec<IntakeItem> {
        let inner = {
            let guard = self.inner.read().await;
            guard.clone()
        };
        inner.assigned().await
    }

    async fn history(&self) -> Vec<IntakeItem> {
        let inner = {
            let guard = self.inner.read().await;
            guard.clone()
        };
        inner.history().await
    }

    async fn history_recent_terminal(&self, limit: u32) -> Vec<IntakeItem> {
        let inner = {
            let guard = self.inner.read().await;
            guard.clone()
        };
        inner.history_recent_terminal(limit).await
    }

    async fn rename(
        &self,
        item_id: &HopperItemId,
        new_intent: String,
    ) -> Result<IntakeItem, HopperError> {
        let inner = {
            let guard = self.inner.read().await;
            guard.clone()
        };
        inner.rename(item_id, new_intent).await
    }

    async fn set_repository(
        &self,
        item_id: &HopperItemId,
        repository_id: Option<String>,
    ) -> Result<IntakeItem, HopperError> {
        let inner = {
            let guard = self.inner.read().await;
            guard.clone()
        };
        inner.set_repository(item_id, repository_id).await
    }

    async fn set_orch_task_id(
        &self,
        item_id: &HopperItemId,
        orch_task_id: Option<u64>,
    ) -> Result<IntakeItem, HopperError> {
        let inner = {
            let guard = self.inner.read().await;
            guard.clone()
        };
        inner.set_orch_task_id(item_id, orch_task_id).await
    }

    async fn reopen(&self, item_id: &HopperItemId) -> Result<IntakeItem, HopperError> {
        let inner = {
            let guard = self.inner.read().await;
            guard.clone()
        };
        inner.reopen(item_id).await
    }

    async fn reprioritize(
        &self,
        item_id: &HopperItemId,
        new_priority: TaskPriority,
        cap: DeveloperOverride,
    ) -> Result<IntakeItem, HopperError> {
        let inner = {
            let guard = self.inner.read().await;
            guard.clone()
        };
        inner.reprioritize(item_id, new_priority, cap).await
    }

    async fn assign(
        &self,
        item_id: &HopperItemId,
        agent_id: String,
    ) -> Result<IntakeItem, HopperError> {
        let inner = {
            let guard = self.inner.read().await;
            guard.clone()
        };
        inner.assign(item_id, agent_id).await
    }

    async fn complete(&self, item_id: &HopperItemId) -> Result<IntakeItem, HopperError> {
        let inner = {
            let guard = self.inner.read().await;
            guard.clone()
        };
        inner.complete(item_id).await
    }

    async fn cancel(&self, item_id: &HopperItemId) -> Result<IntakeItem, HopperError> {
        let inner = {
            let guard = self.inner.read().await;
            guard.clone()
        };
        inner.cancel(item_id).await
    }

    async fn replay_admitted(&self, op: AdmittedReplay) -> IntakeItem {
        let inner = {
            let guard = self.inner.read().await;
            guard.clone()
        };
        inner.replay_admitted(op).await
    }

    async fn replay_overridden(
        &self,
        item_id: &HopperItemId,
        new_priority: TaskPriority,
        override_at_unix_ms: u64,
        override_by_node_id: String,
    ) -> Result<IntakeItem, HopperError> {
        let inner = {
            let guard = self.inner.read().await;
            guard.clone()
        };
        inner
            .replay_overridden(
                item_id,
                new_priority,
                override_at_unix_ms,
                override_by_node_id,
            )
            .await
    }

    async fn replay_transitioned(
        &self,
        item_id: &HopperItemId,
        new_state: ItemState,
    ) -> Result<IntakeItem, HopperError> {
        let inner = {
            let guard = self.inner.read().await;
            guard.clone()
        };
        inner.replay_transitioned(item_id, new_state).await
    }
}

// ── InMemoryHopper ────────────────────────────────────────────────────────────

pub struct InMemoryHopper {
    items: RwLock<Vec<IntakeItem>>,
    bus: Arc<EventBus>,
}

impl InMemoryHopper {
    pub fn new(bus: Arc<EventBus>) -> Self {
        Self {
            items: RwLock::new(vec![]),
            bus,
        }
    }

    /// Construct without an event bus (useful in unit tests).
    pub fn headless() -> Self {
        Self {
            items: RwLock::new(vec![]),
            bus: Arc::new(EventBus::new(16)),
        }
    }
}

#[async_trait::async_trait]
impl HopperIntake for InMemoryHopper {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    async fn submit_with_resource(
        &self,
        intent: String,
        affinity_hints: Vec<String>,
        priority_hint: PriorityHint,
        source: IntakeSource,
        session_id: Option<String>,
        resource_id: Option<String>,
    ) -> IntakeItem {
        self.submit_with_scope(
            intent,
            affinity_hints,
            priority_hint,
            source,
            session_id,
            resource_id,
            None,
            None,
        )
        .await
    }

    async fn submit_with_scope(
        &self,
        intent: String,
        affinity_hints: Vec<String>,
        priority_hint: PriorityHint,
        source: IntakeSource,
        session_id: Option<String>,
        resource_id: Option<String>,
        project_id: Option<String>,
        repository_id: Option<String>,
    ) -> IntakeItem {
        let mut item = IntakeItem::new(intent, affinity_hints, priority_hint, source, session_id);
        item.resource_id = resource_id;
        item.project_id = project_id;
        item.repository_id = repository_id;

        self.bus.emit(AgentEventKind::HopperItemAdmitted {
            item_id: item.item_id.clone(),
            classified_priority: item.classified_priority,
            classified_affinity: item
                .affinity_hints
                .iter()
                .map(std::path::PathBuf::from)
                .collect(),
            confidence: item.confidence,
            session_id: item.session_id.clone(),
        });

        self.items.write().await.push(item.clone());
        item
    }

    async fn inbox(&self) -> Vec<IntakeItem> {
        self.items
            .read()
            .await
            .iter()
            .filter(|i| matches!(i.state, ItemState::Inbox))
            .cloned()
            .collect()
    }

    async fn assigned(&self) -> Vec<IntakeItem> {
        self.items
            .read()
            .await
            .iter()
            .filter(|i| matches!(i.state, ItemState::Assigned { .. }))
            .cloned()
            .collect()
    }

    async fn history(&self) -> Vec<IntakeItem> {
        self.items
            .read()
            .await
            .iter()
            .filter(|i| {
                matches!(
                    i.state,
                    ItemState::Done | ItemState::Overridden | ItemState::Cancelled
                )
            })
            .cloned()
            .collect()
    }

    async fn history_recent_terminal(&self, limit: u32) -> Vec<IntakeItem> {
        let mut items: Vec<IntakeItem> = self
            .items
            .read()
            .await
            .iter()
            .filter(|i| matches!(i.state, ItemState::Done | ItemState::Cancelled))
            .cloned()
            .collect();
        items.sort_by(|a, b| b.submitted_at.cmp(&a.submitted_at));
        items.truncate(limit as usize);
        items
    }

    async fn rename(
        &self,
        item_id: &HopperItemId,
        new_intent: String,
    ) -> Result<IntakeItem, HopperError> {
        let trimmed = new_intent.trim().to_string();
        if trimmed.is_empty() {
            return Err(HopperError::NotFound(
                "intent must not be empty".to_string(),
            ));
        }
        let mut items = self.items.write().await;
        let item = items
            .iter_mut()
            .find(|i| &i.item_id == item_id)
            .ok_or_else(|| HopperError::NotFound(item_id.0.clone()))?;
        if matches!(
            item.state,
            ItemState::Done | ItemState::Overridden | ItemState::Cancelled
        ) {
            return Err(HopperError::Terminal);
        }
        item.intent = trimmed;
        Ok(item.clone())
    }

    async fn set_repository(
        &self,
        item_id: &HopperItemId,
        repository_id: Option<String>,
    ) -> Result<IntakeItem, HopperError> {
        let mut items = self.items.write().await;
        let item = items
            .iter_mut()
            .find(|i| &i.item_id == item_id)
            .ok_or_else(|| HopperError::NotFound(item_id.0.clone()))?;
        if matches!(
            item.state,
            ItemState::Done | ItemState::Overridden | ItemState::Cancelled
        ) {
            return Err(HopperError::Terminal);
        }
        item.repository_id = repository_id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        Ok(item.clone())
    }

    async fn set_orch_task_id(
        &self,
        item_id: &HopperItemId,
        orch_task_id: Option<u64>,
    ) -> Result<IntakeItem, HopperError> {
        let mut items = self.items.write().await;
        let item = items
            .iter_mut()
            .find(|i| &i.item_id == item_id)
            .ok_or_else(|| HopperError::NotFound(item_id.0.clone()))?;
        item.orch_task_id = orch_task_id;
        Ok(item.clone())
    }

    async fn reopen(&self, item_id: &HopperItemId) -> Result<IntakeItem, HopperError> {
        let mut items = self.items.write().await;
        let item = items
            .iter_mut()
            .find(|i| &i.item_id == item_id)
            .ok_or_else(|| HopperError::NotFound(item_id.0.clone()))?;
        match item.state {
            ItemState::Inbox | ItemState::Assigned { .. } => Ok(item.clone()),
            ItemState::Overridden => Err(HopperError::Terminal),
            ItemState::Done | ItemState::Cancelled => {
                item.state = ItemState::Inbox;
                Ok(item.clone())
            }
        }
    }

    async fn reprioritize(
        &self,
        item_id: &HopperItemId,
        new_priority: TaskPriority,
        cap: DeveloperOverride,
    ) -> Result<IntakeItem, HopperError> {
        let mut items = self.items.write().await;
        let item = items
            .iter_mut()
            .find(|i| &i.item_id == item_id)
            .ok_or_else(|| HopperError::NotFound(item_id.0.clone()))?;

        if matches!(
            item.state,
            ItemState::Done | ItemState::Overridden | ItemState::Cancelled
        ) {
            return Err(HopperError::Terminal);
        }

        let old_priority = item.classified_priority;
        item.classified_priority = new_priority;
        // DeveloperOverride cap was presented — record that this priority is
        // now Developer-sourced. Any subsequent automated policy must not
        // overwrite it without another Developer-level cap (Hp-T3).
        item.priority_source = PrioritySource::Developer;
        item.override_history.push(PriorityOverrideRecord {
            ts_micros: now_micros(),
            actor: cap.actor.clone(),
            original_priority: old_priority,
            new_priority,
            reason: cap.reason.clone(),
            audit_id: cap.audit_id.clone(),
        });

        let out = item.clone();

        self.bus.emit(AgentEventKind::HopperItemOverridden {
            item_id: item_id.clone(),
            original_priority: old_priority,
            developer_priority: new_priority,
            delta_seconds_since_admit: (now_micros().saturating_sub(out.submitted_at)) / 1_000_000,
        });

        Ok(out)
    }

    async fn assign(
        &self,
        item_id: &HopperItemId,
        agent_id: String,
    ) -> Result<IntakeItem, HopperError> {
        let mut items = self.items.write().await;
        let item = items
            .iter_mut()
            .find(|i| &i.item_id == item_id)
            .ok_or_else(|| HopperError::NotFound(item_id.0.clone()))?;
        item.state = ItemState::Assigned { agent_id };
        Ok(item.clone())
    }

    async fn complete(&self, item_id: &HopperItemId) -> Result<IntakeItem, HopperError> {
        let mut items = self.items.write().await;
        let item = items
            .iter_mut()
            .find(|i| &i.item_id == item_id)
            .ok_or_else(|| HopperError::NotFound(item_id.0.clone()))?;
        item.state = ItemState::Done;
        Ok(item.clone())
    }

    async fn cancel(&self, item_id: &HopperItemId) -> Result<IntakeItem, HopperError> {
        let mut items = self.items.write().await;
        let item = items
            .iter_mut()
            .find(|i| &i.item_id == item_id)
            .ok_or_else(|| HopperError::NotFound(item_id.0.clone()))?;

        if matches!(
            item.state,
            ItemState::Done | ItemState::Overridden | ItemState::Cancelled
        ) {
            return Err(HopperError::Terminal);
        }

        item.state = ItemState::Cancelled;
        let out = item.clone();

        self.bus.emit(AgentEventKind::HopperItemCancelled {
            item_id: item_id.clone(),
        });

        Ok(out)
    }

    async fn replay_admitted(&self, op: AdmittedReplay) -> IntakeItem {
        let mut items = self.items.write().await;
        // Idempotent: if we already have this id (re-delivery, or we were the
        // origin and this is a loopback), return the existing item untouched.
        if let Some(existing) = items.iter().find(|i| i.item_id == op.item_id) {
            return existing.clone();
        }
        let item = IntakeItem::from_replay(
            op.item_id,
            op.classified_priority,
            op.submitted_at_micros,
            op.task_kind,
            op.origin_node_id,
        );
        items.push(item.clone());
        item
    }

    async fn replay_overridden(
        &self,
        item_id: &HopperItemId,
        new_priority: TaskPriority,
        override_at_unix_ms: u64,
        override_by_node_id: String,
    ) -> Result<IntakeItem, HopperError> {
        let mut items = self.items.write().await;
        let item = items
            .iter_mut()
            .find(|i| &i.item_id == item_id)
            .ok_or_else(|| HopperError::NotFound(item_id.0.clone()))?;

        if item.classified_priority == new_priority
            && item.priority_source == PrioritySource::Developer
        {
            return Ok(item.clone());
        }

        let old_priority = item.classified_priority;
        item.classified_priority = new_priority;
        item.priority_source = PrioritySource::Developer;
        item.override_history.push(PriorityOverrideRecord {
            ts_micros: override_at_unix_ms * 1_000,
            actor: override_by_node_id,
            original_priority: old_priority,
            new_priority,
            reason: "Mesh replication override".to_string(),
            audit_id: "mesh-sync".to_string(),
        });
        Ok(item.clone())
    }

    async fn replay_transitioned(
        &self,
        item_id: &HopperItemId,
        new_state: ItemState,
    ) -> Result<IntakeItem, HopperError> {
        let mut items = self.items.write().await;
        let item = items
            .iter_mut()
            .find(|i| &i.item_id == item_id)
            .ok_or_else(|| HopperError::NotFound(item_id.0.clone()))?;

        item.state = new_state;
        Ok(item.clone())
    }
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hopper::capability::DeveloperOverrideMint;

    fn mint() -> DeveloperOverrideMint {
        DeveloperOverrideMint::new()
    }

    #[tokio::test]
    async fn submit_lands_in_inbox() {
        let h = InMemoryHopper::headless();
        let item = h
            .submit(
                "fix flaky test".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Developer,
                None,
            )
            .await;
        assert_eq!(item.state, ItemState::Inbox);
        assert_eq!(h.inbox().await.len(), 1);
        assert_eq!(h.history().await.len(), 0);
    }

    #[tokio::test]
    async fn reprioritize_requires_developer_override_cap() {
        let h = InMemoryHopper::headless();
        let item = h
            .submit(
                "urgent fix".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Developer,
                None,
            )
            .await;

        let cap = mint().mint("test-user", "needs to go first", "audit-123");
        let updated = h
            .reprioritize(&item.item_id, TaskPriority::Urgent, cap)
            .await
            .unwrap();
        assert_eq!(updated.classified_priority, TaskPriority::Urgent);
        assert_eq!(updated.override_history.len(), 1);
        assert_eq!(updated.override_history[0].audit_id, "audit-123");
    }

    /// Hp-T3 acceptance: initial intake is `Orchestrator`-sourced; after a
    /// `DeveloperOverride` cap the source flips to `Developer`.
    #[tokio::test]
    async fn priority_source_starts_orchestrator_then_flips_to_developer() {
        let h = InMemoryHopper::headless();
        let item = h
            .submit(
                "some work".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Developer,
                None,
            )
            .await;

        // Fresh item: orchestrator classified it.
        assert_eq!(item.priority_source, PrioritySource::Orchestrator);

        // After a DeveloperOverride, priority_source becomes Developer.
        let cap = mint().mint("alice", "critical path", "audit-999");
        let updated = h
            .reprioritize(&item.item_id, TaskPriority::Urgent, cap)
            .await
            .unwrap();
        assert_eq!(updated.priority_source, PrioritySource::Developer);
    }

    /// Hp-T3 acceptance: `PrioritySource` partial order — `Developer > Orchestrator
    /// > LearningPolicy`.
    #[test]
    fn priority_source_partial_order_holds() {
        assert!(PrioritySource::Developer.dominates(PrioritySource::Orchestrator));
        assert!(PrioritySource::Developer.dominates(PrioritySource::LearningPolicy));
        assert!(PrioritySource::Orchestrator.dominates(PrioritySource::LearningPolicy));
        assert!(!PrioritySource::Orchestrator.dominates(PrioritySource::Developer));
        assert!(!PrioritySource::LearningPolicy.dominates(PrioritySource::Developer));
    }

    #[tokio::test]
    async fn reprioritize_terminal_item_returns_error() {
        let h = InMemoryHopper::headless();
        let item = h
            .submit(
                "old task".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Agent,
                None,
            )
            .await;
        h.complete(&item.item_id).await.unwrap();
        let cap = mint().mint("u", "r", "a");
        let result = h
            .reprioritize(&item.item_id, TaskPriority::Urgent, cap)
            .await;
        assert!(matches!(result, Err(HopperError::Terminal)));
    }

    #[tokio::test]
    async fn assign_and_complete_lifecycle() {
        let h = InMemoryHopper::headless();
        let item = h
            .submit(
                "build widget".into(),
                vec![],
                PriorityHint::Unspecified,
                IntakeSource::Webhook,
                None,
            )
            .await;
        h.assign(&item.item_id, "agent-42".into()).await.unwrap();
        assert_eq!(h.assigned().await.len(), 1);
        assert_eq!(h.inbox().await.len(), 0);

        h.complete(&item.item_id).await.unwrap();
        assert_eq!(h.assigned().await.len(), 0);
        assert_eq!(h.history().await.len(), 1);
    }

    #[tokio::test]
    async fn cancel_moves_item_to_cancelled_terminal() {
        let hopper = InMemoryHopper::headless();
        let item = hopper
            .submit(
                "do thing".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Developer,
                None,
            )
            .await;
        let cancelled = hopper.cancel(&item.item_id).await.expect("cancel ok");
        assert!(matches!(cancelled.state, ItemState::Cancelled));
        // second cancel on a terminal item is an error
        let err = hopper.cancel(&item.item_id).await;
        assert!(err.is_err(), "cancelling a terminal item must error");
    }

    #[tokio::test]
    async fn submit_with_resource_records_the_resource() {
        let h = InMemoryHopper::headless();
        let item = h
            .submit_with_resource(
                "t".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Developer,
                Some("chat-s1".into()),
                Some("db://orders/1".into()),
            )
            .await;
        assert_eq!(item.resource_id.as_deref(), Some("db://orders/1"));
        let inbox = h.inbox().await;
        assert_eq!(inbox.len(), 1);
        assert_eq!(inbox[0].resource_id.as_deref(), Some("db://orders/1"));
    }

    #[tokio::test]
    async fn plain_submit_declares_no_resource() {
        let h = InMemoryHopper::headless();
        let item = h
            .submit(
                "plain".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Developer,
                None,
            )
            .await;
        assert_eq!(item.resource_id, None);
        let inbox = h.inbox().await;
        assert_eq!(inbox.len(), 1);
        assert_eq!(inbox[0].resource_id, None);
    }

    #[tokio::test]
    async fn swappable_hopper_forwards_the_resource() {
        let inner = Arc::new(InMemoryHopper::headless());
        let swappable = SwappableHopper::new(inner.clone());
        let item = swappable
            .submit_with_resource(
                "forwarded".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Developer,
                Some("chat-s1".into()),
                Some("db://orders/1".into()),
            )
            .await;
        assert_eq!(item.resource_id.as_deref(), Some("db://orders/1"));
        let inner_inbox = inner.inbox().await;
        assert_eq!(inner_inbox.len(), 1);
        assert_eq!(inner_inbox[0].resource_id.as_deref(), Some("db://orders/1"));
    }

    #[tokio::test]
    async fn submit_with_scope_persists_project_and_repository_in_memory_and_swappable() {
        let inner = Arc::new(InMemoryHopper::headless());
        let item = inner
            .submit_with_scope(
                "scoped".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Developer,
                Some("chat-s2".into()),
                Some("res-1".into()),
                Some("proj-alpha".into()),
                Some("repo-beta".into()),
            )
            .await;
        assert_eq!(item.project_id.as_deref(), Some("proj-alpha"));
        assert_eq!(item.repository_id.as_deref(), Some("repo-beta"));
        assert_eq!(item.orch_task_id, None);
        let inbox = inner.inbox().await;
        assert_eq!(inbox[0].project_id.as_deref(), Some("proj-alpha"));
        assert_eq!(inbox[0].repository_id.as_deref(), Some("repo-beta"));

        let swappable = SwappableHopper::new(inner.clone());
        let item2 = swappable
            .submit_with_scope(
                "scoped-swappable".into(),
                vec![],
                PriorityHint::Urgent,
                IntakeSource::Developer,
                None,
                None,
                Some("proj-gamma".into()),
                Some("repo-delta".into()),
            )
            .await;
        assert_eq!(item2.project_id.as_deref(), Some("proj-gamma"));
        assert_eq!(item2.repository_id.as_deref(), Some("repo-delta"));
        let inner_inbox = inner.inbox().await;
        assert_eq!(inner_inbox.len(), 2);
        assert_eq!(inner_inbox[1].project_id.as_deref(), Some("proj-gamma"));
        assert_eq!(inner_inbox[1].repository_id.as_deref(), Some("repo-delta"));
    }

    #[tokio::test]
    async fn dispatched_task_carries_the_items_resource_and_session() {
        let bus = Arc::new(crate::events::EventBus::new(16));
        let rx = bus.subscribe();
        let hopper = Arc::new(InMemoryHopper::new(bus.clone()));
        let enqueued = Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = enqueued.clone();

        let handle = tokio::spawn(crate::orchestrator::dispatch::run_dispatcher(
            rx,
            hopper.clone(),
            move |t| {
                sink.lock().unwrap().push(t);
                Some(crate::types::AgentId(1))
            },
            Some(1),
        ));

        hopper
            .submit_with_resource(
                "t".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Developer,
                Some("chat-s1".into()),
                Some("db://orders/1".into()),
            )
            .await;

        handle.await.unwrap();
        let tasks = enqueued.lock().unwrap();
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].resource_id.as_deref(), Some("db://orders/1"));
        assert_eq!(tasks[0].session_id.as_deref(), Some("chat-s1"));
    }
}
