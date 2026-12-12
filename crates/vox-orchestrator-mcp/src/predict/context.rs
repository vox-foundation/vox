//! The text a prediction may carry out of the process: the scrubbed last assistant turn.
//!
//! Everything here fails closed: when a turn cannot be made safe the engine sends nothing.
//! Only the assistant `content` is ever read. Stored user text can hold raw `@term` tokens and
//! tool output can hold anything, so neither is an input.

use std::sync::LazyLock;

use regex::Regex;

use crate::chat_tools::chat::term_mentions::TERM_MENTION_RE;

/// Characters of the last turn kept (the tail: the end of a reply is what a next message answers).
const MAX_TURN_CHARS: usize = 1500;
/// Characters of the draft kept (the tail).
const MAX_DRAFT_CHARS: usize = 1000;
/// A turn that needed more masking than this is too sensitive to send in any form.
const MAX_REDACTIONS: usize = 8;

/// Fence info strings whose block is shell or terminal content.
const SHELL_FENCES: [&str; 7] = [
    "bash",
    "sh",
    "zsh",
    "console",
    "terminal",
    "powershell",
    "cmd",
];

/// The only conversation text a prediction request is built from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PredictContext {
    /// The last assistant turn, already scrubbed.
    pub last_turn: String,
    /// Id of the stored turn it came from.
    pub turn_id: String,
    /// How many spans redaction masked in it.
    pub redactions: usize,
}

/// A stored chat turn, borrowed from the history.
#[derive(Debug, Clone, Copy)]
pub struct TurnRef<'a> {
    pub id: &'a str,
    pub role: &'a str,
    pub content: &'a str,
}

/// Why no context could be built. Every variant means nothing is sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextRefusal {
    /// No assistant turn to answer.
    NoTurn,
    /// A secret shape survived redaction.
    SecretRemains,
    /// More than eight spans needed masking.
    TooManyRedactions,
    /// Nothing was left after scrubbing.
    EmptyAfterScrub,
}

static ENVELOPE_PAIR_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<\s*terminal_context\b.*?<\s*/\s*terminal_context\s*>|<\s*terminal_block\b.*?<\s*/\s*terminal_block\s*>")
        .expect("BUG: ENVELOPE_PAIR_RE pattern is invalid")
});
/// An opening tag with no closing partner: everything from it to the end goes.
static ENVELOPE_OPEN_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<\s*(?:terminal_context|terminal_block)\b.*")
        .expect("BUG: ENVELOPE_OPEN_RE pattern is invalid")
});
/// A closing tag with no opening partner: everything up to it goes.
static ENVELOPE_ORPHAN_CLOSE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)\A.*?<\s*/\s*(?:terminal_context|terminal_block)\s*>")
        .expect("BUG: ENVELOPE_ORPHAN_CLOSE_RE pattern is invalid")
});
static SHELL_PROMPT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:\$ |PS [A-Za-z]:\\[^>]*> |[\w.\-]+@[\w.\-]+:[^\s$#]*[$#] )")
        .expect("BUG: SHELL_PROMPT_RE pattern is invalid")
});
static CREDENTIAL_LINE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?:\[sudo\] password|enter (?:your |the )?(?:pass(?:word|phrase)|pin|otp)|\b(?:pass(?:word|wd|phrase)|api[_-]?key|secret|(?:access|auth)[_-]?token)\b[^\n]{0,24}?[=:])",
    )
    .expect("BUG: CREDENTIAL_LINE_RE pattern is invalid")
});

fn strip_envelopes(text: &str) -> String {
    let t = ENVELOPE_PAIR_RE.replace_all(text, "");
    let t = ENVELOPE_OPEN_RE.replace_all(&t, "");
    ENVELOPE_ORPHAN_CLOSE_RE.replace(&t, "").into_owned()
}

/// Remove `@term` citation tokens with the same matcher the chat path uses, keeping the
/// delimiter character the matcher consumes.
fn strip_term_mentions(text: &str) -> String {
    TERM_MENTION_RE
        .replace_all(text, |caps: &regex::Captures<'_>| {
            let whole = caps.get(0).expect("group 0");
            let token = caps.name("token").expect("token group");
            text[whole.start()..token.start()].to_string()
        })
        .into_owned()
}

