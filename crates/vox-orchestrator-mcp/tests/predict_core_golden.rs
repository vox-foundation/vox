//! Move-safety goldens (664-07): the prompt text and the three output filters are recorded here
//! byte for byte, against the code as it was before it moved into `vox_populi::mens::predict_core`.
//! They pass before and after the move, which is the proof that delegating changed no behavior.
//! The wording constants were updated once, in 664-08, when the prompts were frozen after two
//! dev-set rounds; the layout (three messages, the draft only in the last) is unchanged.

use vox_orchestrator_mcp::predict::PredictKind;
use vox_orchestrator_mcp::predict::context::PredictContext;
use vox_orchestrator_mcp::predict::filter::{filter_chips, filter_ghost, filter_next_prompt};
use vox_orchestrator_mcp::predict::messages::build_messages;

const SYSTEM: &str = "You help a person write the next message in a chat with an AI assistant. \
You are shown the assistant's last message. The person is the user, never the assistant: \
write only what the person would type. Reply with the requested text only: no quotes, \
no labels, no commentary.";

fn ctx(text: &str) -> PredictContext {
    PredictContext {
        last_turn: text.into(),
        turn_id: "t1".into(),
        redactions: 0,
    }
}

fn wire(kind: PredictKind, draft: Option<&str>) -> Vec<(String, String)> {
    build_messages(kind, &ctx("Here is the plan.\nSecond line."), draft)
        .into_iter()
        .map(|m| (m.role, m.content))
        .collect()
}

#[test]
fn golden_messages_for_every_kind() {
    let context = "The assistant's last message:\nHere is the plan.\nSecond line.".to_string();
    let expect = |instruction: &str| {
        vec![
            ("system".to_string(), SYSTEM.to_string()),
            ("user".to_string(), context.clone()),
            ("user".to_string(), instruction.to_string()),
        ]
    };
    assert_eq!(
        wire(PredictKind::NextPrompt, None),
        expect(
            "Write the single most likely next message the person would send back to the assistant. Ask for the one concrete next thing, using words from the assistant's message. One sentence."
        )
    );
    assert_eq!(
        wire(PredictKind::ReplyChips, Some("ignored")),
        expect(
            "Write three different short replies the person could send, one per line, at most eight words each."
        )
    );
    assert_eq!(
        wire(PredictKind::LiveGhost, Some("let me ")),
        expect(
            "The person is typing a message and has written this so far:\nlet me \nWrite the words that come next. Begin with the very next word; never begin with words that are already written."
        )
    );
    assert_eq!(
        wire(PredictKind::LiveGhost, None)[2].1,
        "The person is typing a message and has written this so far:\n\nWrite the words that come next. Begin with the very next word; never begin with words that are already written."
    );
    // A draft containing the template marker is inserted verbatim, once.
    assert_eq!(
        wire(PredictKind::LiveGhost, Some("{draft} x"))[2].1,
        "The person is typing a message and has written this so far:\n{draft} x\nWrite the words that come next. Begin with the very next word; never begin with words that are already written."
    );
}

#[test]
fn golden_ghost_filter_table() {
    let long = "x".repeat(300);
    let cases: Vec<(&str, String, Option<String>)> = vec![
        (
            "let me ",
            "let me think about it  ".into(),
            Some("think about it".into()),
        ),
        ("let me", "let me think".into(), Some(" think".into())),
        ("a ", "b\u{7}c\nsecond line".into(), Some("bc".into())),
        ("a", long, Some("x".repeat(120))),
        (
            "a ",
            "<think>hmm\nmore</think>go on".into(),
            Some("go on".into()),
        ),
        ("a ", "<think>never closed ok".into(), None),
        (
            "a ",
            "reasoning here</think>real".into(),
            Some("real".into()),
        ),
        ("hello", "".into(), None),
        ("hello", "   ".into(), None),
        ("hello", "hello".into(), None),
        ("hello", "<think>x</think>".into(), None),
        ("hello", " hello".into(), None),
        ("a ", "\n\nfirst\nsecond".into(), Some("first".into())),
        (
            "go",
            "go ahead and run".into(),
            Some(" ahead and run".into()),
        ),
        ("", "plain text".into(), Some("plain text".into())),
        (
            "a ",
            ["x ", "sk-proj-", "FilterSecretToken1234567890abcdef"].concat(),
            None,
        ),
    ];
    for (draft, raw, want) in cases {
        assert_eq!(
            filter_ghost(draft, &raw),
            want,
            "draft {draft:?} raw {raw:?}"
        );
    }
}

#[test]
fn golden_next_prompt_filter_table() {
    let long = "y".repeat(400);
    let cases: Vec<(&str, String, Option<String>)> = vec![
        (
            "turn",
            "\"Run the tests\"".into(),
            Some("Run the tests".into()),
        ),
        (
            "turn",
            "User: Run the tests".into(),
            Some("Run the tests".into()),
        ),
        (
            "turn",
            "user: \"Run the tests\"\nextra".into(),
            Some("Run the tests".into()),
        ),
        ("turn", long, Some("y".repeat(200))),
        ("turn", "  \n".into(), None),
        ("The plan is ready.", "The plan is ready.".into(), None),
        ("The plan is ready.", "  The plan is ready.  ".into(), None),
        ("turn", "<think>unterminated".into(), None),
        (
            "turn",
            "\u{201c}Smart quotes\u{201d}".into(),
            Some("Smart quotes".into()),
        ),
        ("turn", "`code`".into(), Some("code".into())),
        ("turn", "USER:   hi there".into(), Some("hi there".into())),
        (
            "turn",
            "use the key above".into(),
            Some("use the key above".into()),
        ),
        (
            "turn",
            ["use key ", "sk-proj-", "FilterSecretToken1234567890abcdef"].concat(),
            None,
        ),
        (
            "turn",
            "<think>a</think>\n\nNext thing".into(),
            Some("Next thing".into()),
        ),
    ];
    for (turn, raw, want) in cases {
        assert_eq!(
            filter_next_prompt(turn, &raw),
            want,
            "turn {turn:?} raw {raw:?}"
        );
    }
}

#[test]
fn golden_chips_filter_table() {
    let long = "z".repeat(81);
    let ok80 = "w".repeat(80);
    let v = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(
        filter_chips("1. Yes please\n- \"No thanks\"\n* Maybe later\n\u{2022} Fourth one\n"),
        v(&["Yes please", "No thanks", "Maybe later"])
    );
    assert_eq!(
        filter_chips(&format!("\nsame\nsame\n{long}\n  \nother\n")),
        v(&["same", "other"])
    );
    assert_eq!(filter_chips(&format!("{ok80}\n")), vec![ok80]);
    assert!(filter_chips("").is_empty());
    assert!(filter_chips("<think>x").is_empty());
    assert_eq!(
        filter_chips(&format!(
            "fine\n{}{}\nok",
            "sk-proj-", "FilterSecretToken1234567890abcdef"
        )),
        Vec::<String>::new()
    );
    assert_eq!(filter_chips("-1 is fine"), v(&["-1 is fine"]));
    assert_eq!(
        filter_chips("2) Two\n10. Ten\n123. kept"),
        v(&["Two", "Ten", "123. kept"])
    );
    assert_eq!(filter_chips("<think>r</think>\nA\nB"), v(&["A", "B"]));
    assert_eq!(filter_chips("a\r\nb\r\nc\r\nd"), v(&["a", "b", "c"]));
}
