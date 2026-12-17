//! Tri-state verdicts and bound-input staleness (`gate_state_bound`).

use super::*;
use serde_json::json;

fn current() -> CurrentGate {
    CurrentGate {
        policy_blake3: "policy".to_string(),
        adapter_sha256: Some("adapter".to_string()),
    }
}

fn bound() -> Value {
    json!({
        "base_pin": "base@1",
        "decode_blake3": "decode",
        "scorer": { "condense": "unrecorded" },
        "suites": {
            "condense": {
                "report_blake3": "report",
                "base_blake3": "base",
                "items_blake3": "items",
                "n": 20
            }
        }
    })
}

/// A relative receipt as `eval-gate --spoke` writes it: one blocking primary row.
fn receipt(verdict: &str) -> Value {
    let mut inputs = bound();
    inputs["adapter_sha256"] = json!("adapter");
    json!({
        "schema": RECEIPT_SCHEMA,
        "policy_blake3": "policy",
        "verdict": verdict,
        "verdict_reason": "the primary says so",
        "inputs": inputs,
        "gates": [{
            "name": "rust_bench",
            "passed": verdict == "pass",
            "block": true,
            "message": "primary"
        }]
    })
}

fn read(receipt: &Value, bound: Option<&Value>) -> (GateState, String) {
    gate_state_bound(Some(receipt), &current(), bound)
}

#[test]
fn verdict_inconclusive_reads_inconclusive_with_the_receipt_reason() {
    let (state, reason) = read(&receipt("inconclusive"), Some(&bound()));
    assert_eq!(state, GateState::Inconclusive);
    assert_eq!(state.as_str(), "inconclusive");
    assert_eq!(serde_json::to_value(state).unwrap(), json!("inconclusive"));
    assert!(reason.contains("the primary says so"), "{reason}");
}

/// A one-row (rust) receipt must not fall into the two-substantive-rows rule.
#[test]
fn verdict_decides_a_one_row_receipt() {
    for (verdict, want) in [("pass", GateState::Passed), ("fail", GateState::Failed)] {
        assert_eq!(read(&receipt(verdict), None).0, want, "{verdict}");
        assert_eq!(gate_state(Some(&receipt(verdict)), &current()).0, want);
    }
}

#[test]
fn verdict_unknown_or_not_a_string_needs_re_gate() {
    assert_eq!(read(&receipt("maybe"), None).0, GateState::NeedsReGate);
    let mut r = receipt("pass");
    r["verdict"] = json!(true);
    assert_eq!(read(&r, None).0, GateState::NeedsReGate);
}

#[test]
fn bound_inputs_that_match_keep_the_verdict() {
    assert_eq!(read(&receipt("pass"), Some(&bound())).0, GateState::Passed);
}

#[test]
fn bound_change_of_any_input_needs_re_gate_and_names_it() {
    for path in [
        "base_pin",
        "decode_blake3",
        "scorer.condense",
        "suites.condense.report_blake3",
        "suites.condense.base_blake3",
        "suites.condense.items_blake3",
        "suites.condense.n",
    ] {
        let mut changed = bound();
        let pointer = format!("/{}", path.replace('.', "/"));
        *changed.pointer_mut(&pointer).unwrap() = json!("changed");
        // A recorded pass must not survive: staleness is read before the verdict.
        let (state, reason) = read(&receipt("pass"), Some(&changed));
        assert_eq!(state, GateState::NeedsReGate, "{path}");
        assert!(reason.contains(path), "{path}: {reason}");
    }
}

#[test]
fn bound_key_absent_from_the_receipt_needs_re_gate() {
    let mut r = receipt("pass");
    r["inputs"].as_object_mut().unwrap().remove("scorer");
    let (state, reason) = read(&r, Some(&bound()));
    assert_eq!(state, GateState::NeedsReGate);
    assert!(reason.contains("scorer"), "{reason}");

    // An empty object still requires the key to be there.
    let empty = json!({ "scorer": {} });
    assert_eq!(read(&r, Some(&empty)).0, GateState::NeedsReGate);

    r.as_object_mut().unwrap().remove("inputs");
    assert_eq!(read(&r, Some(&bound())).0, GateState::NeedsReGate);
}

#[test]
fn bound_difference_is_the_first_dotted_path() {
    let mut changed = bound();
    changed["suites"]["condense"]["items_blake3"] = json!("new");
    assert_eq!(
        first_bound_difference(&bound(), &changed).as_deref(),
        Some("suites.condense.items_blake3")
    );
    assert_eq!(first_bound_difference(&bound(), &bound()), None);
}

#[test]
fn bound_check_does_not_replace_the_policy_and_adapter_checks() {
    let mut r = receipt("pass");
    r["policy_blake3"] = json!("old");
    let (state, reason) = read(&r, Some(&bound()));
    assert_eq!(state, GateState::NeedsReGate);
    assert!(reason.contains("policy_blake3 differs"), "{reason}");

    let mut r = receipt("pass");
    r["inputs"]["adapter_sha256"] = json!("old");
    let (state, reason) = read(&r, Some(&bound()));
    assert_eq!(state, GateState::NeedsReGate);
    assert!(reason.contains("adapter_sha256 differs"), "{reason}");
}
