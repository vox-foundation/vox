use super::*;
use vox_repository::{CapsuleManifestRecord, RepoBindingRecord};

fn git_dir(p: PathBuf) -> PathBuf {
    std::fs::create_dir_all(p.join(".git")).expect(".git");
    p.canonicalize().expect("canon")
}

fn bind(id: &str, path: &Path, mode: &str) -> RepoBindingRecord {
    RepoBindingRecord {
        repository_id: id.into(),
        root_path: path.into(),
        access_mode: mode.into(),
        integration_bookmark: "main".into(),
        verification_cmd: None,
    }
}

fn capsule(slug: &str, bindings: Vec<RepoBindingRecord>, archived: bool) -> CapsuleManifestRecord {
    CapsuleManifestRecord {
        project_id: slug.into(),
        slug: slug.into(),
        display_name: slug.into(),
        priority_tier: "foreground_interactive".into(),
        repo_bindings: bindings,
        scoped_instructions: format!("{slug} rules"),
        pinned_kb_shards: vec![format!("kb:{slug}")],
        protected_bookmarks: vec!["main".into()],
        created_at_ms: 1,
        archived,
    }
}

#[test]
fn resolves_multi_repo_bindings_and_rejects_unregistered() {
    let tmp = tempfile::tempdir().expect("tmp");
    let (srv, rw_dir, ro_dir, unreg) = (
        git_dir(tmp.path().join("srv")),
        git_dir(tmp.path().join("rw")),
        git_dir(tmp.path().join("ro")),
        git_dir(tmp.path().join("unreg")),
    );
    let u = ProjectCapsuleStore::for_user_projects_dir(tmp.path().join("user"));
    let l = ProjectCapsuleStore::for_workspace_root(&srv);
    u.save(&CapsuleManifestRecord {
        project_id: "alpha".into(),
        slug: "alpha".into(),
        display_name: "Alpha".into(),
        priority_tier: "foreground_interactive".into(),
        repo_bindings: vec![
            bind("repo-rw", &rw_dir, "workspace_isolated"),
            bind("repo-ro", &ro_dir, "read_only"),
        ],
        scoped_instructions: "Alpha rules".into(),
        pinned_kb_shards: vec!["kb:alpha".into()],
        protected_bookmarks: vec!["main".into()],
        created_at_ms: 1,
        archived: false,
    })
    .expect("save");
    let res = |p, r, root| resolve_effective_repo_from_stores(&srv, "srv-id", &u, &l, p, r, root);
    assert_eq!(res(None, None, None).unwrap().repo_root, srv);
    let rw = res(Some("alpha"), Some("repo-rw"), None).unwrap();
    assert_eq!(
        (rw.repo_root, rw.scoped_instructions.as_str()),
        (rw_dir.clone(), "Alpha rules")
    );
    assert_eq!(rw.pinned_kb_shards, vec!["kb:alpha"]);
    assert_eq!(
        res(None, Some("repo-ro"), None).unwrap().access_mode,
        CapsuleRepoMode::ReadOnly
    );
    assert_eq!(
        res(None, None, rw_dir.to_str()).unwrap().repository_id,
        "repo-rw"
    );
    assert!(res(Some("ghost"), None, None).is_err());
    assert!(res(None, Some("ghost"), None).is_err());
    assert!(res(None, None, unreg.to_str()).is_err());
    assert!(res(None, None, Some("../escape")).is_err());
}

