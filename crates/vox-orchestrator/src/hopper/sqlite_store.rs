//! Persistent HopperIntake backed by vox-db `hopper_inbox` (Hp-T5).

use crate::events::{AgentEventKind, EventBus, HopperItemId};
use crate::hopper::store::{AdmittedReplay, HopperError, HopperIntake};
use crate::hopper::types::{
    IntakeItem, IntakeSource, ItemState, PriorityHint, PriorityOverrideRecord, now_micros,
};
use crate::types::{PrioritySource, TaskPriority};
use std::sync::Arc;
use vox_db::HopperInboxRow;

pub struct SqliteHopper {
    db: Arc<vox_db::VoxDb>,
    bus: Arc<EventBus>,
    last_storage_error: std::sync::RwLock<Option<String>>,
}

/// Canonical alias for VoxDB-backed task hopper.
pub type VoxDbHopper = SqliteHopper;

impl SqliteHopper {
    pub fn new(db: Arc<vox_db::VoxDb>) -> Self {
        Self {
            db,
            bus: Arc::new(EventBus::new(16)),
            last_storage_error: std::sync::RwLock::new(None),
        }
    }

    pub fn with_bus(db: Arc<vox_db::VoxDb>, bus: Arc<EventBus>) -> Self {
        Self {
            db,
            bus,
            last_storage_error: std::sync::RwLock::new(None),
        }
    }

    fn record_storage_error(&self, op: &str, err: impl std::fmt::Display) -> HopperError {
        let msg = format!("{op}: {err}");
        tracing::error!(op, error = %err, "sqlite hopper storage error");
        if let Ok(mut guard) = self.last_storage_error.write() {
            *guard = Some(msg.clone());
        }
        HopperError::Storage(msg)
    }

    fn clear_storage_error(&self) {
        if let Ok(mut guard) = self.last_storage_error.write() {
            *guard = None;
        }
    }

    /// Last storage error recorded by a read or write operation, if currently degraded.
    #[must_use]
    pub fn last_storage_error(&self) -> Option<String> {
        self.last_storage_error
            .read()
            .ok()
            .and_then(|guard| guard.clone())
    }

    /// True when the most recent storage operation encountered a DB error.
    #[must_use]
    pub fn is_degraded(&self) -> bool {
        self.last_storage_error().is_some()
    }

    /// Fallible inbox read propagating DB errors as [`HopperError::Storage`].
    pub async fn try_inbox(&self) -> Result<Vec<IntakeItem>, HopperError> {
        match self.db.hopper_inbox_list().await {
            Ok(rows) => {
                self.clear_storage_error();
                Ok(rows.into_iter().map(row_to_item).collect())
            }
            Err(e) => Err(self.record_storage_error("hopper_inbox_list", e)),
        }
    }

    /// Fallible assigned read propagating DB errors as [`HopperError::Storage`].
    pub async fn try_assigned(&self) -> Result<Vec<IntakeItem>, HopperError> {
        match self.db.hopper_assigned_list().await {
            Ok(rows) => {
                self.clear_storage_error();
                Ok(rows.into_iter().map(row_to_item).collect())
            }
            Err(e) => Err(self.record_storage_error("hopper_assigned_list", e)),
        }
    }

    /// Fallible history read propagating DB errors as [`HopperError::Storage`].
    pub async fn try_history(&self) -> Result<Vec<IntakeItem>, HopperError> {
        match self.db.hopper_history_list().await {
            Ok(rows) => {
                self.clear_storage_error();
                Ok(rows.into_iter().map(row_to_item).collect())
            }
            Err(e) => Err(self.record_storage_error("hopper_history_list", e)),
        }
    }

    /// Fallible bounded history read propagating DB errors as [`HopperError::Storage`].
    #[inline(never)]
    pub async fn try_history_recent(&self, limit: u32) -> Result<Vec<IntakeItem>, HopperError> {
        match self.db.hopper_history_list_recent(limit).await {
            Ok(rows) => {
                self.clear_storage_error();
                Ok(rows.into_iter().map(row_to_item).collect())
            }
            Err(e) => Err(self.record_storage_error("hopper_history_list_recent", e)),
        }
    }

    /// Most-recent `limit` terminal items, newest first (bounded history read).
    #[inline(never)]
    pub async fn history_recent(&self, limit: u32) -> Vec<IntakeItem> {
        self.try_history_recent(limit).await.unwrap_or_default()
    }

