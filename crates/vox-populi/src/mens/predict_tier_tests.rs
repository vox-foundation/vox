use super::*;

#[test]
fn summarize_is_nearest_rank_on_one_to_twenty() {
    let samples: Vec<u64> = (1..=20).collect();
    let p = summarize(&samples).unwrap();
    assert_eq!((p.n, p.min, p.p50, p.p95, p.max), (20, 1, 10, 19, 20));
}

#[test]
fn summarize_rounds_the_rank_up_not_down() {
    // 0.95 * 21 = 19.95: rank 20, not 19. 0.5 * 21 = 10.5: rank 11, not 10.
    let samples: Vec<u64> = (1..=21).collect();
    let p = summarize(&samples).unwrap();
    assert_eq!((p.p50, p.p95), (11, 20));
}

#[test]
fn summarize_single_sample_fills_every_field() {
    let p = summarize(&[42]).unwrap();
    assert_eq!((p.n, p.min, p.p50, p.p95, p.max), (1, 42, 42, 42, 42));
}

#[test]
fn summarize_empty_is_none() {
    assert_eq!(summarize(&[]), None);
}

#[test]
fn summarize_ignores_input_order_and_reports_an_observed_value() {
    let p = summarize(&[90, 10, 50, 30, 70]).unwrap();
    assert_eq!((p.min, p.p50, p.p95, p.max), (10, 50, 90, 90));
}
