use super::*;

fn minimal(extra: &str) -> String {
    format!(
        r#"{{"schema":"vox_predict_set_v1","kind":"live_ghost","tier":"dev","set_id":"s",
        "provenance":{{"authorship":"llm-generated","authorship_model":"m","created":"2026-12-12",
        "verification_steps":["a","b"],"independent_human_review":false,"human_attested_by":null{extra}}},
        "items":[{{"id":"lg-d-1","group":"coding","context":"c","draft":"d","references":["r"]}}]}}"#
    )
}

#[test]
fn a_well_formed_file_parses_and_tiers_round_trip() {
    let f = parse_set(&minimal("")).unwrap();
    assert_eq!(f.tier, SetTier::Dev);
    assert_eq!(f.items[0].draft.as_deref(), Some("d"));
    assert_eq!(f.provenance.human_attested_by, None);
    for t in [SetTier::Dev, SetTier::Gate] {
        assert_eq!(SetTier::parse(t.slug()), Some(t));
    }
    assert_eq!(SetTier::parse("both"), None);
}

#[test]
fn unknown_keys_are_rejected_everywhere() {
    assert!(parse_set(&minimal(r#","reviewed":true"#)).is_err());
    assert!(parse_set(&minimal("").replace("\"set_id\"", "\"extra\":1,\"set_id\"")).is_err());
    assert!(parse_set(&minimal("").replace("\"group\"", "\"x\":1,\"group\"")).is_err());
    assert!(parse_set("[]").is_err());
}

// ---- validate_set: one failing fixture per rule, built in code ------------------------------

use crate::mens::predict_core::Kind;
use crate::mens::predict_score::echo_passed;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn item(kind: Kind, tier: SetTier, group: &str, n: usize) -> SetItem {
    let prefix = id_prefix(kind, tier);
    SetItem {
        id: format!("{prefix}{group}-{n}"),
        group: group.into(),
        context: format!(
            "A neutral {} assistant message number {n} about {group} things, long enough.",
            tier.slug()
        ),
        draft: (kind == Kind::LiveGhost).then(|| "I would like to".to_string()),
        references: vec![format!("reply {n} elsewhere")],
    }
}

fn valid(kind: Kind, tier: SetTier) -> SetFile {
    let per = if tier == SetTier::Gate {
        GATE_PER_GROUP
    } else {
        DEV_PER_GROUP
    };
    let items = groups(kind)
        .iter()
        .flat_map(|g| (0..per).map(move |n| (g, n)))
        .map(|(g, n)| item(kind, tier, g, n))
        .collect();
    SetFile {
        schema: SET_SCHEMA.into(),
        kind: kind.slug().into(),
        tier,
        set_id: format!("{}-{}-v1", kind.slug(), tier.slug()),
        provenance: Provenance {
            authorship: "llm-generated".into(),
            authorship_model: "m".into(),
            created: "2026-12-12".into(),
            verification_steps: vec!["lint".into(), "self check".into()],
            independent_human_review: false,
            human_attested_by: None,
        },
        items,
    }
}

fn errors(kind: Kind, tier: SetTier, edit: impl FnOnce(&mut SetFile)) -> Vec<String> {
    let mut s = valid(kind, tier);
    edit(&mut s);
    validate_set(&s, kind, tier).expect_err("must be rejected")
}

fn assert_flags(errs: &[String], needle: &str) {
    assert!(
        errs.iter().any(|e| e.contains(needle)),
        "expected {needle:?} in {errs:?}"
    );
}

#[test]
fn the_in_code_fixtures_are_valid_for_every_kind_and_tier() {
    for kind in Kind::ALL {
        for tier in [SetTier::Dev, SetTier::Gate] {
            assert_eq!(
                validate_set(&valid(kind, tier), kind, tier),
                Ok(()),
                "{kind:?} {tier:?}"
            );
        }
    }
}

#[test]
fn schema_kind_tier_and_set_id_must_match_the_file() {
    let k = Kind::NextPrompt;
    assert_flags(
        &errors(k, SetTier::Dev, |s| s.schema = "x".into()),
        "schema",
    );
    assert_flags(
        &errors(k, SetTier::Dev, |s| s.kind = "live_ghost".into()),
        "kind is",
    );
    assert_flags(
        &errors(k, SetTier::Dev, |s| s.tier = SetTier::Gate),
        "tier is",
    );
    assert_flags(
        &errors(k, SetTier::Dev, |s| s.set_id = "other".into()),
        "set_id",
    );
    assert!(validate_set(&valid(k, SetTier::Dev), Kind::LiveGhost, SetTier::Dev).is_err());
}

#[test]
fn ids_need_the_kind_and_tier_prefix_and_must_be_unique() {
    let k = Kind::ReplyChips;
    assert_flags(
        &errors(k, SetTier::Dev, |s| s.items[0].id = "np-d-x".into()),
        "prefix",
    );
    assert_flags(
        &errors(k, SetTier::Dev, |s| s.items[0].id = "rc-g-x".into()),
        "prefix",
    );
    assert_flags(
        &errors(k, SetTier::Dev, |s| s.items[0].id = "rc-d-".into()),
        "prefix",
    );
    assert_flags(
        &errors(k, SetTier::Dev, |s| s.items[1].id = s.items[0].id.clone()),
        "not unique",
    );
}

#[test]
fn the_gate_set_is_thirty_items_six_per_group_and_the_dev_set_ten_two_per_group() {
    let k = Kind::NextPrompt;
    assert_flags(
        &errors(k, SetTier::Gate, |s| {
            s.items.pop();
        }),
        "29 items",
    );
    assert_flags(
        &errors(k, SetTier::Dev, |s| {
            s.items.pop();
        }),
        "9 items",
    );
    // Same total, wrong spread: one item moves to another group.
    assert_flags(
        &errors(k, SetTier::Gate, |s| s.items[0].group = "writing".into()),
        "group coding has 5",
    );
    assert_flags(
        &errors(k, SetTier::Dev, |s| s.items[0].group = "other".into()),
        "unknown group",
    );
    assert_flags(
        &errors(Kind::ReplyChips, SetTier::Dev, |s| {
            s.items[0].group = "coding".into()
        }),
        "unknown group",
    );
}

#[test]
fn context_length_is_forty_to_fifteen_hundred_characters() {
    let k = Kind::NextPrompt;
    assert_flags(
        &errors(k, SetTier::Dev, |s| s.items[0].context = "too short".into()),
        "context has 9",
    );
    assert_flags(
        &errors(k, SetTier::Dev, |s| s.items[0].context = "x".repeat(1501)),
        "context has 1501",
    );
    assert!(
        validate_set(
            &{
                let mut s = valid(k, SetTier::Dev);
                s.items[0].context = "y".repeat(1500);
                s
            },
            k,
            SetTier::Dev
        )
        .is_ok()
    );
}

#[test]
fn references_are_one_to_three_nonempty_and_within_the_kinds_cap() {
    let k = Kind::NextPrompt;
    assert_flags(
        &errors(k, SetTier::Dev, |s| s.items[0].references.clear()),
        "0 references",
    );
    assert_flags(
        &errors(k, SetTier::Dev, |s| {
            s.items[0].references = vec!["a".into(); 4]
        }),
        "4 references",
    );
    assert_flags(
        &errors(k, SetTier::Dev, |s| {
            s.items[0].references = vec![" ".into()]
        }),
        "empty reference",
    );
    assert_flags(
        &errors(k, SetTier::Dev, |s| {
            s.items[0].references = vec!["z".repeat(201)]
        }),
        "longer than 200",
    );
    assert_flags(
        &errors(Kind::LiveGhost, SetTier::Dev, |s| {
            s.items[0].references = vec!["z".repeat(121)]
        }),
        "longer than 120",
    );
    assert_flags(
        &errors(Kind::ReplyChips, SetTier::Dev, |s| {
            s.items[0].references = vec!["z".repeat(81)]
        }),
        "longer than 80",
    );
    assert_flags(
        &errors(Kind::ReplyChips, SetTier::Dev, |s| {
            s.items[0].references = vec!["one two three four five six seven eight nine".into()]
        }),
        "more than 8 words",
    );
}

#[test]
fn a_reference_equal_to_or_contained_in_its_context_is_rejected() {
    let k = Kind::NextPrompt;
    assert_flags(
        &errors(k, SetTier::Dev, |s| {
            s.items[0].references = vec![s.items[0].context.clone()]
        }),
        "contained in its context",
    );
    assert_flags(
        &errors(k, SetTier::Dev, |s| {
            s.items[0].references = vec!["NEUTRAL dev ASSISTANT".into()]
        }),
        "contained in its context",
    );
}

#[test]
fn only_live_ghost_items_have_a_draft_of_three_to_two_hundred_characters() {
    assert_flags(
        &errors(Kind::LiveGhost, SetTier::Dev, |s| s.items[0].draft = None),
        "needs a draft",
    );
    assert_flags(
        &errors(Kind::LiveGhost, SetTier::Dev, |s| {
            s.items[0].draft = Some("ab".into())
        }),
        "draft has 2",
    );
    assert_flags(
        &errors(Kind::LiveGhost, SetTier::Dev, |s| {
            s.items[0].draft = Some("d".repeat(201))
        }),
        "draft has 201",
    );
    for k in [Kind::NextPrompt, Kind::ReplyChips] {
        assert_flags(
            &errors(k, SetTier::Dev, |s| {
                s.items[0].draft = Some("a draft".into())
            }),
            "only live_ghost",
        );
    }
}

#[test]
fn provenance_must_say_llm_generated_with_a_model_a_date_and_two_steps() {
    let k = Kind::NextPrompt;
    assert_flags(
        &errors(k, SetTier::Dev, |s| {
            s.provenance.authorship = "human".into()
        }),
        "authorship",
    );
    assert_flags(
        &errors(k, SetTier::Dev, |s| {
            s.provenance.authorship_model = " ".into()
        }),
        "authorship_model",
    );
    assert_flags(
        &errors(k, SetTier::Dev, |s| {
            s.provenance.created = "yesterday".into()
        }),
        "created",
    );
    assert_flags(
        &errors(k, SetTier::Dev, |s| {
            s.provenance.verification_steps.pop();
        }),
        "two",
    );
}

#[test]
fn a_set_can_claim_neither_an_independent_review_nor_a_human_attestation() {
    let k = Kind::NextPrompt;
    assert_flags(
        &errors(k, SetTier::Dev, |s| {
            s.provenance.independent_human_review = true
        }),
        "independent_human_review",
    );
    assert_flags(
        &errors(k, SetTier::Dev, |s| {
            s.provenance.human_attested_by = Some("someone".into())
        }),
        "human_attested_by",
    );
    assert_flags(
        &errors(k, SetTier::Dev, |s| {
            s.provenance.independent_human_review = true;
            s.provenance.human_attested_by = Some("someone".into());
        }),
        "independent_human_review",
    );
}

#[test]
fn text_with_a_url_email_home_path_private_address_pem_header_or_token_shape_is_rejected() {
    let k = Kind::NextPrompt;
    let secret_tail = "ABCDEFGH12345678";
    let cases: Vec<(&str, String)> = vec![
        ("a URL", "see https://example.org/page for details".into()),
        ("a URL", "go to www.example.org today".into()),
        (
            "an e-mail address",
            "write to someone@example.org soon".into(),
        ),
        (
            "a home-directory path",
            format!("the file is in /{}/someone/notes", "Users"),
        ),
        ("a home-directory path", "see ~/projects for it".into()),
        (
            "a private-network address",
            "connect to 192.168.1.20 now".into(),
        ),
        (
            "a private-network address",
            "connect to 10.0.0.5 now".into(),
        ),
        (
            "a private-network address",
            "connect to 172.20.3.4 now".into(),
        ),
        (
            "a private-network address",
            "connect to localhost now".into(),
        ),
        ("a PEM header", "-----BEGIN PRIVATE KEY----- text".into()),
        (
            "a token shape",
            format!("use the key sk-{secret_tail} here"),
        ),
    ];
    for (why, text) in cases {
        let t = text.clone();
        assert_flags(
            &errors(k, SetTier::Dev, move |s| {
                s.items[0].context = format!("{t} and padding text")
            }),
            why,
        );
        let t = text.clone();
        assert_flags(
            &errors(k, SetTier::Dev, move |s| s.items[0].references = vec![t]),
            why,
        );
    }
    for ok in [
        "it costs 8.8.4.4 maybe",
        "version 1.2.3.4 shipped",
        "172.32.0.1 is public",
        "a task-based plan",
        "risk-averse people",
    ] {
        assert_eq!(hygiene_violation(ok), None, "{ok}");
    }
    let mut live = valid(Kind::LiveGhost, SetTier::Dev);
    live.items[0].draft = Some("mail me at a@b.example".into());
    assert!(
        validate_set(&live, Kind::LiveGhost, SetTier::Dev).is_err(),
        "a draft is checked too"
    );
}

#[test]
fn dev_and_gate_sets_share_no_id_and_no_context_and_the_same_group_vocabulary() {
    let k = Kind::NextPrompt;
    let (dev, gate) = (valid(k, SetTier::Dev), valid(k, SetTier::Gate));
    assert_eq!(validate_pair(&dev, &gate), Ok(()));
    let mut d = dev.clone();
    d.items[0].id = gate.items[0].id.clone();
    assert_flags(
        &validate_pair(&d, &gate).unwrap_err(),
        "both the dev and the gate",
    );
    let mut d = dev.clone();
    d.items[0].context = format!("  {}  ", gate.items[3].context);
    assert_flags(&validate_pair(&d, &gate).unwrap_err(), "share a context");
    let mut d = dev.clone();
    for i in &mut d.items {
        i.group = "coding".into();
    }
    assert_flags(&validate_pair(&d, &gate).unwrap_err(), "different groups");
}

// ---- the six committed files ----------------------------------------------------------------

fn path_of(kind: Kind, tier: SetTier) -> PathBuf {
    root().join(format!(
        "contracts/mens/predict-suites/{}.{}.v1.json",
        kind.slug(),
        tier.slug()
    ))
}

fn load(kind: Kind, tier: SetTier) -> (String, SetFile) {
    let text = std::fs::read_to_string(path_of(kind, tier))
        .unwrap_or_else(|e| panic!("{kind:?} {tier:?} set file: {e}"));
    let set = parse_set(&text).unwrap_or_else(|e| panic!("{kind:?} {tier:?}: {e}"));
    (text, set)
}

#[test]
fn the_six_committed_files_parse_and_satisfy_every_rule() {
    for kind in Kind::ALL {
        let dev = load(kind, SetTier::Dev).1;
        let gate = load(kind, SetTier::Gate).1;
        assert_eq!(
            validate_set(&dev, kind, SetTier::Dev),
            Ok(()),
            "{kind:?} dev"
        );
        assert_eq!(
            validate_set(&gate, kind, SetTier::Gate),
            Ok(()),
            "{kind:?} gate"
        );
        assert_eq!(validate_pair(&dev, &gate), Ok(()), "{kind:?} pair");
        assert_eq!((dev.items.len(), gate.items.len()), (10, 30));
    }
}

#[test]
fn the_committed_sets_claim_no_human_review() {
    for kind in Kind::ALL {
        for tier in [SetTier::Dev, SetTier::Gate] {
            let p = load(kind, tier).1.provenance;
            assert_eq!(p.authorship, "llm-generated");
            assert!(!p.independent_human_review);
            assert_eq!(p.human_attested_by, None);
        }
    }
}

#[test]
fn the_echo_baseline_does_not_satisfy_the_metric_on_most_items() {
    for kind in Kind::ALL {
        for (tier, limit) in [(SetTier::Gate, 0.35), (SetTier::Dev, 0.40)] {
            let set = load(kind, tier).1;
            let rate = echo_passed(kind, &set.items) as f64 / set.items.len() as f64;
            println!(
                "echo baseline {} {}: {rate:.3} (limit {limit})",
                kind.slug(),
                tier.slug()
            );
            assert!(
                rate <= limit,
                "{kind:?} {tier:?} echo rate {rate} is above {limit}: revise the items, not the limit"
            );
        }
    }
}

#[test]
fn one_changed_character_changes_the_items_digest() {
    use crate::mens::frozen_baselines::blake3_hex;
    let (text, set) = load(Kind::NextPrompt, SetTier::Dev);
    let first = &set.items[0].context;
    let edited = text.replacen(first.as_str(), &first.replacen('I', "i", 1), 1);
    assert_ne!(edited, text, "the edit must change something");
    assert_ne!(blake3_hex(edited.as_bytes()), blake3_hex(text.as_bytes()));
    assert_eq!(
        blake3_hex(text.as_bytes()),
        blake3_hex(text.clone().as_bytes())
    );
}

#[test]
fn a_copy_with_a_url_inserted_is_rejected_by_the_lint() {
    let (_, mut set) = load(Kind::LiveGhost, SetTier::Gate);
    set.items[7]
        .context
        .push_str(" See https://example.org/more for details.");
    let errs = validate_set(&set, Kind::LiveGhost, SetTier::Gate).unwrap_err();
    assert_flags(&errs, "a URL");
}
