//! Ad-hoc schema extensions (e.g. FTS5 virtual tables) that depend on libSQL compile options
//! and cannot be included in the monolithic baseline DDL safely.

use crate::store::types::StoreError;
use turso::Connection;

pub async fn apply_schema_extensions(conn: &Connection) -> Result<(), StoreError> {
    apply_knowledge_fts_cutover(conn).await?;
    apply_search_document_chunks_fts_cutover(conn).await?;
    apply_scientia_research_fts_cutover(conn).await?;
    apply_kb_heal_proposals_table(conn).await?;

    if let Err(e) = backfill_trust_variance(conn).await {
        tracing::warn!(error = %e, "agent trust variance backfill skipped");
    }

    Ok(())
}

async fn backfill_trust_variance(conn: &Connection) -> Result<(), turso::Error> {
    // A schemaless collection: its table is created on first write, so a new
    // database has nothing to backfill.
    // The lookup must be closed before the write: an UPDATE issued while its
    // cursor is still open reports success and changes nothing.
    let has_table = conn
        .query(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'agent_trust_scores'",
            (),
        )
        .await?
        .next()
        .await?
        .is_some();
    if !has_table {
        return Ok(());
    }
    conn.execute(
        "UPDATE agent_trust_scores SET _data = json_set(_data, '$.variance', 1.0) WHERE json_type(json_extract(_data, '$.variance')) IS NULL;",
        (),
    )
    .await?;
    Ok(())
}

async fn exec_optional_batch(conn: &Connection, sql: &str) {
    if let Err(e) = conn.execute_batch(sql).await {
        tracing::warn!(statement = %sql, error = %e, "schema extension batch skipped");
    }
}

