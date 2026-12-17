//! The six frozen prediction sets hold only text the engine would actually send (664-07): the
//! engine's own scrubbers leave every context and draft unchanged and the secret detector finds
//! nothing in any context, draft or reference.

use std::path::{Path, PathBuf};

use vox_orchestrator_mcp::predict::context::{scrub_draft, scrub_turn};
use vox_populi::mens::predict_core::Kind;
use vox_populi::mens::predict_set::{SetFile, SetTier, parse_set, validate_pair, validate_set};

fn load(kind: Kind, tier: SetTier) -> SetFile {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../contracts/mens/predict-suites/{}.{}.v1.json",
        kind.slug(),
        tier.slug()
    ));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    parse_set(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn all() -> Vec<(Kind, SetTier, SetFile)> {
    Kind::ALL
        .into_iter()
        .flat_map(|k| [SetTier::Dev, SetTier::Gate].map(|t| (k, t, load(k, t))))
        .collect()
}

#[test]
fn the_six_files_load_through_parse_and_validate() {
    let sets = all();
    assert_eq!(sets.len(), 6);
    for (kind, tier, set) in &sets {
        assert_eq!(validate_set(set, *kind, *tier), Ok(()), "{kind:?} {tier:?}");
    }
    for kind in Kind::ALL {
        assert_eq!(
            validate_pair(&load(kind, SetTier::Dev), &load(kind, SetTier::Gate)),
            Ok(())
        );
    }
}

/// `scrub_turn` resolves the configured secrets on every call (about a second each), so each
/// set is its own test and nextest runs the six in parallel.
fn assert_unchanged_by_the_scrubbers(kind: Kind, tier: SetTier) {
    for item in &load(kind, tier).items {
        let (scrubbed, redactions) = scrub_turn(&item.context)
            .unwrap_or_else(|e| panic!("{kind:?} {tier:?} {}: {e:?}", item.id));
        assert_eq!(redactions, 0, "{} was redacted", item.id);
        assert_eq!(
            scrubbed, item.context,
            "{} is altered by scrub_turn",
            item.id
        );
        if let Some(d) = &item.draft {
            assert_eq!(&scrub_draft(d).unwrap(), d, "{} draft is altered", item.id);
        }
    }
}

macro_rules! scrub_tests {
    ($($name:ident: $kind:expr, $tier:expr;)*) => {$(
        #[test]
        fn $name() {
            assert_unchanged_by_the_scrubbers($kind, $tier);
        }
    )*};
}

scrub_tests! {
    the_engines_scrubber_leaves_next_prompt_dev_unchanged: Kind::NextPrompt, SetTier::Dev;
    the_engines_scrubber_leaves_next_prompt_gate_unchanged: Kind::NextPrompt, SetTier::Gate;
    the_engines_scrubber_leaves_live_ghost_dev_unchanged: Kind::LiveGhost, SetTier::Dev;
    the_engines_scrubber_leaves_live_ghost_gate_unchanged: Kind::LiveGhost, SetTier::Gate;
    the_engines_scrubber_leaves_reply_chips_dev_unchanged: Kind::ReplyChips, SetTier::Dev;
    the_engines_scrubber_leaves_reply_chips_gate_unchanged: Kind::ReplyChips, SetTier::Gate;
}

#[test]
fn no_context_draft_or_reference_holds_a_secret_shape() {
    for (_, _, set) in all() {
        for item in &set.items {
            let texts = std::iter::once(&item.context)
                .chain(item.draft.iter())
                .chain(item.references.iter());
            for t in texts {
                assert!(!vox_redact::contains_secret(t), "{}: {t:?}", item.id);
            }
        }
    }
}
