//! The one base the prediction engine serves, named once.
//!
//! The S1 receipt, the registry candidate and (plan 07) the offline quality result must all be
//! about this model; the tests below tie the constants to the frozen-baselines index and to the
//! committed S1 receipt so they cannot drift apart.

/// Base pin (`<hf id>@<revision>`) of the prediction model. Keyed in the frozen-baselines index.
pub const PREDICT_BASE_PIN: &str = "Qwen/Qwen3.5-0.8B@2fc06364715b967f1860aea9cf38778875588b17";

/// Size label the frozen-baselines index gives [`PREDICT_BASE_PIN`].
pub const PREDICT_BASE_SIZE: &str = "0.8B";

/// Name `vox mens serve` gives a model loaded from a `models--Org--Repo/snapshots/<rev>` path:
/// the lower-cased repo name. `None` unless the pin is exactly `Org/Repo@rev` with every part set.
#[must_use]
pub fn served_model_name_of(pin: &str) -> Option<String> {
    let (id, rev) = pin.split_once('@')?;
    let (org, repo) = id.split_once('/')?;
    let ok = |s: &str| !s.is_empty() && !s.contains(['/', '@']);
    (ok(org) && ok(repo) && ok(rev)).then(|| repo.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mens::frozen_baselines::{entry_for_pin, load_index};
    use crate::mens::predict_tier::{Receipt, S1_RECEIPT_REL};
    use std::path::{Path, PathBuf};

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    #[test]
    fn served_name_is_the_lower_cased_repo_between_slash_and_at() {
        assert_eq!(
            served_model_name_of(PREDICT_BASE_PIN).as_deref(),
            Some("qwen3.5-0.8b")
        );
        assert_eq!(
            served_model_name_of("Org/Foo-Bar@r1").as_deref(),
            Some("foo-bar")
        );
    }

    #[test]
    fn served_name_rejects_malformed_pins() {
        for bad in [
            "",
            "Qwen/Qwen3.5-0.8B",
            "Qwen/Qwen3.5-0.8B@",
            "/Qwen3.5-0.8B@rev",
            "Qwen/@rev",
            "Qwen3.5-0.8B@rev",
            "a/b/c@rev",
            "@rev",
        ] {
            assert_eq!(served_model_name_of(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_frozen_baselines_index_has_the_pin_at_the_named_size() {
        let index = load_index(&root()).expect("frozen baselines index");
        let entry = entry_for_pin(&index, PREDICT_BASE_PIN).expect("pin is frozen");
        assert_eq!(entry.size, PREDICT_BASE_SIZE);
    }

    #[test]
    fn the_s1_receipt_measured_the_pinned_base_and_serves_the_derived_name() {
        let text = std::fs::read_to_string(root().join(S1_RECEIPT_REL)).expect("S1 receipt");
        let r: Receipt = serde_json::from_str(&text).expect("receipt parses");
        assert_eq!(r.base_pin, PREDICT_BASE_PIN);
        assert_eq!(
            served_model_name_of(PREDICT_BASE_PIN).as_deref(),
            Some(r.model.as_str())
        );
    }
}
