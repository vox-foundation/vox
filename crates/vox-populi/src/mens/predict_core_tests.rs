use super::*;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn secret() -> String {
    ["sk-proj-", "FilterSecretToken1234567890abcdef"].concat()
}

#[test]
fn kinds_have_the_engine_slugs_order_and_caps() {
    let slugs: Vec<_> = Kind::ALL.iter().map(|k| k.slug()).collect();
    assert_eq!(slugs, ["next_prompt", "live_ghost", "reply_chips"]);
    for (i, k) in Kind::ALL.into_iter().enumerate() {
        assert_eq!(Kind::parse(k.slug()), Some(k));
        assert_eq!(k.index(), i);
    }
    assert_eq!(Kind::parse("NextPrompt"), None);
    assert_eq!(Kind::parse(""), None);
    assert_eq!(Kind::NextPrompt.max_output_tokens(), 48);
    assert_eq!(Kind::LiveGhost.max_output_tokens(), 24);
    assert_eq!(Kind::ReplyChips.max_output_tokens(), 48);
    assert!(Kind::NextPrompt.single_line() && Kind::LiveGhost.single_line());
    assert!(!Kind::ReplyChips.single_line());
}

#[test]
fn the_embedded_prompts_parse_and_are_bound_by_their_file_digest() {
    let p = parse_prompts(PROMPTS_JSON).expect("embedded prompts are valid");
    assert_eq!(p.schema, PROMPTS_SCHEMA);
    let bytes = std::fs::read(root().join("contracts/mens/predict-prompts.v1.json")).unwrap();
    assert_eq!(bytes, PROMPTS_JSON.as_bytes());
    assert_eq!(prompts_blake3(), blake3_hex(&bytes));
}

#[test]
fn prompts_are_parsed_strictly() {
    let good: serde_json::Value = serde_json::from_str(PROMPTS_JSON).unwrap();
    let with = |f: &dyn Fn(&mut serde_json::Value)| {
        let mut v = good.clone();
        f(&mut v);
        parse_prompts(&v.to_string())
    };
    assert!(with(&|v| v["extra"] = 1.into()).is_err(), "unknown key");
    assert!(
        with(&|v| v["schema"] = "other".into()).is_err(),
        "schema id"
    );
    assert!(with(&|v| v["system"] = " ".into()).is_err(), "empty text");
    assert!(with(&|v| v["instructions"]["live_ghost"] = "no marker".into()).is_err());
    assert!(
        with(&|v| v["instructions"]["live_ghost"] = "{draft} {draft}".into()).is_err(),
        "marker twice"
    );
    assert!(
        with(&|v| v["instructions"]["next_prompt"] = "x {draft}".into()).is_err(),
        "marker in another instruction"
    );
    assert!(parse_prompts("not json").is_err());
}

#[test]
fn messages_are_system_context_instruction_with_the_draft_only_last() {
    let m = build_messages(Kind::LiveGhost, "Here is the plan.", Some("DRAFT-XYZ"));
    let roles: Vec<_> = m.iter().map(|x| x.role).collect();
    assert_eq!(roles, ["system", "user", "user"]);
    assert!(m[1].content.ends_with("Here is the plan."));
    assert!(m[2].content.contains("DRAFT-XYZ"));
    assert!(!m[0].content.contains("DRAFT-XYZ") && !m[1].content.contains("DRAFT-XYZ"));
    for kind in [Kind::NextPrompt, Kind::ReplyChips] {
        for msg in build_messages(kind, "c", Some("DRAFT-XYZ")) {
            assert!(
                !msg.content.contains("DRAFT-XYZ"),
                "{kind:?} ignores a draft"
            );
        }
    }
}

#[test]
fn builds_that_differ_only_in_the_draft_share_the_first_two_messages_byte_for_byte() {
    let base = build_messages(Kind::NextPrompt, "ctx", None);
    for (kind, draft) in [
        (Kind::ReplyChips, None),
        (Kind::LiveGhost, Some("let me ")),
        (Kind::LiveGhost, Some("something else entirely")),
    ] {
        let m = build_messages(kind, "ctx", draft);
        assert_eq!(m[..2], base[..2], "{kind:?}");
        assert_ne!(m[2].content, base[2].content);
    }
}