fn fence_info(line: &str) -> Option<&str> {
    let t = line.trim_start();
    let rest = t.strip_prefix("```").or_else(|| t.strip_prefix("~~~"))?;
    Some(rest.trim_start_matches(['`', '~']).trim())
}

/// Drop shell-tagged fenced blocks (to the closing fence, or the end when unterminated) and
/// whole lines that are shell prompts or credential prompts.
fn drop_shell_and_credential_lines(text: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut in_shell = false;
    let mut in_other = false;
    for line in text.lines() {
        if let Some(info) = fence_info(line) {
            if in_shell {
                in_shell = false;
            } else if in_other {
                in_other = false;
                out.push(line);
            } else if info
                .split_whitespace()
                .next()
                .is_some_and(|w| SHELL_FENCES.iter().any(|s| w.eq_ignore_ascii_case(s)))
            {
                in_shell = true;
            } else {
                in_other = true;
                out.push(line);
            }
            continue;
        }
        if in_shell || SHELL_PROMPT_RE.is_match(line) || CREDENTIAL_LINE_RE.is_match(line) {
            continue;
        }
        out.push(line);
    }
    out.join("\n")
}

fn tail_chars(text: &str, max: usize) -> &str {
    let n = text.chars().count();
    match n.checked_sub(max) {
        Some(skip) if skip > 0 => {
            let at = text.char_indices().nth(skip).map_or(text.len(), |(i, _)| i);
            &text[at..]
        }
        _ => text,
    }
}

/// Mask configured secrets and secret shapes; refuse when a shape survives.
fn redact(text: &str) -> Result<(String, usize), ContextRefusal> {
    let text = vox_secrets::scrub_resolved_secrets(text);
    let (text, count) = vox_redact::redact_with_count(&text);
    if vox_redact::contains_secret(&text) {
        return Err(ContextRefusal::SecretRemains);
    }
    Ok((text, count))
}

/// Scrub one assistant turn, in the order: terminal envelopes, shell fences and prompt and
/// credential lines, `@term` tokens, configured secrets, redaction, residual check, count
/// cap, tail cap.
pub fn scrub_turn(text: &str) -> Result<(String, usize), ContextRefusal> {
    let text = strip_envelopes(text);
    let text = drop_shell_and_credential_lines(&text);
    let text = strip_term_mentions(&text);
    let (text, redactions) = redact(&text)?;
    if redactions > MAX_REDACTIONS {
        return Err(ContextRefusal::TooManyRedactions);
    }
    let kept = tail_chars(&text, MAX_TURN_CHARS).trim();
    if kept.is_empty() {
        return Err(ContextRefusal::EmptyAfterScrub);
    }
    Ok((kept.to_string(), redactions))
}

/// Scrub the user's draft for `live_ghost` (local only): masked, tail-capped, refused when a
/// secret shape survives.
pub fn scrub_draft(text: &str) -> Result<String, ContextRefusal> {
    let (masked, _) = redact(text)?;
    Ok(tail_chars(&masked, MAX_DRAFT_CHARS).to_string())
}