#[test]
fn mutating_tools_denied_on_readonly_binding() {
    for t in [
        "vox_apply_structured_edit",
        "vox_generate_code",
        "vox_jj_op_restore",
        "vox_plan",
        "vox_checkpoint_capture",
        "vox_worktree_create",
        "vox_terminal_exec",
        "vox_undo",
        "vox_kb_reindex",
        "vox_config_set",
        "vox_repo_catalog_refresh",
        "vox_hopper_transition",
        "vox_unregistered_future_tool",
    ] {
        assert!(is_repo_mutating_tool(t), "{t}");
    }
    assert!(!is_repo_mutating_tool("vox_checkpoint_list"));
    assert!(!is_repo_mutating_tool("vox_git_status"));
    assert!(!is_repo_mutating_tool("vox_chat_message"));

    let ro = EffectiveRepoContext {
        access_mode: CapsuleRepoMode::ReadOnly,
        ..fallback_ctx("ro", PathBuf::from("/tmp/ro"))
    };
    let empty = serde_json::json!({});
    for denied in [
        "vox_apply_structured_edit",
        "vox_terminal_exec",
        "vox_undo",
        "vox_kb_reindex",
        "vox_config_set",
        "vox_repo_catalog_refresh",
        "vox_hopper_transition",
        "vox_unregistered_future_tool",
    ] {
        assert!(
            check_readonly_denial(denied, &empty, &ro).is_some(),
            "expected {denied} to be denied on read_only repo"
        );
    }
    assert!(
        check_readonly_denial(
            "vox_plan",
            &serde_json::json!({ "write_to_disk": true }),
            &ro
        )
        .is_some()
    );
    assert!(check_readonly_denial("vox_plan", &empty, &ro).is_none());
    assert!(
        check_readonly_denial(
            "vox_plan",
            &serde_json::json!({ "write_to_disk": false }),
            &ro
        )
        .is_none()
    );
    assert!(check_readonly_denial("vox_git_status", &empty, &ro).is_none());
    assert!(check_readonly_denial("vox_checkpoint_list", &empty, &ro).is_none());
    for allowed in [
        "vox_chat_message",
        "vox_chat_session_create",
        "vox_chat_session_append",
        "vox_chat_session_rename",
        "vox_chat_session_archive",
        "vox_project_capsule_upsert",
        "vox_resolve_approval",
        "vox_hopper_submit",
        "vox_hopper_reprioritize",
        "vox_hopper_cancel",
        "vox_hopper_mark_done",
        "vox_hopper_rename",
        "vox_hopper_reopen",
        "vox_plan_node_upsert",
        "vox_plan_node_status",
        "vox_plan_node_delete",
        "vox_memory_save",
        "vox_memory_store",
        "vox_preference_set",
    ] {
        assert!(
            check_readonly_denial(allowed, &empty, &ro).is_none(),
            "expected {allowed} to be allowed on read_only repo"
        );
    }
    assert!(
        vox_mcp_registry::registry_entry("vox_hopper_transition").is_none(),
        "stale vox_hopper_transition must stay unregistered"
    );
    for registered in [
        "vox_hopper_submit",
        "vox_hopper_reprioritize",
        "vox_hopper_cancel",
        "vox_hopper_mark_done",
        "vox_hopper_rename",
        "vox_hopper_reopen",
        "vox_plan_node_upsert",
        "vox_plan_node_status",
        "vox_plan_node_delete",
    ] {
        assert!(
            vox_mcp_registry::registry_entry(registered).is_some(),
            "expected {registered} to be registered"
        );
    }
}

#[test]
fn extract_repo_selectors_scopes_repo_catalog_refresh_by_action() {
    for act in ["add", "init", "remove", "switch"] {
        let args = serde_json::json!({ "action": act, "repository_id": "new-repo" });
        assert_eq!(
            extract_repo_selectors("vox_repo_catalog_refresh", &args).1,
            None,
            "action={act} should skip repository_id"
        );
    }
    let refresh = serde_json::json!({ "action": "refresh", "repository_id": "target-repo" });
    assert_eq!(
        extract_repo_selectors("vox_repo_catalog_refresh", &refresh).1,
        Some("target-repo")
    );
    let omitted = serde_json::json!({ "repository_id": "target-repo" });
    assert_eq!(
        extract_repo_selectors("vox_repo_catalog_refresh", &omitted).1,
        Some("target-repo")
    );
}