    /// Fallible bounded terminal read propagating DB errors as [`HopperError::Storage`].
    #[inline(never)]
    pub async fn try_history_recent_terminal(
        &self,
        limit: u32,
    ) -> Result<Vec<IntakeItem>, HopperError> {
        match self.db.hopper_history_list_recent_terminal(limit).await {
            Ok(rows) => {
                self.clear_storage_error();
                Ok(rows.into_iter().map(row_to_item).collect())
            }
            Err(e) => Err(self.record_storage_error("hopper_history_list_recent_terminal", e)),
        }
    }

    /// Most-recent `limit` `"done"` or `"cancelled"` items, newest first.
    #[inline(never)]
    pub async fn history_recent_terminal(&self, limit: u32) -> Vec<IntakeItem> {
        self.try_history_recent_terminal(limit)
            .await
            .unwrap_or_default()
    }

    /// Fallible mesh-replication admission that propagates DB errors via [`HopperError::Storage`].
    pub async fn try_replay_admitted(&self, op: AdmittedReplay) -> Result<IntakeItem, HopperError> {
        if let Some(item) = self
            .try_inbox()
            .await?
            .into_iter()
            .chain(self.try_assigned().await?)
            .chain(self.try_history().await?)
            .find(|i| i.item_id == op.item_id)
        {
            return Ok(item);
        }

        let item = IntakeItem::from_replay(
            op.item_id,
            op.classified_priority,
            op.submitted_at_micros,
            op.task_kind,
            op.origin_node_id,
        );

        let affinity_json = serde_json::to_string(&item.affinity_hints).unwrap();
        let source_json = serde_json::to_string(&item.source).unwrap();
        let state_json = serde_json::to_string(&item.state).unwrap();
        let priority_int = item.classified_priority as i64;
        let submitted_at_int = i64::try_from(item.submitted_at).unwrap_or(i64::MAX);

        if let Err(e) = self
            .db
            .hopper_submit(
                &item.item_id.0,
                &item.intent,
                &affinity_json,
                priority_int,
                &source_json,
                item.session_id.as_deref(),
                item.resource_id.as_deref(),
                &state_json,
                submitted_at_int,
            )
            .await
        {
            return Err(self.record_storage_error("replay_admitted", e));
        }
        self.clear_storage_error();
        Ok(item)
    }

    async fn load_item(&self, item_id: &HopperItemId) -> Result<IntakeItem, HopperError> {
        match self.db.hopper_get_by_id(&item_id.0).await {
            Ok(Some(row)) => Ok(row_to_item(row)),
            Ok(None) => Err(HopperError::NotFound(item_id.0.clone())),
            Err(e) => {
                tracing::error!("Failed to load hopper item {}: {:?}", item_id.0, e);
                Err(HopperError::Storage(e.to_string()))
            }
        }
    }

    /// Rename a non-terminal hopper item's intent text.
    pub async fn rename(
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
        let mut item = self.load_item(item_id).await?;
        if matches!(
            item.state,
            ItemState::Done | ItemState::Overridden | ItemState::Cancelled
        ) {
            return Err(HopperError::Terminal);
        }
        if let Err(e) = self.db.hopper_update_intent(&item_id.0, &trimmed).await {
            tracing::error!("Failed to update intent in sqlite hopper: {:?}", e);
            return Err(HopperError::Storage(e.to_string()));
        }
        item.intent = trimmed;
        Ok(item)
    }

    /// Update the target `repository_id` of a non-terminal hopper item.
    pub async fn set_repository(
        &self,
        item_id: &HopperItemId,
        repository_id: Option<String>,
    ) -> Result<IntakeItem, HopperError> {
        let mut item = self.load_item(item_id).await?;
        if matches!(
            item.state,
            ItemState::Done | ItemState::Overridden | ItemState::Cancelled
        ) {
            return Err(HopperError::Terminal);
        }
        let normalized = repository_id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if let Err(e) = self
            .db
            .hopper_update_repository(&item_id.0, normalized.as_deref())
            .await
        {
            tracing::error!("Failed to update repository_id in sqlite hopper: {:?}", e);
            return Err(HopperError::Storage(e.to_string()));
        }
        item.repository_id = normalized;
        Ok(item)
    }

    /// Link (or clear) the real orchestrator `orch_task_id` on a hopper item.
    pub async fn set_orch_task_id(
        &self,
        item_id: &HopperItemId,
        orch_task_id: Option<u64>,
    ) -> Result<IntakeItem, HopperError> {
        let mut item = self.load_item(item_id).await?;
        if let Err(e) = self
            .db
            .hopper_set_orch_task_id(&item_id.0, orch_task_id)
            .await
        {
            tracing::error!("Failed to update orch_task_id in sqlite hopper: {:?}", e);
            return Err(HopperError::Storage(e.to_string()));
        }
        item.orch_task_id = orch_task_id;
        Ok(item)
    }