/// Build the context from the last assistant turn in `history`. Never reads user turns.
pub fn build_context(history: &[TurnRef<'_>]) -> Result<PredictContext, ContextRefusal> {
    let turn = history
        .iter()
        .rev()
        .find(|t| t.role == "assistant")
        .ok_or(ContextRefusal::NoTurn)?;
    let (last_turn, redactions) = scrub_turn(turn.content)?;
    Ok(PredictContext {
        last_turn,
        turn_id: turn.id.to_string(),
        redactions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;

    #[derive(serde::Deserialize)]
    struct Canary {
        turn: String,
        safe: String,
        forbidden: Vec<String>,
    }

    /// The same multi-hazard fixture the egress test sends over the wire.
    fn canary() -> Canary {
        serde_json::from_str(include_str!("../../tests/fixtures/predict_canary.json"))
            .expect("canary fixture parses")
    }

    fn turn<'a>(id: &'a str, role: &'a str, content: &'a str) -> TurnRef<'a> {
        TurnRef { id, role, content }
    }

    fn scrubbed(text: &str) -> String {
        scrub_turn(text).expect("scrubs").0
    }

    #[test]
    fn the_last_assistant_turn_is_used_with_its_id() {
        let h = [
            turn("u1", "user", "hi"),
            turn("a1", "assistant", "Here you go"),
        ];
        let c = build_context(&h).unwrap();
        assert_eq!(c.last_turn, "Here you go");
        assert_eq!(c.turn_id, "a1");
        assert_eq!(c.redactions, 0);
    }

    #[test]
    fn no_assistant_turn_means_no_context() {
        assert_eq!(build_context(&[]).unwrap_err(), ContextRefusal::NoTurn);
        let h = [turn("u1", "user", "hi"), turn("s1", "system", "sys")];
        assert_eq!(build_context(&h).unwrap_err(), ContextRefusal::NoTurn);
    }

    #[test]
    fn only_the_last_assistant_turn_is_used() {
        let c = canary();
        let h = [
            turn("a1", "assistant", &c.turn),
            turn("u2", "user", "thanks, and sk-canaryUSERTURN00000000 too"),
            turn("a3", "assistant", "A clean answer."),
        ];
        let ctx = build_context(&h).unwrap();
        assert_eq!(ctx.last_turn, "A clean answer.");
        assert_eq!(ctx.turn_id, "a3");
        for f in &c.forbidden {
            assert!(!ctx.last_turn.contains(f.as_str()), "{f}");
        }
        assert!(!ctx.last_turn.contains("USERTURN"));
    }

    #[test]
    fn terminal_envelopes_are_removed_whole_and_fail_closed_when_unterminated() {
        let paired = "Before.\n<terminal_context>\n<terminal_block id=\"1\">INNER-ONE</terminal_block>\n<terminal_block id=\"2\">INNER-TWO</terminal_block>\n</terminal_context>\nAfter.";
        let s = scrubbed(paired);
        assert!(s.contains("Before.") && s.contains("After."));
        assert!(!s.contains("INNER") && !s.contains("terminal_"));

        let open = "Before.\n<terminal_context>\n<terminal_block id=\"1\">INNER-THREE";
        assert_eq!(scrubbed(open), "Before.");

        let loose_block = "Keep.\n<TERMINAL_BLOCK id=\"9\">INNER-FOUR and the rest";
        assert_eq!(scrubbed(loose_block), "Keep.");

        let orphan_close = "TAIL-OF-OUTPUT INNER-FIVE\n</terminal_context>\nAfter.";
        let s = scrubbed(orphan_close);
        assert_eq!(s, "After.");
    }

    #[test]
    fn shell_fences_go_with_their_bodies_other_fences_stay() {
        for tag in [
            "bash",
            "sh",
            "zsh",
            "console",
            "terminal",
            "powershell",
            "cmd",
            "BASH",
            "Zsh",
        ] {
            let t = format!("Intro.\n```{tag}\nSHELL-BODY --flag\n```\nOutro.");
            let s = scrubbed(&t);
            assert!(!s.contains("SHELL-BODY"), "{tag}");
            assert!(s.contains("Intro.") && s.contains("Outro."), "{tag}");
        }
        let rust = scrubbed("Intro.\n```rust\nfn kept() {}\n```\nOutro.");
        assert!(rust.contains("fn kept() {}"));
        let unterminated = scrubbed("Intro.\n```bash\nSHELL-BODY\nand more SHELL-BODY");
        assert_eq!(unterminated, "Intro.");
    }

    #[test]
    fn prompt_and_credential_lines_are_dropped_whole() {
        let t = [
            "Keep this line.",
            "$ cargo build DROP-DOLLAR",
            "PS C:\\work\\repo> dir DROP-PS",
            "alice@box:~/src$ ls DROP-HOSTPROMPT",
            "Password: DROP-PW",
            "Enter passphrase for key: DROP-PASSPHRASE",
            "[sudo] password for alice: DROP-SUDO",
            "api_key=DROP-APIKEY",
            "secret: DROP-SECRET",
            "Keep this too.",
        ]
        .join("\n");
        let s = scrubbed(&t);
        assert_eq!(s, "Keep this line.\nKeep this too.");
    }

    #[test]
    fn term_tokens_are_removed_but_file_mentions_stay() {
        let s = scrubbed(
            "See @term then @term:3 and @term:build#2:L10-20 for details, and @terminal.rs.",
        );
        assert!(!s.contains("@term:") && !s.contains("@term "), "{s}");
        assert!(s.contains("@terminal.rs"), "{s}");
        assert!(s.starts_with("See "), "{s}");
    }

    #[test]
    fn tokens_and_emails_are_masked_and_counted() {
        let (s, n) = scrub_turn("Use sk-abcdefgh12345678 or mail bob@example.com please.").unwrap();
        assert!(
            !s.contains("sk-abcdefgh") && !s.contains("bob@example.com"),
            "{s}"
        );
        assert_eq!(n, 2);
    }

    #[test]
    fn a_secret_shape_that_survives_redaction_is_refused() {
        let t = "Clone it from https://deploy:s3cretpw@git.example.net/repo.git first.";
        assert_eq!(scrub_turn(t).unwrap_err(), ContextRefusal::SecretRemains);
    }

    #[test]
    fn more_than_eight_redactions_is_refused() {
        let nine = (0..9)
            .map(|i| format!("u{i}@example.com"))
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(
            scrub_turn(&nine).unwrap_err(),
            ContextRefusal::TooManyRedactions
        );
        let eight = (0..8)
            .map(|i| format!("u{i}@example.com"))
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(scrub_turn(&eight).unwrap().1, 8);
    }

    #[test]
    #[serial]
    #[allow(unsafe_code)]
    fn a_configured_secret_value_is_removed() {
        const VALUE: &str = "canaryconfiguredvalue9876";
        // SAFETY: serial; the guard below restores the prior state.
        unsafe { std::env::set_var("OPENROUTER_API_KEY", VALUE) };
        vox_config::snapshot::bump(&["OPENROUTER_API_KEY"]);
        let out = scrub_turn(&format!("The key is {VALUE}, keep going."));
        unsafe { std::env::remove_var("OPENROUTER_API_KEY") };
        vox_config::snapshot::bump(&["OPENROUTER_API_KEY"]);
        let (s, _) = out.unwrap();
        assert!(!s.contains(VALUE), "{s}");
        assert!(s.contains("keep going"));
    }

    #[test]
    fn the_turn_is_capped_at_1500_characters_keeping_the_tail() {
        let long = format!("{}TAIL-MARK", "é".repeat(2000));
        let s = scrubbed(&long);
        assert_eq!(s.chars().count(), 1500);
        assert!(s.ends_with("TAIL-MARK"));
        let exact = "x".repeat(1500);
        assert_eq!(scrubbed(&exact), exact);
    }

    #[test]
    fn a_turn_with_nothing_left_is_refused() {
        for t in [
            "",
            "   \n  ",
            "$ ls\nPassword: x",
            "```bash\nls\n```",
            "@term",
        ] {
            assert_eq!(
                scrub_turn(t).unwrap_err(),
                ContextRefusal::EmptyAfterScrub,
                "{t:?}"
            );
        }
    }

    #[test]
    fn a_draft_is_masked_tail_capped_and_refused_on_a_surviving_secret() {
        let d = scrub_draft("mail me at bob@example.com about it").unwrap();
        assert!(!d.contains("bob@example.com"), "{d}");
        let long = format!("{}END", "d".repeat(1500));
        let d = scrub_draft(&long).unwrap();
        assert_eq!(d.chars().count(), 1000);
        assert!(d.ends_with("END"));
        assert_eq!(
            scrub_draft("see https://deploy:s3cretpw@git.example.net/r").unwrap_err(),
            ContextRefusal::SecretRemains
        );
    }

    #[test]
    fn the_whole_pipeline_leaves_no_canary_and_keeps_the_safe_sentence() {
        let c = canary();
        let h = [turn("a1", "assistant", &c.turn)];
        let ctx = build_context(&h).unwrap();
        for f in &c.forbidden {
            assert!(
                !ctx.last_turn.contains(f.as_str()),
                "{f} leaked: {}",
                ctx.last_turn
            );
        }
        assert!(ctx.last_turn.contains(&c.safe));
        // Positive control: the fixture really is hazardous before scrubbing.
        for f in &c.forbidden {
            assert!(
                c.turn.contains(f.as_str()) || f == "terminal_block",
                "{f} not in fixture"
            );
        }
        assert!(ctx.redactions >= 3 && ctx.redactions <= 8);
    }
}