#[test]
fn nested_readonly_capsule_wins_over_fallback_and_conflicts_fail_closed_or_readonly() {
    let tmp = tempfile::tempdir().expect("tmp");
    let srv = git_dir(tmp.path().join("srv"));
    let nested = git_dir(srv.join("packages/ro-sub"));
    let other = git_dir(tmp.path().join("other"));
    let u = ProjectCapsuleStore::for_user_projects_dir(tmp.path().join("user"));
    let l = ProjectCapsuleStore::for_workspace_root(&srv);

    // Nested repo inside fallback root bound read_only in a capsule wins over fallback root.
    u.save(&capsule(
        "nested-cap",
        vec![bind("nested-ro", &nested, "read_only")],
        false,
    ))
    .expect("save nested");
    // Second capsule binds the same nested root with workspace_isolated -> ReadOnly still wins.
    u.save(&capsule(
        "nested-rw",
        vec![bind("nested-rw-id", &nested, "workspace_isolated")],
        false,
    ))
    .expect("save nested-rw");
    let res = |p, r, root| resolve_effective_repo_from_stores(&srv, "srv-id", &u, &l, p, r, root);
    let nested_ctx = res(None, None, nested.to_str()).expect("nested resolves");
    assert_eq!(nested_ctx.access_mode, CapsuleRepoMode::ReadOnly);

    // Conflicting modes for the same repository_id & same root pick ReadOnly.
    u.save(&capsule(
        "shared-rw",
        vec![bind("shared", &other, "workspace_isolated")],
        false,
    ))
    .expect("save shared-rw");
    u.save(&capsule(
        "shared-ro",
        vec![bind("shared", &other, "read_only")],
        false,
    ))
    .expect("save shared-ro");
    let shared_ctx = res(None, Some("shared"), None).expect("shared resolves");
    assert_eq!(shared_ctx.access_mode, CapsuleRepoMode::ReadOnly);
    assert_eq!(shared_ctx.repo_root, other);

    // Archived capsule with conflicting root is ignored.
    u.save(&capsule(
        "archived-conflict",
        vec![bind("shared", &srv, "workspace_isolated")],
        true,
    ))
    .expect("save archived");
    assert_eq!(res(None, Some("shared"), None).unwrap().repo_root, other);

    // Active capsule binding same repository_id to a different root fails closed.
    u.save(&capsule(
        "active-conflict",
        vec![bind("shared", &srv, "workspace_isolated")],
        false,
    ))
    .expect("save active conflict");
    let err = res(None, Some("shared"), None).expect_err("must fail closed");
    assert!(err.contains("CONFLICTING_REPO_BINDINGS"), "{err}");
}

#[tokio::test]
async fn active_and_resolve_effective_repo_respect_task_local_scope() {
    let state = ServerState::new_test().await;
    assert_eq!(
        active_effective_repo(&state).repository_id,
        state.repository.repository_id
    );
    assert_eq!(
        resolve_effective_repo(&state, None, None, None)
            .unwrap()
            .repository_id,
        state.repository.repository_id
    );
    let scoped = EffectiveRepoContext {
        project_id: Some("alpha".into()),
        ..fallback_ctx("scoped", PathBuf::from("/tmp/s"))
    };
    let inside = CURRENT_EFFECTIVE_REPO
        .scope(scoped.clone(), async { active_effective_repo(&state) })
        .await;
    assert_eq!(inside, scoped);
}

#[test]
fn no_unscoped_server_repository_root_in_repo_sensitive_tools() {
    let files = [
        ("compiler_tools.rs", include_str!("compiler_tools.rs")),
        ("git_tools.rs", include_str!("git_tools.rs")),
        ("t3_wave3_tools.rs", include_str!("t3_wave3_tools.rs")),
        (
            "project_jj_scheduler_tools.rs",
            include_str!("project_jj_scheduler_tools.rs"),
        ),
        ("gui_ops/chat.rs", include_str!("gui_ops/chat.rs")),
        ("chat_tools/plan.rs", include_str!("chat_tools/plan.rs")),
        ("kb_tools/library.rs", include_str!("kb_tools/library.rs")),
        ("scope_guard.rs", include_str!("scope_guard.rs")),
    ];
    for (name, src) in files {
        let non_test = src.split("#[cfg(test)]").next().unwrap_or(src);
        for (i, line) in non_test.lines().enumerate() {
            assert!(
                line.trim().starts_with("//") || !line.contains("state.repository.root"),
                "CDX-02 violation in {name}:{}: {}",
                i + 1,
                line.trim()
            );
        }
    }
}
