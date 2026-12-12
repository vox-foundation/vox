//! Output post-filters. Model output is untrusted text that a user will see: it is cut to one
//! line where the kind is single-line, stripped of control characters, reasoning tags, echoes and
//! labels, capped, and dropped whole if a secret shape is still in it. Plain string operations
//! only (no pattern-matching dependency), so this file can move into `vox-populi` unchanged (plan 07).

const GHOST_CAP: usize = 120;
const NEXT_PROMPT_CAP: usize = 200;
const CHIP_CAP: usize = 80;
const MAX_CHIPS: usize = 3;

const THINK_OPEN: &str = "<think>";
const THINK_CLOSE: &str = "</think>";

/// Remove reasoning blocks. `None` when a block is opened and never closed (the visible text is
/// then unknowable). A lone closing tag drops everything before it.
fn strip_think(raw: &str) -> Option<String> {
    let mut text = raw.to_string();
    while let Some(open) = text.find(THINK_OPEN) {
        let after = open + THINK_OPEN.len();
        let close = text[after..].find(THINK_CLOSE)?;
        text.replace_range(open..after + close + THINK_CLOSE.len(), "");
    }
    if let Some(close) = text.rfind(THINK_CLOSE) {
        text = text[close + THINK_CLOSE.len()..].to_string();
    }
    Some(text)
}

fn without_controls(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}

fn cap_chars(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

fn first_line(s: &str) -> &str {
    s.split(['\n', '\r']).next().unwrap_or("")
}

fn strip_wrapping_quotes(s: &str) -> &str {
    let pairs = [
        ('"', '"'),
        ('\'', '\''),
        ('\u{201c}', '\u{201d}'),
        ('`', '`'),
    ];
    for (open, close) in pairs {
        if let Some(inner) = s.strip_prefix(open).and_then(|r| r.strip_suffix(close)) {
            return inner;
        }
    }
    s
}

/// Ghost-text continuation of `draft`. `None` when nothing usable is left.
#[must_use]
pub fn filter_ghost(draft: &str, raw: &str) -> Option<String> {
    let text = strip_think(raw)?;
    let line = first_line(text.trim_start_matches(['\n', '\r']));
    let mut text = without_controls(line);
    for echo in [draft, draft.trim_end()] {
        if !echo.is_empty()
            && let Some(rest) = text.strip_prefix(echo)
        {
            text = rest.to_string();
            break;
        }
    }
    let text = cap_chars(text.trim_end(), GHOST_CAP);
    let text = text.trim_end().to_string();
    if text.trim().is_empty() || text.trim() == draft.trim() || vox_redact::contains_secret(&text) {
        return None;
    }
    Some(text)
}

/// A single predicted next user message. `None` when nothing usable is left.
#[must_use]
pub fn filter_next_prompt(last_assistant_turn: &str, raw: &str) -> Option<String> {
    let text = strip_think(raw)?;
    let line = first_line(text.trim());
    let line = line.trim();
    let line = strip_wrapping_quotes(line.trim());
    let line = match line.get(..5) {
        Some(label) if label.eq_ignore_ascii_case("user:") => line[5..].trim(),
        _ => line,
    };
    let line = strip_wrapping_quotes(line.trim());
    let text = cap_chars(without_controls(line).trim(), NEXT_PROMPT_CAP);
    let text = text.trim().to_string();
    if text.is_empty() || text == last_assistant_turn.trim() || vox_redact::contains_secret(&text) {
        return None;
    }
    Some(text)
}

fn strip_list_marker(line: &str) -> &str {
    let line = line.trim();
    if let Some(rest) = line
        .strip_prefix(['-', '*', '\u{2022}'])
        .filter(|r| r.starts_with(' ') || r.starts_with('\t'))
    {
        return rest.trim();
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && digits <= 2 {
        let rest = &line[digits..];
        if let Some(after) = rest.strip_prefix(['.', ')']) {
            return after.trim();
        }
    }
    line
}

/// Up to three short reply chips. Empty when nothing usable is left.
#[must_use]
pub fn filter_chips(raw: &str) -> Vec<String> {
    let Some(text) = strip_think(raw) else {
        return Vec::new();
    };
    let mut chips: Vec<String> = Vec::new();
    for line in text.lines() {
        let chip = without_controls(strip_wrapping_quotes(strip_list_marker(line).trim()))
            .trim()
            .to_string();
        let chip = strip_wrapping_quotes(&chip).trim().to_string();
        if chip.is_empty() || chip.chars().count() > CHIP_CAP || chips.contains(&chip) {
            continue;
        }
        chips.push(chip);
        if chips.len() == MAX_CHIPS {
            break;
        }
    }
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
