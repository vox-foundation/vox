use super::*;

fn s(x: &str) -> String {
    x.to_string()
}

fn pass(preds: &[&str], refs: &[&str]) -> ItemScore {
    let p: Vec<String> = preds.iter().map(|x| s(x)).collect();
    let r: Vec<String> = refs.iter().map(|x| s(x)).collect();
    score_item(&p, &r)
}

#[test]
fn the_scorer_id_is_pre_registered_verbatim() {
    assert_eq!(SCORER_ID, "predict_score v1: content-token F1 >= 0.25");
    assert_eq!(F1_PASS, 0.25);
}

#[test]
fn the_stop_word_list_is_sorted_unique_and_long_enough_to_matter() {
    for w in STOP_WORDS.windows(2) {
        assert!(w[0] < w[1], "{} must sort before {}", w[0], w[1]);
    }
    assert!(STOP_WORDS.iter().all(|w| w.chars().count() >= 3));
}

#[test]
fn identical_content_scores_one() {
    assert_eq!(f1("run migration tests", "run migration tests"), 1.0);
    assert!(pass(&["run migration tests"], &["run migration tests"]).passed);
}

#[test]
fn no_shared_content_token_scores_zero() {
    assert_eq!(f1("alpha beta gamma", "delta omega sigma"), 0.0);
    assert!(!pass(&["alpha beta gamma"], &["delta omega sigma"]).passed);
}

#[test]
fn the_boundary_one_quarter_precision_and_recall_is_exactly_0_25_and_passes() {
    // 1 of 4 predicted tokens and 1 of 4 reference tokens overlap: P = R = 1/4, F1 = 1/4.
    let (p, r) = ("alpha beta gamma delta", "alpha omega sigma kappa");
    assert_eq!(f1(p, r), 0.25);
    let sc = pass(&[p], &[r]);
    assert_eq!(sc.f1, 0.25);
    assert!(sc.passed, "the rule is >= 0.25");
}

#[test]
fn one_of_five_against_one_of_four_is_just_under_and_fails() {
    // overlap 1, 5 predicted, 4 reference: F1 = 2/9.
    let (p, r) = ("alpha beta gamma delta epsilon", "alpha omega sigma kappa");
    let v = f1(p, r);
    assert!((v - 2.0 / 9.0).abs() < 1e-12 && v < 0.25);
    assert!(!pass(&[p], &[r]).passed);
}

#[test]
fn stop_words_and_short_tokens_do_not_count() {
    // Only "alpha" survives on each side; the rest is stop words or shorter than 3 characters.
    assert_eq!(f1("the alpha and to be of", "alpha for it is an"), 1.0);
    assert_eq!(
        f1("the and for", "the and for"),
        0.0,
        "nothing left to compare"
    );
}

#[test]
fn an_empty_prediction_fails_whatever_the_reference() {
    let sc = pass(&[], &["anything useful"]);
    assert!(sc.empty && !sc.passed && sc.f1 == 0.0);
    assert!(pass(&["   "], &["anything useful"]).empty);
}

#[test]
fn the_best_over_several_references_is_used() {
    let sc = pass(
        &["alpha beta"],
        &["omega sigma", "alpha beta", "kappa lambda"],
    );
    assert_eq!(sc.f1, 1.0);
}

#[test]
fn for_chips_the_best_over_chips_and_references_is_used() {
    let sc = pass(
        &["nothing relevant", "also unrelated", "alpha beta gamma"],
        &["delta omega", "alpha beta gamma"],
    );
    assert_eq!(sc.f1, 1.0);
}

#[test]
fn punctuation_and_case_do_not_matter() {
    assert_eq!(f1("Alpha, BETA!", "alpha...beta"), 1.0);
    assert_eq!(f1("Run-the-TESTS", "run tests"), 1.0);
}

#[test]
fn overlap_counts_multiplicity_and_hand_computed_values_hold() {
    // 3 predicted "test", 1 reference "test": overlap 1, F1 = 2/(3+1) = 0.5.
    assert_eq!(f1("test test test", "test"), 0.5);
    // overlap 1, 2 predicted, 3 reference: 2/5.
    assert!((f1("alpha beta", "alpha gamma delta") - 0.4).abs() < 1e-12);
}
