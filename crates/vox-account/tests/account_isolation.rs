use serde_json::json;
use std::path::Path;
use vox_account::{
    AccountManager, AuthProviderKind, MemorySessionStore, NewAccountParams, SessionTokens,
};
use vox_db::{DbConfig, VoxDb};

fn collect_all_files(root: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_all_files(&p, out);
        } else {
            out.push(p);
        }
    }
}

#[tokio::test]
async fn first_run_creates_local_profile_and_adopts_existing_db_in_place() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let data_dir = tmp.path().to_path_buf();

    // Seed pre-existing <data_dir>/vox.db before any account registry exists.
    let legacy_db_path = data_dir.join(vox_config::DEFAULT_DB_FILENAME);
    {
        let db = VoxDb::connect(DbConfig::Local {
            path: legacy_db_path.to_string_lossy().into_owned(),
        })
        .await
        .expect("connect legacy db");
        db.set_user_preference("operator", "legacy_key", "legacy_value_599")
            .await
            .expect("seed pref");
        db.shutdown_for_drop();
    }

    let mgr = AccountManager::open_at(data_dir.clone(), MemorySessionStore::new())
        .expect("open AccountManager");
    let local = mgr
        .ensure_local_profile()
        .expect("ensure local offline profile");

    assert_eq!(local.provider, AuthProviderKind::LocalOffline);
    assert!(local.in_place_db);
    assert_eq!(
        mgr.db_path_for(local.id.as_str()).expect("db path"),
        legacy_db_path
    );
    assert_eq!(
        vox_config::resolve_default_db_path_in(&data_dir, None),
        legacy_db_path
    );

    // Pre-existing data remains intact.
    let db = VoxDb::connect(DbConfig::Local {
        path: mgr
            .db_path_for(local.id.as_str())
            .unwrap()
            .to_string_lossy()
            .into_owned(),
    })
    .await
    .expect("reopen adopted db");
    let val = db
        .get_user_preference("operator", "legacy_key")
        .await
        .expect("read legacy pref");
    assert_eq!(val.as_deref(), Some("legacy_value_599"));
}

#[tokio::test]
async fn per_account_db_and_prefs_are_isolated() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let data_dir = tmp.path().to_path_buf();
    let mgr = AccountManager::open_at(data_dir.clone(), MemorySessionStore::new())
        .expect("open AccountManager");

    let acc_a = mgr.ensure_local_profile().expect("local profile");
    let acc_b = mgr
        .create_account(
            NewAccountParams {
                provider: AuthProviderKind::Google,
                display_name: "Alice".into(),
                email: Some("alice@example.com".into()),
                handle: Some("alice".into()),
                avatar_url: None,
                provider_subject: Some("google-sub-1".into()),
            },
            None,
        )
        .expect("create account B");

    let db_path_a = mgr.db_path_for(acc_a.id.as_str()).unwrap();
    let db_path_b = mgr.db_path_for(acc_b.id.as_str()).unwrap();
    assert_ne!(db_path_a, db_path_b);
    assert!(db_path_b.starts_with(data_dir.join("accounts").join(acc_b.id.as_str())));

    let db_a = VoxDb::connect(DbConfig::Local {
        path: db_path_a.to_string_lossy().into_owned(),
    })
    .await
    .unwrap();
    db_a.set_user_preference("user", "secret_note", "only_in_a")
        .await
        .unwrap();

    let db_b = VoxDb::connect(DbConfig::Local {
        path: db_path_b.to_string_lossy().into_owned(),
    })
    .await
    .unwrap();
    db_b.set_user_preference("user", "secret_note", "only_in_b")
        .await
        .unwrap();

    assert_eq!(
        db_a.get_user_preference("user", "secret_note")
            .await
            .unwrap()
            .as_deref(),
        Some("only_in_a")
    );
    assert_eq!(
        db_b.get_user_preference("user", "secret_note")
            .await
            .unwrap()
            .as_deref(),
        Some("only_in_b")
    );

    // JSON prefs isolation
    let prefs_a = mgr.prefs_for(acc_a.id.as_str()).unwrap();
    let prefs_b = mgr.prefs_for(acc_b.id.as_str()).unwrap();
    prefs_a.set("gui.theme", json!("arcane")).unwrap();
    prefs_b.set("gui.theme", json!("slate")).unwrap();
    assert_eq!(prefs_a.get("gui.theme").unwrap(), Some(json!("arcane")));
    assert_eq!(prefs_b.get("gui.theme").unwrap(), Some(json!("slate")));
}

