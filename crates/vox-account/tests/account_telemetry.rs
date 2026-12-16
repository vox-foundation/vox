use vox_account::{
    AccountManager, AuthProviderKind, MemorySessionStore, NewAccountParams,
    is_valid_telemetry_subject_id,
};

#[test]
fn per_account_telemetry_defaults_off_rotates_and_purges_spool() {
    let tmp = tempfile::tempdir().unwrap();
    let extra_spool = tmp.path().join("shared-spool");
    std::fs::create_dir_all(extra_spool.join("pending")).unwrap();

    let mgr = AccountManager::open_at(tmp.path().join("data"), MemorySessionStore::new()).unwrap();
    let acc = mgr
        .create_account(
            NewAccountParams {
                provider: AuthProviderKind::Google,
                display_name: "Grace Hopper".into(),
                email: Some("grace@example.com".into()),
                handle: Some("grace".into()),
                avatar_url: None,
                provider_subject: Some("google-raw-sub-123".into()),
            },
            None,
        )
        .unwrap();
    mgr.switch_account(acc.id.as_str()).unwrap();

    // Default is opt-out
    assert!(!acc.telemetry_attribution_enabled);
    assert!(acc.telemetry_subject_id.is_none());
    assert_eq!(mgr.active_telemetry_subject_id(None), None);

    // Opt-in mints a random tsub_<32hex> unrelated to email/provider_subject
    let (opted_in, purged_on_opt_in) = mgr
        .set_account_telemetry_opt_in(acc.id.as_str(), true, Some(&extra_spool))
        .unwrap();
    assert_eq!(purged_on_opt_in, 0);
    assert!(opted_in.telemetry_attribution_enabled);
    let sub1 = opted_in.telemetry_subject_id.clone().unwrap();
    assert!(is_valid_telemetry_subject_id(&sub1), "invalid {sub1}");
    // Use a non-hex handle ("grace") so random 32-hex UUIDs cannot collide (~0.73% for "ada").
    assert!(!sub1.contains("grace"));
    assert!(!sub1.contains("google"));
    assert_eq!(
        mgr.active_telemetry_subject_id(None).as_deref(),
        Some(sub1.as_str())
    );

    // Seed pending files in both account spool and extra spool
    let acc_pending = mgr
        .account_telemetry_spool_dir(acc.id.as_str())
        .unwrap()
        .join("pending");
    std::fs::create_dir_all(&acc_pending).unwrap();
    std::fs::write(acc_pending.join("ev1.json"), b"{}").unwrap();
    std::fs::write(extra_spool.join("pending/ev2.json"), b"{}").unwrap();

    // Rotate -> new ID + purges pending spools
    let (rotated, purged_rotate) = mgr
        .rotate_account_telemetry_id(acc.id.as_str(), Some(&extra_spool))
        .unwrap();
    assert_eq!(purged_rotate, 2);
    let sub2 = rotated.telemetry_subject_id.unwrap();
    assert_ne!(sub1, sub2);
    assert!(is_valid_telemetry_subject_id(&sub2));
    assert!(!acc_pending.join("ev1.json").exists());
    assert!(!extra_spool.join("pending/ev2.json").exists());

    // Seed again, then revoke -> empties spools and disables attribution
    std::fs::write(acc_pending.join("ev3.json"), b"{}").unwrap();
    let (revoked, purged_revoke) = mgr
        .set_account_telemetry_opt_in(acc.id.as_str(), false, Some(&extra_spool))
        .unwrap();
    assert_eq!(purged_revoke, 1);
    assert!(!revoked.telemetry_attribution_enabled);
    assert_eq!(mgr.active_telemetry_subject_id(None), None);
    assert!(!acc_pending.join("ev3.json").exists());
}
