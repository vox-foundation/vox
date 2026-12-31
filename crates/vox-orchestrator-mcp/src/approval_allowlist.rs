//! T0.3 Part B: persisted per-repo "always allow this tool" allowlist.
//!
//! Backed by the existing `vox_db::preferences` facade over the
//! `user_preferences` table (registry `"approval_allowlist"`, key
//! `"{repo_id}.{tool_name}"`) — deliberately NOT a new table/migration, per
//! the T0.3 task scope. Persists across restarts automatically (it's a real
//! DB row) and is scoped per-repository: the same tool allowed in one repo
//! is NOT auto-approved in a different repo, since `repo_id` is part of the
//! preference key.
//!
//! This is tier 3 of the 5-tier precedence order documented in
//! `contracts/orchestration/permission-modes.v2.yaml` — checked by
//! `dispatch.rs`'s gate only after tier 2 (`permission_mode`, see
//! [`crate::permission_modes`]) says "still park" for this call.

const REGISTRY: &str = "approval_allowlist";
const LOCAL_USER: &str = "local_user";

fn norm_project_id(project_id: Option<&str>) -> Option<&str> {
    project_id.map(str::trim).filter(|s| !s.is_empty())
}

fn escape_key_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '%' => out.push_str("%25"),
            ':' => out.push_str("%3A"),
            '.' => out.push_str("%2E"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn scoped_allowlist_key(project_id: Option<&str>, repo_id: &str, tool: &str) -> String {
    let repo_seg = escape_key_segment(repo_id);
    match norm_project_id(project_id) {
        Some(pid) => format!("{}:{repo_seg}.{tool}", escape_key_segment(pid)),
        None => format!("{repo_seg}.{tool}"),
    }
}

fn scoped_prefix(project_id: Option<&str>, repo_id: &str) -> String {
    let repo_seg = escape_key_segment(repo_id);
    match norm_project_id(project_id) {
        Some(pid) => format!("{}:{repo_seg}.", escape_key_segment(pid)),
        None => format!("{repo_seg}."),
    }
}

#[cfg(test)]
fn allowlist_key(repo_id: &str, tool: &str) -> String {
    scoped_allowlist_key(None, repo_id, tool)
}

fn full_pref_key(key: &str) -> String {
    format!("{REGISTRY}.{key}")
}

/// Is `(project_id, repo_id, tool)` on the persisted allowlist? Prefers the live
/// `VoxDb` handle and falls back to `vox_db::preferences` when `None`.
pub async fn is_allowlisted_in_db(
    db: Option<&vox_db::VoxDb>,
    project_id: Option<&str>,
    repo_id: &str,
    tool: &str,
) -> bool {
    let key = scoped_allowlist_key(project_id, repo_id, tool);
    let lookup = match db {
        Some(db) => {
            db.get_user_preference(LOCAL_USER, &full_pref_key(&key))
                .await
        }
        None => vox_db::preferences::get_registry_preference(REGISTRY, &key).await,
    };
    match lookup {
        Ok(Some(value)) => value == "true",
        Ok(None) => false,
        Err(e) => {
            tracing::warn!(
                project_id,
                repo_id,
                tool,
                error = %e,
                "approval_allowlist lookup failed; treating as not-allowlisted (fail safe)"
            );
            false
        }
    }
}

/// Is `(repo_id, tool)` on the persisted allowlist? Best-effort: any DB
/// error (unattached DB, connection failure, ...) is treated as "not
/// allowlisted" — the gate must fail safe to parking for approval, never
/// silently auto-approve because a persistence lookup failed.
pub async fn is_allowlisted(repo_id: &str, tool: &str) -> bool {
    is_allowlisted_in_db(None, None, repo_id, tool).await
}

/// Add `(project_id, repo_id, tool)` to the persisted allowlist using the live
/// `VoxDb` handle when supplied, otherwise falling back to `vox_db::preferences`.
pub async fn add_entry_in_db(
    db: Option<&vox_db::VoxDb>,
    project_id: Option<&str>,
    repo_id: &str,
    tool: &str,
) -> Result<(), vox_db::store::StoreError> {
    let key = scoped_allowlist_key(project_id, repo_id, tool);
    match db {
        Some(db) => {
            db.set_user_preference(LOCAL_USER, &full_pref_key(&key), "true")
                .await
        }
        None => vox_db::preferences::set_registry_preference(REGISTRY, &key, "true").await,
    }
}

/// Add `(repo_id, tool)` to the persisted allowlist (the GUI's "always
/// allow this tool in this repo" action). Idempotent — re-adding an already
/// allowlisted entry is a no-op success.
pub async fn add_entry(repo_id: &str, tool: &str) -> Result<(), vox_db::store::StoreError> {
    add_entry_in_db(None, None, repo_id, tool).await
}

/// Remove `(project_id, repo_id, tool)` from the persisted allowlist.
pub async fn remove_entry_in_db(
    db: Option<&vox_db::VoxDb>,
    project_id: Option<&str>,
    repo_id: &str,
    tool: &str,
) -> Result<(), vox_db::store::StoreError> {
    let full_key = full_pref_key(&scoped_allowlist_key(project_id, repo_id, tool));
    match db {
        Some(db) => db.delete_user_preference(LOCAL_USER, &full_key).await,
        None => {
            let connected = vox_db::VoxDb::connect_default().await?;
            connected
                .delete_user_preference(LOCAL_USER, &full_key)
                .await
        }
    }
}

/// List every tool currently allowlisted for `(project_id, repo_id)`.
pub async fn list_for_repo_in_db(
    db: Option<&vox_db::VoxDb>,
    project_id: Option<&str>,
    repo_id: &str,
) -> Vec<String> {
    let prefix = scoped_prefix(project_id, repo_id);
    match db {
        Some(db) => {
            let full_prefix = full_pref_key(&prefix);
            match db
                .list_user_preferences(LOCAL_USER, Some(&full_prefix))
                .await
            {
                Ok(entries) => entries
                    .into_iter()
                    .filter_map(|(key, value)| {
                        if value != "true" {
                            return None;
                        }
                        key.strip_prefix(&full_prefix).map(ToString::to_string)
                    })
                    .collect(),
                Err(e) => {
                    tracing::warn!(
                        project_id,
                        repo_id,
                        error = %e,
                        "approval_allowlist list failed; returning empty list (fail safe)"
                    );
                    Vec::new()
                }
            }
        }
        None => match vox_db::preferences::get_all_registry_preferences(REGISTRY).await {
            Ok(entries) => entries
                .into_iter()
                .filter_map(|(key, value)| {
                    if value != "true" {
                        return None;
                    }
                    key.strip_prefix(&prefix).map(ToString::to_string)
                })
                .collect(),
            Err(e) => {
                tracing::warn!(
                    project_id,
                    repo_id,
                    error = %e,
                    "approval_allowlist list failed; returning empty list (fail safe)"
                );
                Vec::new()
            }
        },
    }
}

/// List every tool currently allowlisted for `repo_id` (for the GUI to
/// display current state). Best-effort: a DB error yields an empty list
/// rather than propagating, matching [`is_allowlisted`]'s fail-safe posture.
pub async fn list_for_repo(repo_id: &str) -> Vec<String> {
    list_for_repo_in_db(None, None, repo_id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowlist_key_scopes_by_repo_and_tool() {
        assert_eq!(
            allowlist_key("repo-a", "vox_write_file"),
            "repo-a.vox_write_file"
        );
        assert_ne!(
            allowlist_key("repo-a", "vox_write_file"),
            allowlist_key("repo-b", "vox_write_file")
        );
    }

    #[test]
    fn scoped_allowlist_key_includes_project_when_non_empty() {
        assert_eq!(
            scoped_allowlist_key(Some("proj-1"), "repo-a", "vox_write_file"),
            "proj-1:repo-a.vox_write_file"
        );
        assert_eq!(
            scoped_allowlist_key(Some("  "), "repo-a", "vox_write_file"),
            "repo-a.vox_write_file"
        );
    }

    #[test]
    fn scoped_allowlist_key_escapes_delimiters_without_collisions() {
        assert_ne!(
            scoped_allowlist_key(Some("a:b"), "c.d", "tool"),
            scoped_allowlist_key(Some("a"), "b:c.d", "tool")
        );
        assert_ne!(
            scoped_allowlist_key(None, "a:b", "tool"),
            scoped_allowlist_key(Some("a"), "b", "tool")
        );
        assert_ne!(
            scoped_allowlist_key(Some("a%3Ab"), "c", "tool"),
            scoped_allowlist_key(Some("a:b"), "c", "tool")
        );
    }

    #[tokio::test]
    async fn allowlist_in_db_round_trips_and_isolates_project_scope() {
        let db = vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
            .await
            .expect("memory db");
        add_entry_in_db(Some(&db), Some("proj-1"), "repo-a", "vox_write_file")
            .await
            .expect("add proj-1");
        add_entry_in_db(Some(&db), None, "repo-a", "vox_run_shell")
            .await
            .expect("add global");

        assert!(is_allowlisted_in_db(Some(&db), Some("proj-1"), "repo-a", "vox_write_file").await);
        assert!(!is_allowlisted_in_db(Some(&db), Some("proj-2"), "repo-a", "vox_write_file").await);
        assert!(!is_allowlisted_in_db(Some(&db), None, "repo-a", "vox_write_file").await);
        assert!(is_allowlisted_in_db(Some(&db), None, "repo-a", "vox_run_shell").await);

        assert_eq!(
            list_for_repo_in_db(Some(&db), Some("proj-1"), "repo-a").await,
            vec!["vox_write_file"]
        );
        assert_eq!(
            list_for_repo_in_db(Some(&db), None, "repo-a").await,
            vec!["vox_run_shell"]
        );

        remove_entry_in_db(Some(&db), Some("proj-1"), "repo-a", "vox_write_file")
            .await
            .expect("remove proj-1");
        assert!(!is_allowlisted_in_db(Some(&db), Some("proj-1"), "repo-a", "vox_write_file").await);
        assert!(is_allowlisted_in_db(Some(&db), None, "repo-a", "vox_run_shell").await);
    }
}
