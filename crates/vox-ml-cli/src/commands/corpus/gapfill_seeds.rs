//! Distinct, compiler- and harness-verified gap-fill seed bank & teacher briefs (`GAP-01..04`).
//!
//! Zero benchmark manifest imports; every executable problem carries a real
//! `fn __vox_eval_harness() to str` and an anti-tautology `wrong_stub` verified by
//! `vox_corpus::corpus::v7::harness_oracle::verify_with_wrong_stub_rejection`.

#[path = "gapfill_seeds/adt_fsm_surfaces.rs"]
mod adt_fsm_surfaces;
#[path = "gapfill_seeds/algos_ds.rs"]
mod algos_ds;
#[path = "gapfill_seeds/briefs.rs"]
mod briefs;
#[path = "gapfill_seeds/strings_grid.rs"]
mod strings_grid;
#[path = "gapfill_seeds/traces_math.rs"]
mod traces_math;

use anyhow::{Result, bail};
use vox_compiler::eval::{Interpreter, value::VoxValue};
use vox_compiler::pipeline::run_frontend_str;
use vox_corpus::corpus::v7::{
    V7CorpusRow, classify_construct_tags, extract_vox_code, normalize_jsonl_row,
    verify_with_scaffolding, verify_with_wrong_stub_rejection, with_oracle_stack,
};

pub use briefs::{BriefMode, DistillBrief, load_distill_briefs};
pub use traces_math::{generate_verified_math_replay, generate_verified_vox_traces};

/// One genuinely distinct gap-fill problem specification (`1` unique problem per seed).
#[derive(Debug, Clone)]
pub struct GapfillSeed {
    pub id: String,
    pub category: String,
    pub spec_prose: String,
    pub signature: String,
    pub reference_vox: String,
    pub test_harness: Option<String>,
    pub wrong_stub: Option<String>,
    pub think_plan: Option<String>,
    pub emit_think_bridge: bool,
    pub difficulty: u8,
}

impl GapfillSeed {
    #[must_use]
    pub fn format_prompt(&self, think_bridge: bool) -> String {
        if think_bridge {
            format!(
                "Plan the invariants and edge cases step by step inside `<think>...</think>`, then emit valid Vox code implementing:\n\n{}\n\nRequired declarations/signatures:\n{}",
                self.spec_prose, self.signature
            )
        } else {
            format!(
                "Implement in Vox:\n\n{}\n\nRequired declarations/signatures:\n{}",
                self.spec_prose, self.signature
            )
        }
    }

    pub fn verify_self(&self) -> Result<()> {
        if let (Some(harness), Some(wrong)) = (&self.test_harness, &self.wrong_stub) {
            let anti = verify_with_wrong_stub_rejection(&self.reference_vox, harness, wrong);
            if !anti.valid {
                bail!(
                    "gapfill seed `{}` failed anti-tautology oracle: {:?}",
                    self.id,
                    anti.failure_reason
                );
            }
        } else {
            let prompt = self.format_prompt(false);
            let v = verify_with_scaffolding(
                &prompt,
                &self.reference_vox,
                Some(&self.category),
                self.test_harness.as_deref(),
            );
            if !v.pass {
                bail!(
                    "gapfill seed `{}` failed surface oracle: {:?}",
                    self.id,
                    v.error
                );
            }
        }
        if let Some(plan) = &self.think_plan {
            let think_toks = (plan.len() * 10).div_ceil(32);
            if think_toks == 0 || think_toks > 384 {
                bail!(
                    "gapfill seed `{}` think_plan tokens {think_toks} outside 1..=384",
                    self.id
                );
            }
        }
        Ok(())
    }

    pub fn to_v7_row(&self, think_bridge: bool) -> Result<V7CorpusRow> {
        self.verify_self()?;
        let prompt = self.format_prompt(think_bridge);
        let (response, response_mode, id_suffix) = if think_bridge {
            let plan = self
                .think_plan
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("seed `{}` lacks think_plan", self.id))?;
            (
                format!(
                    "<think>\n{}\n</think>\n\n{}",
                    plan.trim(),
                    self.reference_vox.trim()
                ),
                "reasoning_trace",
                "_think_bridge",
            )
        } else {
            (self.reference_vox.trim().to_string(), "code_only", "")
        };
        let line = serde_json::json!({
            "id": format!("{}{}", self.id, id_suffix),
            "prompt": prompt,
            "response": response,
            "category": self.category,
            "origin": if think_bridge { "v96_think_vox_bridge" } else { "v96_verified_gapfill" },
            "source": format!("v96_gapfill/{}.vox", self.id),
            "lane": "vox_codegen",
            "response_mode": response_mode,
            "task_family": if think_bridge { "vox_think_codegen" } else { "vox_codegen" },
            "difficulty": self.difficulty,
            "rating": 5,
            "test_harness": self.test_harness,
        })
        .to_string();
        normalize_jsonl_row(&line, "v96_verified_gapfill")
            .map_err(|e| anyhow::anyhow!(e))?
            .ok_or_else(|| anyhow::anyhow!("normalized empty row for `{}`", self.id))
    }
}