#[test]
fn a_draft_holding_the_marker_is_inserted_verbatim_once() {
    let m = build_messages(Kind::LiveGhost, "c", Some("{draft} x"));
    assert_eq!(m[2].content.matches("{draft} x").count(), 1);
    assert_eq!(m[2].content.matches("{draft}").count(), 1);
}

// ---- filters (the plan 04 expectations, minus the secret check that stays in the MCP wrapper) ----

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
fn ghost_cuts_at_the_first_line_drops_controls_and_caps_at_120() {
    assert_eq!(
        filter_ghost("a ", "b\u{7}c\nsecond line").as_deref(),
        Some("bc")
    );
    assert_eq!(
        filter_ghost("a", &"x".repeat(300)).unwrap().chars().count(),
        120
    );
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
    // The echo strip misses a leading space, so only the equality rule catches this one.
    assert_eq!(filter_ghost("hello", " hello"), None);
    assert_eq!(filter_ghost("hello there", "  hello there "), None);
}

#[test]
fn next_prompt_strips_quotes_and_a_user_label_and_caps_at_200() {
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
    assert_eq!(
        filter_next_prompt("turn", &"y".repeat(400))
            .unwrap()
            .chars()
            .count(),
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
fn chips_split_lines_strip_markers_and_keep_at_most_three() {
    let raw = "1. Yes please\n- \"No thanks\"\n* Maybe later\n\u{2022} Fourth one\n";
    assert_eq!(
        filter_chips(raw),
        vec!["Yes please", "No thanks", "Maybe later"]
    );
}

#[test]
fn chips_drop_blanks_duplicates_and_long_lines() {
    let raw = format!("\nsame\nsame\n{}\n  \nother\n", "z".repeat(81));
    assert_eq!(filter_chips(&raw), vec!["same", "other"]);
    assert!(filter_chips("").is_empty());
    assert!(filter_chips("<think>x").is_empty());
    assert_eq!(filter_chips("-1 is fine"), vec!["-1 is fine"]);
}

#[test]
fn the_shared_filters_do_no_secret_check_that_stays_in_the_engine_wrapper() {
    let raw = format!("use key {}", secret());
    assert!(filter_next_prompt("turn", &raw).is_some());
    assert!(filter_ghost("a ", &raw).is_some());
    assert_eq!(filter_chips(&raw).len(), 1);
}

#[test]
fn apply_filter_dispatches_per_kind() {
    assert_eq!(
        apply_filter(Kind::LiveGhost, "c", Some("a "), "a b"),
        vec!["b"]
    );
    assert_eq!(apply_filter(Kind::LiveGhost, "c", None, "x"), vec!["x"]);
    assert_eq!(
        apply_filter(Kind::NextPrompt, "c", None, "\"go\"\nmore"),
        vec!["go"]
    );
    assert_eq!(
        apply_filter(Kind::ReplyChips, "c", None, "a\nb"),
        vec!["a", "b"]
    );
    assert!(apply_filter(Kind::NextPrompt, "c", None, "").is_empty());
}

// ---- echo baseline ----

#[test]
fn the_echo_is_the_last_sentence_for_single_line_kinds() {
    let ctx = "First thing. Second thing! Third thing?";
    assert_eq!(
        echo_prediction(Kind::NextPrompt, ctx, None),
        vec!["Third thing?"]
    );
    assert_eq!(
        echo_prediction(Kind::LiveGhost, ctx, Some("zzz")),
        vec!["Third thing?"]
    );
}

#[test]
fn the_echo_is_the_last_three_sentences_as_chips() {
    let ctx = "One. Two. Three. Four.";
    assert_eq!(
        echo_prediction(Kind::ReplyChips, ctx, None),
        vec!["Two.", "Three.", "Four."]
    );
    assert_eq!(
        echo_prediction(Kind::ReplyChips, "Only.", None),
        vec!["Only."]
    );
    assert!(echo_prediction(Kind::ReplyChips, "", None).is_empty());
}

#[test]
fn the_echo_goes_through_the_same_filter_so_a_single_sentence_context_echoes_to_nothing() {
    assert!(echo_prediction(Kind::NextPrompt, "Just one sentence here.", None).is_empty());
    let long = format!("{}.", "w".repeat(500));
    let e = echo_prediction(Kind::LiveGhost, &format!("Intro. {long}"), Some("q"));
    assert_eq!(e[0].chars().count(), 120);
}

// ---- caps digest and the behavior pin ----

#[test]
fn caps_text_lists_every_kind_with_its_token_cap_char_cap_and_item_count() {
    let t = caps_text();
    assert_eq!(
        t,
        "next_prompt tokens=48 chars=200 items=1\n\
         live_ghost tokens=24 chars=120 items=1\n\
         reply_chips tokens=48 chars=80 items=3\n"
    );
    assert_eq!(caps_blake3(), blake3_hex(t.as_bytes()));
    assert_eq!(
        Kind::ALL.len(),
        t.lines().count(),
        "extend caps_text with a new kind"
    );
}

/// One digest over the filters' outputs for a fixed golden table and over the layout of
/// `build_messages` (number and roles of the messages, which one holds the context and which the
/// draft). The wording of the system and instruction texts is excluded: `prompts_blake3` binds it.
fn behavior_digest() -> String {
    let mut t = String::new();
    let long = "x".repeat(300);
    for (d, raw) in [
        ("let me ", "let me think about it  "),
        ("a ", "b\u{7}c\nsecond line"),
        ("a ", "<think>hmm\nmore</think>go on"),
        ("a ", "<think>open"),
        ("hello", "hello"),
        ("a", long.as_str()),
        ("go", "go ahead"),
    ] {
        t.push_str(&format!("g|{d}|{raw}=>{:?}\n", filter_ghost(d, raw)));
    }
    for (c, raw) in [
        ("turn", "\"Run the tests\""),
        ("turn", "user: \"Run it\"\nextra"),
        ("The plan.", "The plan."),
        ("turn", long.as_str()),
        ("turn", "<think>x"),
        ("turn", "\u{201c}Smart\u{201d}"),
    ] {
        t.push_str(&format!("n|{c}|{raw}=>{:?}\n", filter_next_prompt(c, raw)));
    }
    let chips_in = [
        "1. Yes please\n- \"No thanks\"\n* Maybe later\n\u{2022} Fourth one",
        "same\nsame\nother",
        "-1 is fine",
        "2) Two\n10. Ten",
        "<think>r</think>\nA\nB",
    ];
    for raw in chips_in {
        t.push_str(&format!("c|{raw}=>{:?}\n", filter_chips(raw)));
    }
    for kind in Kind::ALL {
        let m = build_messages(kind, "CTX-SENTINEL", Some("DRAFT-SENTINEL"));
        t.push_str(&format!("m|{}|{}", kind.slug(), m.len()));
        for x in &m {
            t.push_str(&format!(
                "|{}:{}{}",
                x.role,
                u8::from(x.content.contains("CTX-SENTINEL")),
                u8::from(x.content.contains("DRAFT-SENTINEL"))
            ));
        }
        t.push('\n');
    }
    blake3_hex(t.as_bytes())
}

/// `(LOGIC_VERSION, digest)`. A filter or message-layout change changes the digest: bump
/// `LOGIC_VERSION`, update this pair, and re-record plan 08's offline results.
const PINNED_BEHAVIOR: (u32, &str) = (
    1,
    "91c9216e5f589da63bfc1f4ec67df25d601e14c1840683c694b3f0704f5faaaf",
);

#[test]
fn behavior_pin_a_behavior_change_must_come_with_a_logic_version_bump() {
    let digest = behavior_digest();
    assert_eq!(
        (LOGIC_VERSION, digest.as_str()),
        PINNED_BEHAVIOR,
        "prompt-core or filter behavior changed (or LOGIC_VERSION did) without the pin: bump \
         LOGIC_VERSION, update PINNED_BEHAVIOR to ({LOGIC_VERSION}, {digest:?}) and re-record the \
         offline results in plan 08"
    );
}