#[test]
fn shared_active_account_pointer_between_managers_and_vox_config() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let data_dir = tmp.path().to_path_buf();

    // Manager 1 simulates GUI; Manager 2 simulates CLI reading the same data_dir.
    let gui_mgr = AccountManager::open_at(data_dir.clone(), MemorySessionStore::new()).unwrap();
    let cli_mgr = AccountManager::open_at(data_dir.clone(), MemorySessionStore::new()).unwrap();

    let local = gui_mgr.ensure_local_profile().unwrap();
    let bob = gui_mgr
        .create_account(
            NewAccountParams {
                provider: AuthProviderKind::GitHub,
                display_name: "Bob".into(),
                email: None,
                handle: Some("bob".into()),
                avatar_url: None,
                provider_subject: Some("gh-42".into()),
            },
            None,
        )
        .unwrap();

    assert_eq!(cli_mgr.active_account().unwrap().id, local.id);

    // Switch via GUI manager; CLI manager and vox-config immediately reflect Bob.
    gui_mgr.switch_account("bob").unwrap();
    assert_eq!(cli_mgr.active_account().unwrap().id, bob.id);
    assert_eq!(
        vox_config::resolve_default_db_path_in(&data_dir, None),
        data_dir
            .join("accounts")
            .join(bob.id.as_str())
            .join(vox_config::DEFAULT_DB_FILENAME)
    );

    // VOX_ACCOUNT override selects local without mutating index.toml.
    assert_eq!(
        cli_mgr
            .active_account_with_override(Some("local"))
            .unwrap()
            .id,
        local.id
    );
    assert_eq!(
        vox_config::resolve_default_db_path_in(&data_dir, Some("local")),
        data_dir.join(vox_config::DEFAULT_DB_FILENAME)
    );
    assert_eq!(cli_mgr.active_account().unwrap().id, bob.id);
}

#[test]
fn sessions_never_written_to_disk_plaintext() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let data_dir = tmp.path().to_path_buf();
    let mgr = AccountManager::open_at(data_dir.clone(), MemorySessionStore::new()).unwrap();

    let sentinel_access = "tok_secret_sentinel_access_599";
    let sentinel_refresh = "tok_secret_sentinel_refresh_599";
    let tokens = SessionTokens {
        access_token: sentinel_access.into(),
        refresh_token: Some(sentinel_refresh.into()),
        expires_at_unix: Some(1_900_000_000),
        scopes: vec!["openid".into(), "email".into()],
    };

    let acc = mgr
        .create_account(
            NewAccountParams {
                provider: AuthProviderKind::Google,
                display_name: "Carol".into(),
                email: Some("carol@example.com".into()),
                handle: Some("carol".into()),
                avatar_url: None,
                provider_subject: Some("sub-carol".into()),
            },
            Some(&tokens),
        )
        .unwrap();

    assert_eq!(mgr.load_session(&acc.id).unwrap(), Some(tokens));

    let mut files = Vec::new();
    collect_all_files(&data_dir, &mut files);
    for file in files {
        let bytes = std::fs::read(&file).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(
            !text.contains(sentinel_access),
            "plaintext access token found in {file:?}"
        );
        assert!(
            !text.contains(sentinel_refresh),
            "plaintext refresh token found in {file:?}"
        );
    }

    mgr.sign_out_account(acc.id.as_str()).unwrap();
    assert_eq!(mgr.load_session(&acc.id).unwrap(), None);
}
