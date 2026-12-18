//! Model-selection eval for the bundle defect review: a few labelled
//! screenshots (clean, or with one injected defect) under
//! `contracts/eval/gui-visual-review/`. A candidate model passes when it flags
//! enough injected defects without crying wolf on clean screens. Run before
//! changing the `visual_review` default in `model-defaults.v1.yaml`:
//! `gui-visual-review --eval contracts/eval/gui-visual-review/cases.v1.json --model <id>`.
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{DefectReport, parse_defect_report, prompt, review_image};

#[derive(Debug, Clone, Deserialize)]
pub struct EvalCase {
    pub file: String,
    /// "clean" or "defect".
    pub expect: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EvalSpec {
    pub min_defect_recall: f64,
    pub max_clean_false_alarms: usize,
    pub cases: Vec<EvalCase>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct EvalScore {
    pub model: String,
    pub defects_total: usize,
    pub defects_caught: usize,
    pub clean_total: usize,
    pub clean_false_alarms: usize,
    pub parse_failures: usize,
    pub cost_usd: f64,
    pub passed: bool,
}

/// A report "flags" a screen when it says fail or lists a major/critical defect.
fn flags(r: &DefectReport) -> bool {
    r.verdict == "fail"
        || r.defects
            .iter()
            .any(|d| matches!(d.severity.as_str(), "critical" | "major"))
}

/// Score per-case outcomes (`None` = call or parse failed). A failure counts
/// against the model either way: a missed defect, or a clean-screen false alarm.
pub fn score_eval(
    spec: &EvalSpec,
    model: &str,
    results: &[Option<DefectReport>],
    cost_usd: f64,
) -> EvalScore {
    let mut s = EvalScore {
        model: model.to_string(),
        cost_usd,
        ..Default::default()
    };
    for (case, res) in spec.cases.iter().zip(results) {
        let flagged = res.as_ref().map(flags);
        if res.is_none() {
            s.parse_failures += 1;
        }
        if case.expect == "defect" {
            s.defects_total += 1;
            if flagged == Some(true) {
                s.defects_caught += 1;
            }
        } else {
            s.clean_total += 1;
            if flagged != Some(false) {
                s.clean_false_alarms += 1;
            }
        }
    }
    let recall = if s.defects_total == 0 {
        1.0
    } else {
        s.defects_caught as f64 / s.defects_total as f64
    };
    s.passed =
        recall >= spec.min_defect_recall && s.clean_false_alarms <= spec.max_clean_false_alarms;
    s
}

/// Run every case through `model` with the production defect prompt. Paid:
/// one vision call per case.
pub async fn run_eval(spec_path: &Path, model: &str) -> Result<EvalScore, String> {
    let spec: EvalSpec = serde_json::from_str(
        &std::fs::read_to_string(spec_path).map_err(|e| format!("read eval spec: {e}"))?,
    )
    .map_err(|e| format!("parse eval spec: {e}"))?;
    let dir = spec_path.parent().unwrap_or(Path::new("."));
    let mut results = Vec::with_capacity(spec.cases.len());
    let mut cost = 0.0;
    for case in &spec.cases {
        let entry: super::bundle::BundleEntry = serde_json::from_value(serde_json::json!({
            "id": case.file, "surface": case.file, "state": "default",
            "viewport": "wide", "browser": "chromium", "file": case.file, "sha256": "",
        }))
        .map_err(|e| e.to_string())?;
        let res = review_image(
            &dir.join(&case.file),
            model,
            &prompt::defect_system_prompt(),
            &prompt::defect_user_prompt(&entry),
        )
        .await;
        match res {
            Ok((content, usage, _)) => {
                cost += usage.cost_usd.unwrap_or(0.0);
                results.push(parse_defect_report(&content).ok());
            }
            Err(e) => {
                eprintln!("eval: {} failed: {e}", case.file);
                results.push(None);
            }
        }
    }
    Ok(score_eval(&spec, model, &results, cost))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::visus_review::Defect;

    fn spec() -> EvalSpec {
        serde_json::from_str(
            r#"{"min_defect_recall":0.75,"max_clean_false_alarms":1,"cases":[
            {"file":"d1.png","expect":"defect"},{"file":"d2.png","expect":"defect"},
            {"file":"c1.png","expect":"clean"},{"file":"c2.png","expect":"clean"}]}"#,
        )
        .unwrap()
    }
    fn report(verdict: &str, sev: &[&str]) -> Option<DefectReport> {
        Some(DefectReport {
            score: 50,
            verdict: verdict.into(),
            defects: sev
                .iter()
                .map(|s| Defect {
                    severity: (*s).into(),
                    kind: "other".into(),
                    description: String::new(),
                    location: String::new(),
                })
                .collect(),
        })
    }

    #[test]
    fn perfect_model_passes() {
        let r = [
            report("fail", &[]),
            report("pass_with_notes", &["major"]),
            report("pass", &[]),
            report("pass", &["minor"]),
        ];
        let s = score_eval(&spec(), "m", &r, 0.01);
        assert_eq!(
            (s.defects_caught, s.clean_false_alarms, s.parse_failures),
            (2, 0, 0)
        );
        assert!(s.passed);
    }

    #[test]
    fn missed_defect_fails_recall() {
        let r = [
            report("fail", &[]),
            report("pass", &["minor"]),
            report("pass", &[]),
            report("pass", &[]),
        ];
        let s = score_eval(&spec(), "m", &r, 0.0);
        assert_eq!(s.defects_caught, 1);
        assert!(!s.passed, "1/2 recall is below 0.75");
    }

    #[test]
    fn parse_failures_count_against_the_model() {
        let r = [report("fail", &[]), report("fail", &[]), None, None];
        let s = score_eval(&spec(), "m", &r, 0.0);
        assert_eq!((s.parse_failures, s.clean_false_alarms), (2, 2));
        assert!(!s.passed, "2 clean false alarms exceed the limit of 1");
    }
}