/// Evaluate `fn main() to int` in-process on the 16 MiB stack to verify `<think>` program traces.
pub fn evaluate_vox_main_int(vox_program: &str) -> Result<i64> {
    with_oracle_stack(|| {
        let res = run_frontend_str(vox_program, "v7_trace_prog.vox")
            .map_err(|e| anyhow::anyhow!("parse error: {e}"))?;
        if res.has_errors() {
            bail!(
                "typecheck failed: {:?}",
                res.diagnostics.first().map(|d| &d.message)
            );
        }
        let mut interp = Interpreter::new(100_000);
        interp.max_eval_depth = 96;
        interp.max_string_bytes = Some(1_048_576);
        interp
            .run_module(&res.hir)
            .map_err(|e| anyhow::anyhow!("module init failed: {e:?}"))?;
        match interp.call("main", vec![]) {
            Ok(VoxValue::Int(n)) => Ok(n),
            Ok(other) => bail!("expected Int return from main(), got {other:?}"),
            Err(e) => bail!("main() eval failed: {e:?}"),
        }
    })
}

#[must_use]
pub fn synthesize_fallback_wrong_stub(vox_code: &str) -> Option<String> {
    let mut prefix_types = Vec::new();
    let mut last_fn_head: Option<String> = None;
    let mut lines = vox_code.lines().peekable();
    while let Some(line) = lines.next() {
        let t = line.trim();
        if t.starts_with("type ") {
            let mut block = line.to_string();
            if t.contains('{') && !t.contains('}') {
                for nxt in lines.by_ref() {
                    block.push('\n');
                    block.push_str(nxt);
                    if nxt.trim() == "}" {
                        break;
                    }
                }
            } else {
                while let Some(&nxt) = lines.peek() {
                    if nxt.trim_start().starts_with('|') {
                        block.push('\n');
                        block.push_str(lines.next().unwrap());
                    } else {
                        break;
                    }
                }
            }
            prefix_types.push(block);
        } else if ["fn ", "query ", "mutation ", "server "]
            .iter()
            .any(|k| t.starts_with(k))
            && t.contains(" to ")
        {
            let head = t.trim_end_matches('{').trim().to_string();
            if !head.contains("__vox_eval_harness") {
                last_fn_head = Some(head);
            }
        }
    }
    let head = last_fn_head?;
    let (_, ret_raw) = head.rsplit_once(" to ")?;
    let ret = ret_raw.trim();
    let wrong_val = match ret {
        "int" => "-9876543",
        "bool" => "false",
        "str" => "\"__vox_wrong_val__\"",
        "float" => "-9876.5",
        _ if ret.starts_with("list[") => "[]",
        _ if ret.starts_with("Option[") => "None",
        _ if ret.starts_with("Result[") => "Error(\"__wrong__\")",
        _ => return None,
    };
    let mut out = prefix_types.join("\n\n");
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    out.push_str(&format!("{head} {{\n    return {wrong_val}\n}}"));
    Some(out)
}

pub fn build_real_compiler_repair_row(
    id: &str,
    broken_vox: &str,
    fixed_vox: &str,
    test_harness: Option<&str>,
    source_tag: &str,
) -> Result<V7CorpusRow> {
    let real_diags = capture_real_vox_diagnostics(broken_vox)?;
    if real_diags.is_empty() {
        bail!("repair candidate `{id}` unexpectedly compiled with 0 diagnostics");
    }
    let prompt = format!(
        "This Vox code fails `vox check`. The compiler reports:\n{}\n\nFix the error and return only valid, compiling Vox code.\n\n```vox\n{}\n```",
        real_diags
            .iter()
            .take(3)
            .map(|d| format!("- {d}"))
            .collect::<Vec<_>>()
            .join("\n"),
        broken_vox.trim()
    );
    let v = verify_with_scaffolding(&prompt, fixed_vox, Some("error_correction"), test_harness);
    if !v.pass {
        bail!("repair `{id}` fixed_vox failed oracle: {:?}", v.error);
    }
    let mut row = normalize_jsonl_row(
        &serde_json::json!({
            "id": id,
            "prompt": prompt,
            "response": fixed_vox.trim(),
            "category": "error_correction",
            "origin": "vox.repair_trace",
            "source": source_tag,
            "lane": "vox_codegen",
            "response_mode": "code_only",
            "task_family": "error_correction",
            "difficulty": 5,
            "rating": 5,
            "test_harness": test_harness,
        })
        .to_string(),
        "vox.repair_trace",
    )
    .map_err(|e| anyhow::anyhow!(e))?
    .ok_or_else(|| anyhow::anyhow!("empty repair row `{id}`"))?;
    row.construct_tags = classify_construct_tags(
        "error_correction",
        "error_correction",
        &row.prompt,
        &row.response,
    );
    Ok(row)
}

