use vox_account::{AccountId, AccountManager, MemorySessionStore, SessionTokens};
use vox_cli::commands::auth::{AuthCmd, execute_account_cmd, execute_account_cmd_with};
use vox_cli::commands::login_shared::LoginArgs;
use vox_db::{DbConfig, VoxDb};

#[tokio::test]
async fn cli_auth_commands_share_state_with_gui_and_isolate_db() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let data_dir = tmp.path().to_path_buf();

    let cli_mgr = AccountManager::open_at(data_dir.clone(), MemorySessionStore::new()).unwrap();
    let gui_mgr = AccountManager::open_at(data_dir.clone(), MemorySessionStore::new()).unwrap();

    // 1. First-run whoami auto-creates local offline profile (in_place_db = true)
    let who = execute_account_cmd(
        &cli_mgr,
        &AuthCmd::Whoami {
            node: false,
            json: true,
        },
        None,
    )
    .expect("whoami");
    assert_eq!(who["provider"], "local_offline");
    assert_eq!(who["in_place_db"], true);
    let local_id = who["id"].as_str().unwrap().to_string();
    assert_eq!(gui_mgr.active_account().unwrap().id.as_str(), local_id);

    // 2. `vox auth login --provider local --name Work --handle work` creates isolated account & activates it
    let work = execute_account_cmd(
        &cli_mgr,
        &AuthCmd::Login {
            provider: Some("local".into()),
            name: Some("Work".into()),
            handle: Some("work".into()),
            email: Some("work@example.com".into()),
            no_browser: false,
            code: None,
            magic_link: false,
            json: true,
            vault: LoginArgs::default(),
        },
        None,
    )
    .expect("login local work");
    let work_id = work["id"].as_str().unwrap().to_string();
    assert_ne!(work_id, local_id);
    assert_eq!(work["in_place_db"], false);
    assert_eq!(gui_mgr.active_account().unwrap().id.as_str(), work_id);

    // 3. `vox auth status --json` lists both accounts with work active + session_status + providers
    let status = execute_account_cmd_with(&cli_mgr, &AuthCmd::Status { json: true }, None, |id| {
        vox_secrets::resolve_env_only(id)
            .expose()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    })
    .unwrap();
    assert_eq!(status["active_account_id"], work_id);
    assert_eq!(status["accounts"].as_array().unwrap().len(), 2);
    assert!(
        status["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["session_status"] == "local_offline")
    );
    assert!(
        status["providers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["id"] == "google" && p["id"] != "")
    );

    // 4. `VOX_ACCOUNT=local` overrides whoami without mutating index.toml
    let overridden = execute_account_cmd(
        &cli_mgr,
        &AuthCmd::Whoami {
            node: false,
            json: true,
        },
        Some("local"),
    )
    .unwrap();
    assert_eq!(overridden["id"], local_id);
    assert_eq!(overridden["override"], "local");
    assert_eq!(gui_mgr.active_account().unwrap().id.as_str(), work_id);

    // 5. DB isolation across the two CLI-created accounts
    let db_local = VoxDb::connect(DbConfig::Local {
        path: who["db_path"].as_str().unwrap().to_string(),
    })
    .await
    .unwrap();
    db_local
        .set_user_preference("user", "workspace_note", "personal_only")
        .await
        .unwrap();

    let db_work = VoxDb::connect(DbConfig::Local {
        path: work["db_path"].as_str().unwrap().to_string(),
    })
    .await
    .unwrap();
    assert_eq!(
        db_work
            .get_user_preference("user", "workspace_note")
            .await
            .unwrap(),
        None
    );

    // 6. `vox auth switch local` updates shared pointer seen by GUI and vox-config
    execute_account_cmd(
        &cli_mgr,
        &AuthCmd::Switch {
            target: "local".into(),
            json: true,
        },
        None,
    )
    .unwrap();
    assert_eq!(gui_mgr.active_account().unwrap().id.as_str(), local_id);
    assert_eq!(
        vox_config::resolve_default_db_path_in(&data_dir, None),
        data_dir.join(vox_config::DEFAULT_DB_FILENAME)
    );

    // 7. `vox auth logout` clears keychain session without deleting local data
    cli_mgr
        .store_session(
            &AccountId::parse(&work_id).unwrap(),
            &SessionTokens {
                access_token: "tok".into(),
                refresh_token: None,
                expires_at_unix: None,
                scopes: vec![],
            },
        )
        .unwrap();
    execute_account_cmd(
        &cli_mgr,
        &AuthCmd::Logout {
            account: Some("work".into()),
            all: false,
            json: true,
        },
        None,
    )
    .unwrap();
    assert_eq!(
        cli_mgr
            .load_session(&AccountId::parse(&work_id).unwrap())
            .unwrap(),
        None
    );

    // 8. `vox auth logout --all` clears every stored session cleanly
    cli_mgr
        .store_session(
            &AccountId::parse(&work_id).unwrap(),
            &SessionTokens {
                access_token: "tok2".into(),
                refresh_token: None,
                expires_at_unix: None,
                scopes: vec![],
            },
        )
        .unwrap();
    let logout_all = execute_account_cmd(
        &cli_mgr,
        &AuthCmd::Logout {
            account: None,
            all: true,
            json: true,
        },
        None,
    )
    .unwrap();
    assert_eq!(logout_all["all"], true);
    assert_eq!(
        cli_mgr
            .load_session(&AccountId::parse(&work_id).unwrap())
            .unwrap(),
        None
    );
}