    /// Reopen a `Done` or `Cancelled` item back to `Inbox` in place.
    /// Returns `Ok(item)` idempotently when already `Inbox` or `Assigned`;
    /// refuses `Overridden` with [`HopperError::Terminal`].
    pub async fn reopen(&self, item_id: &HopperItemId) -> Result<IntakeItem, HopperError> {
        let mut item = self.load_item(item_id).await?;
        match item.state {
            ItemState::Inbox | ItemState::Assigned { .. } => Ok(item),
            ItemState::Overridden => Err(HopperError::Terminal),
            ItemState::Done | ItemState::Cancelled => {
                if let Err(e) = self.db.hopper_update_state(&item_id.0, "\"inbox\"").await {
                    tracing::error!("Failed to reopen item in sqlite hopper: {:?}", e);
                    return Err(HopperError::Storage(e.to_string()));
                }
                item.state = ItemState::Inbox;
                Ok(item)
            }
        }
    }
}

#[inline(never)]
fn row_to_item(row: HopperInboxRow) -> IntakeItem {
    let item_id = HopperItemId(row.item_id);
    let intent = row.intent;
    let affinity_hints = serde_json::from_str(&row.affinity_json).unwrap_or_default();
    let priority_hint = PriorityHint::Unspecified;
    let source = serde_json::from_str(&row.source).unwrap_or(IntakeSource::Developer);
    let session_id = row.session_id;
    let classified_priority = TaskPriority::from_u8(u8::try_from(row.priority).unwrap_or(1));
    let state = serde_json::from_str(&row.state).unwrap_or(ItemState::Inbox);

    let priority_source = if state == ItemState::Overridden {
        PrioritySource::Developer
    } else {
        PrioritySource::Orchestrator
    };

    IntakeItem {
        item_id,
        intent,
        affinity_hints,
        priority_hint,
        source,
        session_id,
        resource_id: row.resource_id,
        project_id: row.project_id,
        repository_id: row.repository_id,
        orch_task_id: row.orch_task_id,
        classified_priority,
        priority_source,
        confidence: 0.85,
        privacy_class: "local-only".into(),
        state,
        submitted_at: u64::try_from(row.submitted_at).unwrap_or(0),
        override_history: vec![],
    }
}

#[async_trait::async_trait]
impl HopperIntake for SqliteHopper {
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

        let affinity_json = serde_json::to_string(&item.affinity_hints).unwrap();
        let source_json = serde_json::to_string(&item.source).unwrap();
        let state_json = serde_json::to_string(&item.state).unwrap();
        let priority_int = item.classified_priority as i64;
        let submitted_at_int = i64::try_from(item.submitted_at).unwrap_or(i64::MAX);

        match self
            .db
            .hopper_submit_scoped(
                &item.item_id.0,
                &item.intent,
                &affinity_json,
                priority_int,
                &source_json,
                item.session_id.as_deref(),
                item.resource_id.as_deref(),
                &state_json,
                submitted_at_int,
                item.project_id.as_deref(),
                item.repository_id.as_deref(),
                item.orch_task_id,
            )
            .await
        {
            Ok(()) => {
                self.clear_storage_error();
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
            }
            Err(e) => {
                let _ = self.record_storage_error("submit_with_scope", e);
                tracing::error!(
                    item_id = %item.item_id.0,
                    "Failed to submit item to sqlite hopper; suppressing HopperItemAdmitted"
                );
            }
        }