pub fn capture_real_vox_diagnostics(broken_vox: &str) -> Result<Vec<String>> {
    with_oracle_stack(|| match run_frontend_str(broken_vox, "broken.vox") {
        Err(parse_err) => Ok(parse_err
            .to_string()
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect()),
        Ok(res) => Ok(res
            .diagnostics
            .iter()
            .filter(|d| {
                format!("{:?}", d.severity)
                    .to_ascii_lowercase()
                    .contains("error")
            })
            .map(|d| match &d.code {
                Some(c) => format!("[{c}] {}", d.message),
                None => d.message.clone(),
            })
            .collect()),
    })
}

#[must_use]
pub fn generate_real_funnel_repairs(clean_pool: &[V7CorpusRow], limit: usize) -> Vec<V7CorpusRow> {
    let mut out = Vec::new();
    for (idx, row) in clean_pool.iter().enumerate() {
        if out.len() >= limit {
            break;
        }
        if row.response_mode != "code_only" || row.category == "error_correction" {
            continue;
        }
        let clean = extract_vox_code(&row.response);
        if clean.len() < 45
            || clean.len() > 900
            || row.prompt.contains("The file already defines:")
            || !verify_with_scaffolding(&row.prompt, &clean, None, row.test_harness.as_deref()).pass
        {
            continue;
        }
        let mutated = match idx % 6 {
            0 if clean.contains(") to ") => Some(clean.replacen(") to ", ") -> ", 1)),
            1 if clean.contains(".unwrap()") => Some(clean.replacen(".unwrap()", "", 1)),
            2 if clean.contains("let mut ") => Some(clean.replacen("let mut ", "let ", 1)),
            3 if clean.contains(" and ") => Some(clean.replacen(" and ", " && ", 1)),
            4 if clean.starts_with("query ") => Some(clean.replacen("query ", "@query\nfn ", 1)),
            _ if clean.ends_with('}') => Some(clean[..clean.len() - 1].to_string()),
            _ => None,
        };
        let Some(broken) = mutated else { continue };
        if let Ok(rep) = build_real_compiler_repair_row(
            &format!("v96_funnel_repair_{idx}"),
            &broken,
            &clean,
            row.test_harness.as_deref(),
            &format!("v96_funnel_repair/{}", row.id),
        ) {
            out.push(rep);
        }
    }
    out
}

/// Load all orthogonal verified gap-fill seeds (problem-disjoint between `code_only` and `<think>` bridge).
#[must_use]
pub fn load_distinct_gapfill_seeds() -> Vec<GapfillSeed> {
    let mut all = Vec::with_capacity(950);
    all.extend(algos_ds::build_algos_and_ds_seeds());
    all.extend(strings_grid::build_strings_and_grid_seeds());
    all.extend(adt_fsm_surfaces::build_adt_fsm_and_surface_seeds());
    all
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn interpreter_evaluates_main_and_harvests_real_compiler_repairs() {
        let prog = "fn sq(x: int) to int {\n    return x * x\n}\n\nfn main() to int {\n    return sq(6) + 5\n}";
        assert_eq!(evaluate_vox_main_int(prog).unwrap(), 41);

        let broken = "fn add_two(x: int) to int {\n    let bad: str = x + 2\n    return bad\n}";
        let fixed = "fn add_two(x: int) to int {\n    return x + 2\n}";
        let harness =
            "fn __vox_eval_harness() to str {\n    assert(add_two(5) == 7)\n    return \"ok\"\n}";
        let rep =
            build_real_compiler_repair_row("rep_u1", broken, fixed, Some(harness), "unit").unwrap();
        assert_eq!(rep.category, "error_correction");
        assert!(rep.prompt.contains("This Vox code fails `vox check`"));
        assert!(rep.construct_tags.contains(&"error_correction".to_string()));
    }

    #[test]
    fn gapfill_seed_bank_has_unique_ids_and_passes_anti_tautology_samples() {
        let seeds = load_distinct_gapfill_seeds();
        assert!(
            seeds.len() >= 850,
            "expected >=850 distinct seeds, got {}",
            seeds.len()
        );
        let mut ids = HashSet::new();
        for s in &seeds {
            assert!(ids.insert(s.id.clone()), "duplicate seed id `{}`", s.id);
        }
        // Spot-check one seed from every category for anti-tautology / surface verification + <think> bound.
        let mut checked_cats = HashSet::new();
        for s in &seeds {
            if checked_cats.insert((s.category.clone(), s.emit_think_bridge)) {
                let row = s.to_v7_row(s.emit_think_bridge).unwrap();
                if s.emit_think_bridge {
                    assert!(row.think_tokens_est > 0 && row.think_tokens_est <= 384);
                }
            }
        }
        assert!(checked_cats.len() >= 12);

        let traces = generate_verified_vox_traces(4);
        assert_eq!(traces.len(), 4);
        let math = generate_verified_math_replay(4);
        assert_eq!(math.len(), 4);
    }
}