/// Helper to query compile options to see if FTS5 is supported.
async fn has_fts5_support(conn: &Connection) -> Result<bool, StoreError> {
    if let Ok(mut rows) = conn.query("PRAGMA compile_options", ()).await {
        while let Some(row) = rows.next().await? {
            let opt: String = row.get(0).map_err(|e| StoreError::Db(e.to_string()))?;
            if opt.contains("FTS5") || opt == "ENABLE_FTS5" {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

async fn apply_knowledge_fts_cutover(conn: &Connection) -> Result<(), StoreError> {
    if !has_fts5_support(conn).await? {
        return Ok(());
    }

    let batch = r#"
CREATE VIRTUAL TABLE IF NOT EXISTS knowledge_nodes_fts
USING fts5(
    id UNINDEXED,
    label,
    content,
    content='knowledge_nodes',
    content_rowid='rowid'
);
CREATE TRIGGER IF NOT EXISTS knowledge_nodes_fts_ai
AFTER INSERT ON knowledge_nodes BEGIN
    INSERT INTO knowledge_nodes_fts(rowid, id, label, content)
    VALUES (new.rowid, new.id, new.label, COALESCE(new.content, ''));
END;
CREATE TRIGGER IF NOT EXISTS knowledge_nodes_fts_ad
AFTER DELETE ON knowledge_nodes BEGIN
    INSERT INTO knowledge_nodes_fts(knowledge_nodes_fts, rowid, id, label, content)
    VALUES ('delete', old.rowid, old.id, old.label, COALESCE(old.content, ''));
END;
CREATE TRIGGER IF NOT EXISTS knowledge_nodes_fts_au
AFTER UPDATE ON knowledge_nodes BEGIN
    INSERT INTO knowledge_nodes_fts(knowledge_nodes_fts, rowid, id, label, content)
    VALUES ('delete', old.rowid, old.id, old.label, COALESCE(old.content, ''));
    INSERT INTO knowledge_nodes_fts(rowid, id, label, content)
    VALUES (new.rowid, new.id, new.label, COALESCE(new.content, ''));
END;
INSERT INTO knowledge_nodes_fts(rowid, id, label, content)
SELECT rowid, id, label, COALESCE(content, '')
FROM knowledge_nodes
WHERE rowid NOT IN (SELECT rowid FROM knowledge_nodes_fts);
"#;
    exec_optional_batch(conn, batch).await;
    Ok(())
}

/// FTS5 over `search_document_chunks.body_text` for RAG-style chunk retrieval (mirrors knowledge_nodes_fts).
async fn apply_search_document_chunks_fts_cutover(conn: &Connection) -> Result<(), StoreError> {
    if !has_fts5_support(conn).await? {
        return Ok(());
    }

    let batch = r#"
CREATE VIRTUAL TABLE IF NOT EXISTS search_document_chunks_fts
USING fts5(
    body_text,
    content='search_document_chunks',
    content_rowid='rowid'
);
CREATE TRIGGER IF NOT EXISTS search_document_chunks_fts_ai
AFTER INSERT ON search_document_chunks BEGIN
    INSERT INTO search_document_chunks_fts(rowid, body_text)
    VALUES (new.rowid, new.body_text);
END;
CREATE TRIGGER IF NOT EXISTS search_document_chunks_fts_ad
AFTER DELETE ON search_document_chunks BEGIN
    INSERT INTO search_document_chunks_fts(search_document_chunks_fts, rowid, body_text)
    VALUES ('delete', old.rowid, old.body_text);
END;
CREATE TRIGGER IF NOT EXISTS search_document_chunks_fts_au
AFTER UPDATE ON search_document_chunks BEGIN
    INSERT INTO search_document_chunks_fts(search_document_chunks_fts, rowid, body_text)
    VALUES ('delete', old.rowid, old.body_text);
    INSERT INTO search_document_chunks_fts(rowid, body_text)
    VALUES (new.rowid, new.body_text);
END;
INSERT INTO search_document_chunks_fts(rowid, body_text)
SELECT rowid, body_text FROM search_document_chunks
WHERE rowid NOT IN (SELECT rowid FROM search_document_chunks_fts);
"#;
    exec_optional_batch(conn, batch).await;
    Ok(())
}

/// FTS5 over `scientia_research_fts` for historical research artifact full-text search.
pub async fn apply_scientia_research_fts_cutover(conn: &Connection) -> Result<(), StoreError> {
    if !has_fts5_support(conn).await? {
        return Ok(());
    }

    let sql = r#"
CREATE VIRTUAL TABLE IF NOT EXISTS scientia_research_fts USING fts5(
    session_id UNINDEXED,
    query_text,
    report_markdown,
    claims_text,
    tokenize = 'porter unicode61'
);
"#;
    exec_optional_batch(conn, sql).await;
    Ok(())
}

/// Phase 468 (`WIKI-04`): Idempotent `kb_heal_proposals` staging table for verified prose heal diffs.
/// Provisioned as an extension so compiled `baseline_sql()` / `BASELINE_VERSION` remain unchanged.
pub async fn apply_kb_heal_proposals_table(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch(
        r#"
CREATE TABLE IF NOT EXISTS kb_heal_proposals (
    id TEXT PRIMARY KEY,
    repository_id TEXT NOT NULL,
    doc_path TEXT NOT NULL,
    tier INTEGER NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending',
    summary TEXT NOT NULL,
    unified_diff TEXT NOT NULL,
    original_hash TEXT NOT NULL,
    patched_markdown TEXT NOT NULL,
    evidence_citations_json TEXT NOT NULL DEFAULT '[]',
    gate_report_json TEXT NOT NULL DEFAULT '{}',
    model_id TEXT,
    reviewed_by TEXT,
    review_note TEXT,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_kb_heal_proposals_repo_status
    ON kb_heal_proposals(repository_id, status, created_at_ms DESC);
"#,
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::schema::baseline_sql;

    #[test]
    fn test_baseline_contains_extended_columns() {
        let sql = baseline_sql();

        // Assert columns are present in the baseline DDL
        assert!(sql.contains("task_category"));
        assert!(sql.contains("strength_tag"));
        assert!(sql.contains("trace_id"));
        assert!(sql.contains("success"));
        assert!(sql.contains("latency_ms"));
        assert!(sql.contains("input_tokens"));
        assert!(sql.contains("output_tokens"));
        assert!(sql.contains("cost_usd"));
        assert!(sql.contains("context_utilization_pct"));
        assert!(sql.contains("cache_read_tokens"));
        assert!(sql.contains("success_count"));
        assert!(sql.contains("cumulative_cost_usd"));
    }

    #[tokio::test]
    async fn trust_variance_backfill_ignores_a_fresh_db_and_fills_existing_rows() {
        let db = turso::Builder::new_local(":memory:")
            .build()
            .await
            .expect("mem");
        let conn = db.connect().expect("connect");

        // The collection table only exists once something has written to it.
        super::backfill_trust_variance(&conn)
            .await
            .expect("fresh db");

        conn.execute_batch(
            "CREATE TABLE agent_trust_scores (_id INTEGER PRIMARY KEY, _data TEXT NOT NULL);
             INSERT INTO agent_trust_scores (_data) VALUES ('{}');",
        )
        .await
        .expect("seed");
        super::backfill_trust_variance(&conn)
            .await
            .expect("existing table");

        let mut rows = conn
            .query(
                "SELECT json_extract(_data, '$.variance') FROM agent_trust_scores",
                (),
            )
            .await
            .expect("query");
        let row = rows.next().await.expect("step").expect("one row");
        let variance: f64 = row.get(0).expect("variance");
        assert!((variance - 1.0).abs() < f64::EPSILON);
    }
}
