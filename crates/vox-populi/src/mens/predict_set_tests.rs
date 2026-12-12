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
