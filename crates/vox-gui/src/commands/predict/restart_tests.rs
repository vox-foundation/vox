//! Client-half guarantees that need no daemon: ids that survive a GUI restart (WR-05).

use super::*;

fn key() -> Key {
    ("s".into(), "live_ghost".into())
}

#[test]
fn a_restarted_tracker_starts_above_every_id_the_previous_one_issued() {
    let before = Tracker::seeded_at(1_000_000);
    let mut last = 0;
    for _ in 0..1_000 {
        last = before.register(key()).seq;
    }
    // One millisecond later (the earliest a restart can be), fewer than 1024 ids in between.
    let after = Tracker::seeded_at(1_000_001);
    assert!(after.register(key()).seq > last);
}

#[test]
fn the_process_tracker_is_seeded_from_the_wall_clock() {
    let now_ms = u64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap();
    let first = TRACKER.register(key()).seq;
    assert!(
        first > (now_ms - 60_000) * 1024,
        "the first id {first} is not seeded from the clock"
    );
}

#[tokio::test]
async fn a_long_draft_is_sent_as_its_last_1000_characters() {
    use crate::remote::calls::fake::FakeBackend;
    let b = FakeBackend::new().on_tool(
        COMPLETE_TOOL,
        Ok(json!({ "success": true, "data": { "status": "empty", "kind": "live_ghost" } })),
    );
    let draft = format!("{}TAIL-MARK", "é".repeat(5000));
    complete_impl(
        &b,
        &Tracker::default(),
        "s".into(),
        "live_ghost".into(),
        Some(draft),
    )
    .await
    .unwrap();
    let sent = b.calls()[0].1["draft"].as_str().unwrap().to_string();
    assert_eq!(sent.chars().count(), 1000);
    assert!(sent.ends_with("TAIL-MARK"));
}
