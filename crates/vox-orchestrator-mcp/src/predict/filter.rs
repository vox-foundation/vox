//! Output post-filters. Model output is untrusted text that a user will see: it is cut to one
//! line where the kind is single-line, stripped of control characters, reasoning tags, echoes and
//! labels, capped (all of that is `vox_populi::mens::predict_core`, the one copy the offline
//! evaluation also uses), and dropped whole if a secret shape is still in it. The secret check
//! stays here because `vox-populi` has no `vox-redact` edge.

use vox_populi::mens::predict_core as core;

/// Ghost-text continuation of `draft`. `None` when nothing usable is left.
#[must_use]
pub fn filter_ghost(draft: &str, raw: &str) -> Option<String> {
    core::filter_ghost(draft, raw).filter(|t| !vox_redact::contains_secret(t))
}

/// A single predicted next user message. `None` when nothing usable is left.
#[must_use]
pub fn filter_next_prompt(last_assistant_turn: &str, raw: &str) -> Option<String> {
    core::filter_next_prompt(last_assistant_turn, raw).filter(|t| !vox_redact::contains_secret(t))
}

/// Up to three short reply chips. Empty when nothing usable is left; dropped whole when any
/// chip holds a secret shape.
#[must_use]
pub fn filter_chips(raw: &str) -> Vec<String> {
    let chips = core::filter_chips(raw);
    if chips.iter().any(|c| vox_redact::contains_secret(c)) {
        return Vec::new();
    }
    chips
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secret() -> String {
        ["sk-proj-", "FilterSecretToken1234567890abcdef"].concat()
    }

    #[test]
    fn ghost_strips_an_echo_of_the_draft_and_trailing_whitespace() {
        assert_eq!(
            filter_ghost("let me ", "let me think about it  ").as_deref(),
            Some("think about it")
        );
        assert_eq!(
            filter_ghost("let me", "let me think").as_deref(),
            Some(" think")
        );
    }

    #[test]
    fn ghost_cuts_at_the_first_line_and_drops_control_characters() {
        assert_eq!(
            filter_ghost("a ", "b\u{7}c\nsecond line").as_deref(),
            Some("bc")
        );
    }

    #[test]
    fn ghost_caps_at_120_characters() {
        let long = "x".repeat(300);
        assert_eq!(filter_ghost("a", &long).unwrap().chars().count(), 120);
    }

    #[test]
    fn ghost_removes_think_blocks_and_rejects_an_unterminated_one() {
        assert_eq!(
            filter_ghost("a ", "<think>hmm\nmore</think>go on").as_deref(),
            Some("go on")
        );
        assert_eq!(filter_ghost("a ", "<think>never closed ok"), None);
        assert_eq!(
            filter_ghost("a ", "reasoning here</think>real").as_deref(),
            Some("real")
        );
    }

    #[test]
    fn ghost_returns_none_for_empty_or_the_draft_itself() {
        assert_eq!(filter_ghost("hello", ""), None);
        assert_eq!(filter_ghost("hello", "   "), None);
        assert_eq!(filter_ghost("hello", "hello"), None);
        assert_eq!(filter_ghost("hello", "<think>x</think>"), None);
    }

    #[test]
    fn next_prompt_strips_quotes_and_a_user_label_and_caps() {
        assert_eq!(
            filter_next_prompt("turn", "\"Run the tests\"").as_deref(),
            Some("Run the tests")
        );
        assert_eq!(
            filter_next_prompt("turn", "User: Run the tests").as_deref(),
            Some("Run the tests")
        );
        assert_eq!(
            filter_next_prompt("turn", "user: \"Run the tests\"\nextra").as_deref(),
            Some("Run the tests")
        );
        let long = "y".repeat(400);
        assert_eq!(
            filter_next_prompt("turn", &long).unwrap().chars().count(),
            200
        );
    }

    #[test]
    fn next_prompt_rejects_empty_and_an_echo_of_the_last_assistant_turn() {
        assert_eq!(filter_next_prompt("turn", "  \n"), None);
        assert_eq!(
            filter_next_prompt("The plan is ready.", "The plan is ready."),
            None
        );
        assert_eq!(filter_next_prompt("turn", "<think>unterminated"), None);
    }

    #[test]
    fn next_prompt_drops_a_secret_the_model_echoed() {
        let raw = format!("use key {}", secret());
        assert_eq!(filter_next_prompt("turn", &raw), None);
        assert_eq!(
            filter_next_prompt("turn", "use the key above").as_deref(),
            Some("use the key above")
        );
    }

    #[test]
    fn ghost_drops_a_secret_the_model_echoed() {
        let raw = format!("x {}", secret());
        assert_eq!(filter_ghost("a ", &raw), None);
    }

    #[test]
    fn chips_split_lines_strip_markers_and_keep_at_most_three() {
        let raw = "1. Yes please\n- \"No thanks\"\n* Maybe later\n\u{2022} Fourth one\n";
        assert_eq!(
            filter_chips(raw),
            vec!["Yes please", "No thanks", "Maybe later"]
        );
    }

    #[test]
    fn chips_drop_blanks_duplicates_and_long_lines() {
        let long = "z".repeat(81);
        let raw = format!("\nsame\nsame\n{long}\n  \nother\n");
        assert_eq!(filter_chips(&raw), vec!["same", "other"]);
        assert!(filter_chips("").is_empty());
        assert!(filter_chips("<think>x").is_empty());
    }

    #[test]
    fn chips_are_dropped_whole_when_any_chip_holds_a_secret() {
        let raw = format!("fine\n{}\nok", secret());
        assert!(filter_chips(&raw).is_empty());
    }

    #[test]
    fn a_dash_without_a_space_is_not_a_bullet() {
        assert_eq!(filter_chips("-1 is fine"), vec!["-1 is fine"]);
    }
}