        item
    }

    async fn inbox(&self) -> Vec<IntakeItem> {
        self.try_inbox().await.unwrap_or_default()
    }

    async fn assigned(&self) -> Vec<IntakeItem> {
        self.try_assigned().await.unwrap_or_default()
    }

    async fn history(&self) -> Vec<IntakeItem> {
        self.try_history().await.unwrap_or_default()
    }

    async fn history_recent_terminal(&self, limit: u32) -> Vec<IntakeItem> {
        SqliteHopper::history_recent_terminal(self, limit).await
    }

    async fn rename(
        &self,
        item_id: &HopperItemId,
        new_intent: String,
    ) -> Result<IntakeItem, HopperError> {
        SqliteHopper::rename(self, item_id, new_intent).await
    }

    async fn set_repository(
        &self,
        item_id: &HopperItemId,
        repository_id: Option<String>,
    ) -> Result<IntakeItem, HopperError> {
        SqliteHopper::set_repository(self, item_id, repository_id).await
    }

    async fn set_orch_task_id(
        &self,
        item_id: &HopperItemId,
        orch_task_id: Option<u64>,
    ) -> Result<IntakeItem, HopperError> {
        SqliteHopper::set_orch_task_id(self, item_id, orch_task_id).await
    }

    async fn reopen(&self, item_id: &HopperItemId) -> Result<IntakeItem, HopperError> {
        SqliteHopper::reopen(self, item_id).await
    }

    async fn reprioritize(
        &self,
        item_id: &HopperItemId,
        new_priority: TaskPriority,
        cap: crate::hopper::capability::DeveloperOverride,
    ) -> Result<IntakeItem, HopperError> {
        let mut item = self.load_item(item_id).await?;

        if matches!(
            item.state,
            ItemState::Done | ItemState::Overridden | ItemState::Cancelled
        ) {
            return Err(HopperError::Terminal);
        }

        let old_priority = item.classified_priority;
        item.classified_priority = new_priority;
        item.priority_source = PrioritySource::Developer;
        item.override_history.push(PriorityOverrideRecord {
            ts_micros: now_micros(),
            actor: cap.actor.clone(),
            original_priority: old_priority,
            new_priority,
            reason: cap.reason.clone(),
            audit_id: cap.audit_id.clone(),
        });

        // Save new priority before broadcasting the override event.
        if let Err(e) = self
            .db
            .hopper_update_priority(&item_id.0, new_priority as i64)
            .await
        {
            tracing::error!("Failed to update priority in sqlite hopper: {:?}", e);
            return Err(HopperError::Storage(e.to_string()));
        }

        self.bus.emit(AgentEventKind::HopperItemOverridden {
            item_id: item_id.clone(),
            original_priority: old_priority,
            developer_priority: new_priority,
            delta_seconds_since_admit: (now_micros().saturating_sub(item.submitted_at)) / 1_000_000,
        });

        Ok(item)
    }

    async fn assign(
        &self,
        item_id: &HopperItemId,
        agent_id: String,
    ) -> Result<IntakeItem, HopperError> {
        let mut item = self.load_item(item_id).await?;
        if !matches!(item.state, ItemState::Inbox) {
            return Err(HopperError::NotFound(item_id.0.clone()));
        }

        item.state = ItemState::Assigned {
            agent_id: agent_id.clone(),
        };
        let state_json = serde_json::to_string(&item.state).unwrap();

        if let Err(e) = self.db.hopper_update_state(&item_id.0, &state_json).await {
            tracing::error!("Failed to update state in sqlite hopper: {:?}", e);
            return Err(HopperError::Storage(e.to_string()));
        }

        Ok(item)
    }

    async fn complete(&self, item_id: &HopperItemId) -> Result<IntakeItem, HopperError> {
        let mut item = self.load_item(item_id).await?;

        if matches!(
            item.state,
            ItemState::Done | ItemState::Overridden | ItemState::Cancelled
        ) {
            return Err(HopperError::Terminal);
        }

        item.state = ItemState::Done;
        let state_json = serde_json::to_string(&item.state).unwrap();

        if let Err(e) = self.db.hopper_update_state(&item_id.0, &state_json).await {
            tracing::error!("Failed to update state in sqlite hopper: {:?}", e);
            return Err(HopperError::Storage(e.to_string()));
        }

        Ok(item)
    }

    async fn cancel(&self, item_id: &HopperItemId) -> Result<IntakeItem, HopperError> {
        let mut item = self.load_item(item_id).await?;

        if matches!(
            item.state,
            ItemState::Done | ItemState::Overridden | ItemState::Cancelled
        ) {
            return Err(HopperError::Terminal);
        }

        item.state = ItemState::Cancelled;
        let state_json = serde_json::to_string(&item.state).unwrap();

        if let Err(e) = self.db.hopper_update_state(&item_id.0, &state_json).await {
            tracing::error!("Failed to update state in sqlite hopper: {:?}", e);
            return Err(HopperError::Storage(e.to_string()));
        }

        self.bus.emit(AgentEventKind::HopperItemCancelled {
            item_id: item_id.clone(),
        });

        Ok(item)
    }

    async fn replay_admitted(&self, op: AdmittedReplay) -> IntakeItem {
        let fallback = IntakeItem::from_replay(
            op.item_id.clone(),
            op.classified_priority,
            op.submitted_at_micros,
            op.task_kind.clone(),
            op.origin_node_id.clone(),
        );
        match self.try_replay_admitted(op).await {
            Ok(item) => item,
            Err(e) => {
                tracing::error!(
                    item_id = %fallback.item_id.0,
                    error = %e,
                    "replay_admitted failed; hopper marked degraded"
                );
                fallback
            }
        }
    }

    async fn replay_overridden(
        &self,
        item_id: &HopperItemId,
        new_priority: TaskPriority,
        override_at_unix_ms: u64,
        override_by_node_id: String,
    ) -> Result<IntakeItem, HopperError> {
        let item = self
            .try_inbox()
            .await?
            .into_iter()
            .chain(self.try_assigned().await?)
            .find(|i| &i.item_id == item_id);

        let mut item = match item {
            Some(i) => i,
            None => return Err(HopperError::NotFound(item_id.0.clone())),
        };

        if matches!(
            item.state,
            ItemState::Done | ItemState::Overridden | ItemState::Cancelled
        ) {
            return Err(HopperError::Terminal);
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

        // Save new priority and fail closed on DB write errors.
        if let Err(e) = self
            .db
            .hopper_update_priority(&item_id.0, new_priority as i64)
            .await
        {
            return Err(self.record_storage_error("replay_overridden", e));
        }
        self.clear_storage_error();
        Ok(item)
    }

    async fn replay_transitioned(
        &self,
        item_id: &HopperItemId,
        new_state: ItemState,
    ) -> Result<IntakeItem, HopperError> {
        let item = self
            .try_inbox()
            .await?
            .into_iter()
            .chain(self.try_assigned().await?)
            .chain(self.try_history().await?)
            .find(|i| &i.item_id == item_id);

        let mut item = match item {
            Some(i) => i,
            None => return Err(HopperError::NotFound(item_id.0.clone())),
        };

        item.state = new_state;
        let state_json = serde_json::to_string(&item.state).unwrap();

        if let Err(e) = self.db.hopper_update_state(&item_id.0, &state_json).await {
            return Err(self.record_storage_error("replay_transitioned", e));
        }
        self.clear_storage_error();
        Ok(item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hopper::store::HopperIntake;
    use crate::hopper::types::{IntakeSource, PriorityHint};

    #[tokio::test]
    async fn submit_then_reload_preserves_inbox() {
        let db = Arc::new(
            vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
                .await
                .expect("db"),
        );
        let hopper = SqliteHopper::new(db.clone());
        hopper
            .submit(
                "persist me".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Developer,
                None,
            )
            .await;
        // Drop and rebuild over the same DB to simulate a restart.
        let reloaded = SqliteHopper::new(db);
        let inbox = reloaded.inbox().await;
        assert_eq!(inbox.len(), 1);
        assert_eq!(inbox[0].intent, "persist me");
    }

    #[tokio::test]
    async fn submit_with_resource_survives_a_reload() {
        let db = Arc::new(
            vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
                .await
                .expect("db"),
        );
        let hopper = SqliteHopper::new(db.clone());
        let item = hopper
            .submit_with_resource(
                "persist me with resource".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Developer,
                Some("chat-s1".into()),
                Some("db://orders/1".into()),
            )
            .await;
        assert_eq!(item.resource_id.as_deref(), Some("db://orders/1"));
        assert_eq!(item.session_id.as_deref(), Some("chat-s1"));

        // Drop and rebuild over the same DB to simulate a restart.
        let reloaded = SqliteHopper::new(db);
        let inbox = reloaded.inbox().await;
        assert_eq!(inbox.len(), 1);
        assert_eq!(inbox[0].intent, "persist me with resource");
        assert_eq!(inbox[0].resource_id.as_deref(), Some("db://orders/1"));
        assert_eq!(inbox[0].session_id.as_deref(), Some("chat-s1"));
    }

    #[tokio::test]
    async fn complete_marks_inbox_item_done_and_history_lists_it() {
        let db = Arc::new(
            vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
                .await
                .expect("db"),
        );
        let hopper = SqliteHopper::new(db);
        let item = hopper
            .submit(
                "todo done directly from inbox".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Developer,
                None,
            )
            .await;
        let done = hopper
            .complete(&item.item_id)
            .await
            .expect("inbox item completable");
        assert_eq!(done.state, ItemState::Done);
        assert!(hopper.inbox().await.is_empty());
        assert!(
            hopper
                .history()
                .await
                .iter()
                .any(|i| i.item_id == item.item_id)
        );
    }

    #[tokio::test]
    async fn history_recent_is_bounded_and_newest_first() {
        let db = Arc::new(
            vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
                .await
                .expect("db"),
        );
        let hopper = SqliteHopper::new(db);
        for intent in ["first", "second", "third"] {
            let item = hopper
                .submit(
                    intent.into(),
                    vec![],
                    PriorityHint::Normal,
                    IntakeSource::Developer,
                    None,
                )
                .await;
            hopper.complete(&item.item_id).await.expect("completable");
        }
        let recent = hopper.history_recent(2).await;
        assert_eq!(recent.len(), 2, "limit must bound the read");
        // ORDER BY submitted_at DESC ⇒ newest first; "first" (oldest) is cut.
        assert!(recent.iter().all(|i| i.intent != "first"));
    }

    #[tokio::test]
    async fn history_recent_does_not_let_cancellations_starve_done_items() {
        // Regression: history_recent's LIMIT must be scoped to `done` alone.
        // If cancelled/overridden rows shared the same LIMIT budget, a burst
        // of cancellations newer than a completion could push that
        // completed item out of the window entirely, even though it's the
        // only thing hopper_list's Done view actually wants to show.
        let db = Arc::new(
            vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
                .await
                .expect("db"),
        );
        let hopper = SqliteHopper::new(db);

        let completed = hopper
            .submit(
                "the one completed item".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Developer,
                None,
            )
            .await;
        hopper
            .complete(&completed.item_id)
            .await
            .expect("completable");

        // A burst of more-recent cancellations that would previously have
        // consumed the shared LIMIT budget ahead of the completion above.
        for intent in ["cancelled-1", "cancelled-2", "cancelled-3"] {
            let item = hopper
                .submit(
                    intent.into(),
                    vec![],
                    PriorityHint::Normal,
                    IntakeSource::Developer,
                    None,
                )
                .await;
            hopper.cancel(&item.item_id).await.expect("cancellable");
        }

        let recent = hopper.history_recent(1).await;
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].intent, "the one completed item");
    }

    #[tokio::test]
    async fn history_recent_terminal_includes_done_and_cancelled_only() {
        let db = Arc::new(
            vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
                .await
                .expect("db"),
        );
        let hopper = SqliteHopper::new(db.clone());
        let done_item = hopper
            .submit(
                "done item".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Developer,
                None,
            )
            .await;
        hopper.complete(&done_item.item_id).await.expect("complete");
        let cancelled_item = hopper
            .submit(
                "cancelled item".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Developer,
                None,
            )
            .await;
        hopper
            .cancel(&cancelled_item.item_id)
            .await
            .expect("cancel");
        db.hopper_submit(
            "ov-1",
            "overridden",
            "[]",
            1,
            "\"developer\"",
            None,
            None,
            "\"overridden\"",
            i64::MAX,
        )
        .await
        .expect("submit overridden");

        let recent = hopper.history_recent_terminal(10).await;
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].intent, "cancelled item");
        assert_eq!(recent[1].intent, "done item");
    }

    #[tokio::test]
    async fn rename_validates_intent_and_refuses_terminal_items() {
        let db = Arc::new(
            vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
                .await
                .expect("db"),
        );
        let hopper = SqliteHopper::new(db);
        let item = hopper
            .submit(
                "original".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Developer,
                None,
            )
            .await;
        assert!(hopper.rename(&item.item_id, "   ".into()).await.is_err());
        let renamed = hopper
            .rename(&item.item_id, "  updated intent  ".into())
            .await
            .expect("rename");
        assert_eq!(renamed.intent, "updated intent");
        assert_eq!(hopper.inbox().await[0].intent, "updated intent");

        hopper.complete(&item.item_id).await.expect("complete");
        assert!(matches!(
            hopper.rename(&item.item_id, "nope".into()).await,
            Err(HopperError::Terminal)
        ));
    }

    #[tokio::test]
    async fn reopen_transitions_done_and_cancelled_and_refuses_overridden() {
        let db = Arc::new(
            vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
                .await
                .expect("db"),
        );
        let hopper = SqliteHopper::new(db.clone());
        let done_item = hopper
            .submit(
                "was done".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Developer,
                None,
            )
            .await;
        // Idempotent when already Inbox.
        assert_eq!(
            hopper.reopen(&done_item.item_id).await.unwrap().state,
            ItemState::Inbox
        );
        hopper.complete(&done_item.item_id).await.unwrap();
        assert_eq!(
            hopper.reopen(&done_item.item_id).await.unwrap().state,
            ItemState::Inbox
        );
        assert_eq!(hopper.inbox().await.len(), 1);

        let cancelled_item = hopper
            .submit(
                "was cancelled".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Developer,
                None,
            )
            .await;
        hopper.cancel(&cancelled_item.item_id).await.unwrap();
        assert_eq!(
            hopper.reopen(&cancelled_item.item_id).await.unwrap().state,
            ItemState::Inbox
        );

        let assigned_item = hopper
            .submit(
                "was assigned".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Developer,
                None,
            )
            .await;
        hopper
            .assign(&assigned_item.item_id, "agent-1".into())
            .await
            .unwrap();
        assert!(matches!(
            hopper.reopen(&assigned_item.item_id).await.unwrap().state,
            ItemState::Assigned { ref agent_id } if agent_id == "agent-1"
        ));

        db.hopper_submit(
            "ov-2",
            "overridden",
            "[]",
            1,
            "\"developer\"",
            None,
            None,
            "\"overridden\"",
            100,
        )
        .await
        .unwrap();
        assert!(matches!(
            hopper.reopen(&HopperItemId("ov-2".into())).await,
            Err(HopperError::Terminal)
        ));
        assert!(matches!(
            hopper.reopen(&HopperItemId("missing".into())).await,
            Err(HopperError::NotFound(_))
        ));
    }

    #[tokio::test]
    async fn mutations_propagate_storage_errors_instead_of_not_found() {
        let db = Arc::new(
            vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
                .await
                .expect("db"),
        );
        let hopper = SqliteHopper::new(db.clone());
        let id = HopperItemId("item-1".into());
        db.connection()
            .execute_batch("DROP TABLE hopper_inbox")
            .await
            .expect("drop hopper_inbox");

        let cap = crate::hopper::capability::DeveloperOverrideMint::new().mint(
            "tester",
            "db failure check",
            "audit-storage",
        );
        assert!(matches!(
            hopper.reprioritize(&id, TaskPriority::Urgent, cap).await,
            Err(HopperError::Storage(_))
        ));
        assert!(matches!(
            hopper.assign(&id, "agent-1".into()).await,
            Err(HopperError::Storage(_))
        ));
        assert!(matches!(
            hopper.complete(&id).await,
            Err(HopperError::Storage(_))
        ));
        assert!(matches!(
            hopper.cancel(&id).await,
            Err(HopperError::Storage(_))
        ));
        assert!(matches!(
            hopper.rename(&id, "new intent".into()).await,
            Err(HopperError::Storage(_))
        ));
        assert!(matches!(
            hopper.reopen(&id).await,
            Err(HopperError::Storage(_))
        ));
    }

    #[tokio::test]
    async fn terminal_items_return_terminal_error_on_reprioritize_complete_and_cancel() {
        let db = Arc::new(
            vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
                .await
                .expect("db"),
        );
        let hopper = SqliteHopper::new(db);
        let item = hopper
            .submit(
                "done once".into(),
                vec![],
                PriorityHint::Normal,
                IntakeSource::Developer,
                None,
            )
            .await;
        hopper.complete(&item.item_id).await.unwrap();
        let cap = crate::hopper::capability::DeveloperOverrideMint::new().mint(
            "tester",
            "retry",
            "audit-terminal",
        );
        assert!(matches!(
            hopper
                .reprioritize(&item.item_id, TaskPriority::Urgent, cap)
                .await,
            Err(HopperError::Terminal)
        ));
        assert!(matches!(
            hopper.complete(&item.item_id).await,
            Err(HopperError::Terminal)
        ));
        assert!(matches!(
            hopper.cancel(&item.item_id).await,
            Err(HopperError::Terminal)
        ));
    }

    #[tokio::test]
    async fn migrate_adds_scope_columns_on_reopen_of_legacy_hopper_inbox() {
        let dir = tempfile::tempdir().expect("tempdir");
        let db_path = dir.path().join("legacy.db").display().to_string();

        // Create initial DB, then replace hopper_inbox with legacy shape lacking scope/task columns.
        {
            let db = vox_db::VoxDb::connect(vox_db::DbConfig::Local {
                path: db_path.clone(),
            })
            .await
            .expect("initial open");
            let conn = db.connection();
            conn.execute_batch("DROP TABLE hopper_inbox;")
                .await
                .expect("drop hopper_inbox");
            conn.execute_batch(
                "CREATE TABLE hopper_inbox (
                    item_id TEXT PRIMARY KEY,
                    intent TEXT NOT NULL,
                    affinity_json TEXT NOT NULL,
                    priority INTEGER NOT NULL,
                    source TEXT NOT NULL,
                    session_id TEXT,
                    resource_id TEXT,
                    state TEXT NOT NULL,
                    submitted_at INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_hopper_inbox_state ON hopper_inbox(state);",
            )
            .await
            .expect("recreate legacy hopper_inbox");
            conn.execute_batch("DELETE FROM schema_version;")
                .await
                .expect("clear schema_version");
        }

        // Reopen twice to verify idempotent migration adds all 3 columns.
        for _ in 0..2 {
            let db = vox_db::VoxDb::connect(vox_db::DbConfig::Local {
                path: db_path.clone(),
            })
            .await
            .expect("reopen migrated db");
            let conn = db.connection();
            let mut cols = conn
                .query("PRAGMA table_info(hopper_inbox)", ())
                .await
                .expect("pragma table_info");
            let mut names = Vec::new();
            while let Some(row) = cols.next().await.expect("next") {
                names.push(row.get::<String>(1).expect("col name"));
            }
            for col in ["project_id", "repository_id", "orch_task_id"] {
                assert!(
                    names.iter().any(|n| n == col),
                    "expected migrated column {col} in {names:?}"
                );
            }
        }
    }

    #[tokio::test]
    async fn submit_with_scope_roundtrips_project_and_repo_on_reopen() {
        let dir = tempfile::tempdir().expect("tempdir");
        let db_path = dir.path().join("scoped.db").display().to_string();
        let item_id = {
            let db = std::sync::Arc::new(
                vox_db::VoxDb::connect(vox_db::DbConfig::Local {
                    path: db_path.clone(),
                })
                .await
                .expect("open db"),
            );
            let bus = std::sync::Arc::new(crate::events::EventBus::new(16));
            let hopper = SqliteHopper::with_bus(db, bus);
            let item = hopper
                .submit_with_scope(
                    "scoped task".into(),
                    vec![],
                    PriorityHint::Urgent,
                    IntakeSource::Developer,
                    Some("sess-scope".into()),
                    None,
                    Some("proj-1".into()),
                    Some("repo-2".into()),
                )
                .await;
            item.item_id
        };

        let db = std::sync::Arc::new(
            vox_db::VoxDb::connect(vox_db::DbConfig::Local { path: db_path })
                .await
                .expect("reopen db"),
        );
        let bus = std::sync::Arc::new(crate::events::EventBus::new(16));
        let hopper = SqliteHopper::with_bus(db, bus);
        let loaded = hopper
            .inbox()
            .await
            .into_iter()
            .find(|i| i.item_id == item_id)
            .expect("reloaded item");
        assert_eq!(loaded.project_id.as_deref(), Some("proj-1"));
        assert_eq!(loaded.repository_id.as_deref(), Some("repo-2"));
        assert_eq!(loaded.session_id.as_deref(), Some("sess-scope"));

        let updated = hopper
            .set_repository(&item_id, Some("  repo-3  ".into()))
            .await
            .expect("set repository");
        assert_eq!(updated.repository_id.as_deref(), Some("repo-3"));
        let reloaded_updated = hopper
            .inbox()
            .await
            .into_iter()
            .find(|i| i.item_id == item_id)
            .expect("reloaded updated item");
        assert_eq!(reloaded_updated.repository_id.as_deref(), Some("repo-3"));

        let cleared = hopper
            .set_repository(&item_id, None)
            .await
            .expect("clear repository");
        assert_eq!(cleared.repository_id, None);
        let reloaded_cleared = hopper
            .inbox()
            .await
            .into_iter()
            .find(|i| i.item_id == item_id)
            .expect("reloaded cleared item");
        assert_eq!(reloaded_cleared.repository_id, None);
    }

    #[tokio::test]
    async fn read_and_replay_methods_propagate_storage_errors_and_mark_degraded() {
        let db = Arc::new(
            vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
                .await
                .expect("db"),
        );
        let hopper = SqliteHopper::new(db.clone());
        assert!(!hopper.is_degraded());
        assert!(hopper.last_storage_error().is_none());

        db.connection()
            .execute_batch("DROP TABLE hopper_inbox")
            .await
            .expect("drop hopper_inbox");

        assert!(matches!(
            hopper.try_inbox().await,
            Err(HopperError::Storage(_))
        ));
        assert!(hopper.is_degraded());
        assert!(hopper.last_storage_error().is_some());

        assert!(matches!(
            hopper.try_assigned().await,
            Err(HopperError::Storage(_))
        ));
        assert!(matches!(
            hopper.try_history().await,
            Err(HopperError::Storage(_))
        ));
        assert!(matches!(
            hopper.try_history_recent(5).await,
            Err(HopperError::Storage(_))
        ));
        assert!(matches!(
            hopper.try_history_recent_terminal(5).await,
            Err(HopperError::Storage(_))
        ));

        let id = HopperItemId("rep-1".into());
        assert!(matches!(
            hopper
                .replay_overridden(&id, TaskPriority::Urgent, 1000, "node-b".into())
                .await,
            Err(HopperError::Storage(_))
        ));
        assert!(matches!(
            hopper.replay_transitioned(&id, ItemState::Done).await,
            Err(HopperError::Storage(_))
        ));

        let replay = AdmittedReplay {
            item_id: id,
            classified_priority: TaskPriority::Normal,
            submitted_at_micros: 1000,
            task_kind: "sync".into(),
            origin_node_id: "node-b".into(),
        };
        assert!(matches!(
            hopper.try_replay_admitted(replay.clone()).await,
            Err(HopperError::Storage(_))
        ));
        let _ = hopper.replay_admitted(replay).await;
        assert!(hopper.is_degraded());
    }
}
