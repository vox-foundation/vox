//! Per-brief worker, prompt templates, 1-turn compiler-error self-repair, and oracle verification
//! for `distill-gaps`.

use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use vox_corpus::corpus::v7::{
    DecontaminateThresholds, HeldoutFirewall, V7CorpusRow, check_tail_truncation,
    classify_construct_tags, extract_vox_code, normalize_jsonl_row, verify_with_harness,
    verify_with_scaffolding, verify_with_wrong_stub_rejection,
};

use super::super::gapfill_seeds::{
    BriefMode, DistillBrief, build_real_compiler_repair_row, capture_real_vox_diagnostics,
    evaluate_vox_main_int, synthesize_fallback_wrong_stub,
};
use super::super::synth::{ChatBackend, FacadeBackend, append_jsonl, estimate_usd};
use super::{DedupGuard, DistillGapsArgs, parse_json_array_loose};

const CODE_BATCH_SYS: &str = "\
You are an expert Vox language curriculum author. Return ONLY a valid JSON array of 2 genuinely distinct Vox programming problems (different algorithms/structures, ZERO numeric parameter clones).\n\
Each JSON object MUST have keys: `id` (snake_case), `prompt` (concise problem spec + `Required declarations/signatures:`), `think_plan` (concise 60-160 word step-by-step invariant & edge-case plan, NO `<think>` tags inside the string), `vox_code` (complete raw Vox code), `test_harness` (`fn __vox_eval_harness() to str { assert(...) ... return \"ok\" }` with >=3 assertions), `wrong_stub` (compiling Vox fn with same signature returning a wrong value that FAILS `test_harness`).\n\
CRITICAL Vox grammar rules:\n\
- `fn name(a: int, b: str) to int { return a }` (`to` for return types, NEVER `->` except inside `state_machine`; ALWAYS write explicit `return`).\n\
- NO `char` type and NO single-quoted `'a'` literals! `s.chars()` returns `list[str]` (1-char strings like `\"a\"`).\n\
- `Result[T]` uses `Ok(v)` and `Error(\"msg\")` (NEVER `Err(...)`). `Option[T]` uses `Some(v)` and `None`.\n\
- NO `.min()` / `.max()` methods on `int` — use `if a < b { a } else { b }`.\n\
- No semicolons, no tuples, no dicts/maps, no `0..n` ranges (`for i in range(0, n) { ... }` or `while i < n { ... }`).\n\
- Booleans: `and`, `or`, `not`, `==`, `!=`. Mutable vars: `let mut x: int = 0`, `let mut xs: list[int] = []`, `xs = xs.push(v)`, `xs[i].unwrap()`.\n\
- ADTs: `type T =\n    | A(x: int)\n    | B` and `match v {\n    A(x) => { ... }\n    B => { ... }\n}`.\n\
- Strings: `.len()`, `.chars()`, `.slice(a, b)`, `.split(sep)`, `.trim()`, `.to_lower()`, `.to_upper()`, `.contains(s)`, `.starts_with(p)`, `.ends_with(s)`, `.ord()`, `chr(n)`, `str(n)`, `.to_int().unwrap()`.\n\
- Output ONLY the raw JSON array `[...]`.";

const SURFACE_BATCH_SYS: &str = "\
You are an expert Vox language curriculum author. Return ONLY a valid JSON array of 2 genuinely distinct Vox surface declarations matching the requested construct.\n\
Each JSON object MUST have: `id`, `prompt`, `vox_code`, and optional `test_harness` + `wrong_stub`.\n\
Exact Vox surface syntax:\n\
- `state_machine Name { state Idle state Active terminal state Done on Start from Idle -> Active on Start from Active -> Active on Finish from any -> Done }` (every `(non-terminal state, event)` MUST have a transition or `from any -> ...`!).\n\
- `actor Name { on event_a(x: int) to int { return x + 1 } on event_b(msg: str) to str { return \"ack:\" + msg } }`.\n\
- `activity step_a(x: str) to Result[str] { if len(x) == 0 { return Error(\"empty\") } return Ok(x) }` composed in `workflow run_flow(x: str) to Result[str] { let a = step_a(x)? return Ok(a) }`.\n\
- Never use retired `@query`, `@mutation`, `@server`, `@table`, `@tool`. Output ONLY `[...]`.";

const TRACE_BATCH_SYS: &str = "\
You are an expert Vox execution-trace author. Return ONLY a valid JSON array of 2 genuinely distinct self-contained Vox programs (`fn ...` + `fn main() to int { ... }`, ZERO external I/O, guaranteed terminating loops).\n\
Each JSON object MUST have: `id`, `prompt_question` (1 sentence asking to trace `main()` literally), `vox_program` (valid Vox code defining `fn main() to int`), and `think_steps` (100-200 words tracing every variable/branch step by step and ending with `Check pass: main() returns <N>.` matching the exact integer).\n\
Follow strict Vox syntax (`fn f(x: int) to int`, `for i in range(a, b)`, `let mut`, `and`/`or`/`not`, `xs[i].unwrap()`, `type T = | A(v: int) | B`). Output ONLY `[...]`.";

const MATH_BATCH_SYS: &str = "\
You are an expert mathematical reasoning author. Return ONLY a valid JSON array of 2 genuinely distinct multi-step math/combinatorics/number-theory/algebra problems (completely original wording).\n\
Each JSON object MUST have: `id`, `question` (clear self-contained problem statement), `think_derivation` (90-200 words of rigorous step-by-step derivation), `final_answer` (1 concise sentence stating the exact final result in `**bold**`), and `vox_check_harness` (`fn __vox_eval_harness() to str { assert(<exact integer arithmetic identity verifying your final number>) return \"ok\" }`). Output ONLY `[...]`.";

struct SpendReservationGuard<'a> {
    state: &'a Mutex<DedupGuard>,
    amount: f64,
}

impl Drop for SpendReservationGuard<'_> {
    fn drop(&mut self) {
        if self.amount > 0.0
            && let Ok(mut g) = self.state.lock()
        {
            g.reserved_usd = (g.reserved_usd - self.amount).max(0.0);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn run_one_brief(
    brief: DistillBrief,
    round: usize,
    args: &DistillGapsArgs,
    backend: &FacadeBackend,
    model_used: &str,
    license: &str,
    firewall: &HeldoutFirewall,
    state: &Arc<Mutex<DedupGuard>>,
    reserved_usd: f64,
) {
    let mut reservation = SpendReservationGuard {
        state: state.as_ref(),
        amount: reserved_usd,
    };
    let avoid_note = {
        let g = state.lock().unwrap();
        if g.spent_usd >= args.llm.max_spend_usd || !g.brief_still_needed(&brief) {
            return;
        }
        let prior = g
            .used_ids_by_cat
            .get(brief.category)
            .map(|v| {
                v.iter()
                    .rev()
                    .take(24)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        if prior.is_empty() {
            format!("Design angle #{round}: maximize AST & algorithmic diversity.")
        } else {
            format!(
                "Design angle #{round}: choose completely different algorithms/domains from prior IDs [{prior}]."
            )
        }
    };
    let (sys, usr) = match brief.mode {
        BriefMode::CodeAndThinkBridge => (
            CODE_BATCH_SYS,
            format!(
                "Category: `{}`\nSub-domain brief: {}\n{avoid_note}\nGenerate 2 genuinely distinct Vox problems (unique function names, distinct control-flow shapes, each with `think_plan`, `vox_code`, `test_harness` (`fn __vox_eval_harness() to str`), and `wrong_stub`). JSON array only.",
                brief.category, brief.domain_brief
            ),
        ),
        BriefMode::SurfaceConstruct => (
            SURFACE_BATCH_SYS,
            format!(
                "Category: `{}` (required construct: `{}`)\nBrief: {}\n{avoid_note}\nGenerate 2 distinct self-contained Vox surface declarations in a JSON array.",
                brief.category,
                brief.required_tag.unwrap_or(""),
                brief.domain_brief
            ),
        ),
        BriefMode::VoxReasoningTrace => (
            TRACE_BATCH_SYS,
            format!(
                "Trace family: {}\n{avoid_note}\nGenerate 2 distinct self-contained Vox programs (`fn main() to int`) with step-by-step `think_steps` in a JSON array.",
                brief.domain_brief
            ),
        ),
        BriefMode::MathSymbolicReplay => (
            MATH_BATCH_SYS,
            format!(
                "Math domain: {}\n{avoid_note}\nGenerate 2 distinct multi-step math reasoning items with `question`, `think_derivation`, `final_answer`, and `vox_check_harness` in a JSON array.",
                brief.domain_brief
            ),
        ),
    };

    let Ok(reply) = backend.chat(sys, &usr, args.temperature).await else {
        return;
    };
    let call_cost = if reply.cost_usd > 0.0 {
        reply.cost_usd
    } else {
        estimate_usd(sys.len() + usr.len(), reply.text.len() / 4 + 32, 0.0008)
    };
    {
        let mut g = state.lock().unwrap();
        g.reserved_usd = (g.reserved_usd - reservation.amount).max(0.0);
        reservation.amount = 0.0;
        g.spent_usd += call_cost;
    }

    let th = DecontaminateThresholds::default();
    let mut attempted_repair_in_batch = false;
    for (idx, item) in parse_json_array_loose(&reply.text).into_iter().enumerate() {
        let base_id = item["id"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(|s| format!("td96_r{round}_{}_{s}", brief.slug))
            .unwrap_or_else(|| format!("td96_r{round}_{}_{idx}", brief.slug));

        let candidate_row: Option<(V7CorpusRow, Option<String>)> = match brief.mode {
            BriefMode::CodeAndThinkBridge | BriefMode::SurfaceConstruct => {
                process_code_or_surface_item(
                    &brief,
                    &base_id,
                    &item,
                    &mut attempted_repair_in_batch,
                    args,
                    backend,
                    model_used,
                    license,
                    firewall,
                    state,
                )
                .await
            }
            BriefMode::VoxReasoningTrace => process_trace_item(&base_id, &item),
            BriefMode::MathSymbolicReplay => process_math_item(&base_id, &item),
        };

        let Some((v7_row, harness_opt)) = candidate_row else {
            continue;
        };
        if firewall.check_row(&v7_row, &th).is_some() {
            continue;
        }
        if !state.lock().unwrap().try_accept_unique(&v7_row) {
            continue;
        }
        let mut out_json = v7_row.to_dogfood_v1_json();
        out_json["teacher_model"] = json!(model_used);
        out_json["teacher_license"] = json!(license);
        if let Some(h) = harness_opt {
            out_json["test_harness"] = json!(h);
        }
        let _ = append_jsonl(&args.output, &out_json);
        if args.mirror_output != Path::new("") && args.mirror_output != args.output {
            let _ = append_jsonl(&args.mirror_output, &out_json);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn process_code_or_surface_item<B: ChatBackend>(
    brief: &DistillBrief,
    base_id: &str,
    item: &Value,
    attempted_repair_in_batch: &mut bool,
    args: &DistillGapsArgs,
    backend: &B,
    model_used: &str,
    license: &str,
    firewall: &HeldoutFirewall,
    state: &Arc<Mutex<DedupGuard>>,
) -> Option<(V7CorpusRow, Option<String>)> {
    let prompt_raw = item["prompt"].as_str()?.trim();
    let mut vox_code = extract_vox_code(item["vox_code"].as_str()?);
    if prompt_raw.is_empty() || vox_code.trim().is_empty() {
        return None;
    }
    let harness = item["test_harness"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let wrong_raw = item["wrong_stub"]
        .as_str()
        .map(extract_vox_code)
        .filter(|s| !s.trim().is_empty());

    let verify_cand = |code_s: &str| -> bool {
        if brief.mode == BriefMode::CodeAndThinkBridge {
            let Some(h) = harness.as_deref() else {
                return false;
            };
            if let Some(w) = wrong_raw.as_deref()
                && verify_with_wrong_stub_rejection(code_s, h, w).valid
            {
                return true;
            }
            synthesize_fallback_wrong_stub(code_s)
                .is_some_and(|fb| verify_with_wrong_stub_rejection(code_s, h, &fb).valid)
        } else {
            let v = verify_with_scaffolding(
                prompt_raw,
                code_s,
                Some(brief.category),
                harness.as_deref(),
            );
            v.pass
                && brief.required_tag.is_none_or(|req| {
                    classify_construct_tags(brief.category, "vox_codegen", prompt_raw, code_s)
                        .iter()
                        .any(|t| t == req)
                })
        }
    };

    if !verify_cand(&vox_code) {
        if *attempted_repair_in_batch {
            return None;
        }
        {
            let g = state.lock().unwrap();
            if g.committed_usd() >= args.llm.max_spend_usd {
                return None;
            }
        }
        let diags = capture_real_vox_diagnostics(&vox_code).unwrap_or_default();
        if diags.is_empty() {
            return None;
        }
        *attempted_repair_in_batch = true;
        let rep_usr = format!(
            "Fix this Vox code so it compiles cleanly and passes verification.\nDiagnostics:\n{}\n\nPrompt:\n{prompt_raw}\n\nBroken Vox:\n```vox\n{vox_code}\n```\n\nReturn ONLY corrected raw Vox code.",
            diags.join("; ")
        );
        let r2 = backend
            .chat("Return ONLY valid raw Vox code.", &rep_usr, 0.1)
            .await
            .ok()?;
        state.lock().unwrap().spent_usd += if r2.cost_usd > 0.0 {
            r2.cost_usd
        } else {
            0.0005
        };
        let fixed = extract_vox_code(&r2.text);
        if !verify_cand(&fixed) {
            return None;
        }
        if let Ok(rep_row) = build_real_compiler_repair_row(
            &format!("rep_{base_id}"),
            &vox_code,
            &fixed,
            harness.as_deref(),
            &format!("mit_teacher_repair_v96/{base_id}"),
        ) && firewall
            .check_row(&rep_row, &DecontaminateThresholds::default())
            .is_none()
        {
            let mut rj = rep_row.to_dogfood_v1_json();
            rj["teacher_model"] = json!(model_used);
            rj["teacher_license"] = json!(license);
            let _ = append_jsonl(&args.repairs_output, &rj);
            state.lock().unwrap().repairs += 1;
        }
        vox_code = fixed;
    }

    let think_plan = item["think_plan"].as_str().map(str::trim).filter(|p| {
        let toks = (p.len() * 10).div_ceil(32);
        (35..=370).contains(&toks)
    });
    let want_think = args.think_bridge
        && think_plan.is_some()
        && brief.mode == BriefMode::CodeAndThinkBridge
        && {
            let g = state.lock().unwrap();
            let t_def = g
                .deficits
                .get(&(brief.category.to_string(), true))
                .copied()
                .unwrap_or(0);
            let c_def = g
                .deficits
                .get(&(brief.category.to_string(), false))
                .copied()
                .unwrap_or(0);
            t_def > 0 && (t_def >= c_def || c_def <= 0)
        };

    let (final_prompt, final_resp, mode_s, fam_s) = if want_think {
        let plan = think_plan?;
        (
            format!(
                "Plan the algorithm and edge cases concisely inside `<think>...</think>`, then output valid Vox code.\n\n{prompt_raw}"
            ),
            format!("<think>\n{plan}\n</think>\n\n{}", vox_code.trim()),
            "reasoning_trace",
            "vox_think_codegen",
        )
    } else {
        (
            prompt_raw.to_string(),
            vox_code.trim().to_string(),
            "code_only",
            "vox_codegen",
        )
    };

    let row = normalize_jsonl_row(
        &json!({
            "id": base_id,
            "prompt": final_prompt,
            "response": final_resp,
            "category": brief.category,
            "origin": "mit_teacher_gapfill_v96",
            "source": format!("mit_teacher_gapfill_v96/{base_id}.vox"),
            "lane": "vox_codegen",
            "response_mode": mode_s,
            "task_family": fam_s,
            "rating": 5,
            "test_harness": harness,
        })
        .to_string(),
        "mit_teacher_gapfill_v96",
    )
    .ok()??;
    check_tail_truncation(&row, 1850).ok()?;
    Some((row, harness))
}

fn process_trace_item(base_id: &str, item: &Value) -> Option<(V7CorpusRow, Option<String>)> {
    let q = item["prompt_question"].as_str()?.trim();
    let prog = extract_vox_code(item["vox_program"].as_str()?);
    let steps = item["think_steps"].as_str()?.trim();
    if q.is_empty() || prog.is_empty() || steps.len() < 280 || steps.len() > 1650 {
        return None;
    }
    let ans_str = evaluate_vox_main_int(&prog).ok()?.to_string();
    let tail_start = steps.floor_char_boundary(steps.len().saturating_sub(120));
    if !steps[tail_start..].contains(&ans_str) {
        return None;
    }
    let row = normalize_jsonl_row(
        &json!({
            "id": base_id,
            "prompt": format!("{q}\n\n```vox\n{}\n```", prog.trim()),
            "response": format!("<think>\n{steps}\n</think>\n\n{ans_str}"),
            "category": "vox_reasoning_trace",
            "origin": "mit_teacher_gapfill_v96",
            "source": format!("mit_teacher_trace_v96/{base_id}.vox"),
            "lane": "vox_codegen",
            "response_mode": "reasoning_trace",
            "task_family": "vox_reasoning",
            "rating": 5,
        })
        .to_string(),
        "mit_teacher_gapfill_v96",
    )
    .ok()??;
    (row.total_tokens_est() <= 980).then_some((row, None))
}

fn process_math_item(base_id: &str, item: &Value) -> Option<(V7CorpusRow, Option<String>)> {
    let q = item["question"].as_str()?.trim();
    let deriv = item["think_derivation"].as_str()?.trim();
    let ans = item["final_answer"].as_str()?.trim();
    let harness = extract_vox_code(item["vox_check_harness"].as_str()?);
    if q.len() < 30
        || deriv.len() < 220
        || deriv.len() > 1400
        || ans.is_empty()
        || harness.is_empty()
    {
        return None;
    }
    if !verify_with_harness(
        "fn __math_anchor() to int {\n    return 1\n}",
        Some(&harness),
    )
    .pass
    {
        return None;
    }
    let row = normalize_jsonl_row(
        &json!({
            "id": base_id,
            "prompt": q,
            "response": format!("<think>\n{deriv}\n</think>\n\n{ans}"),
            "category": "math_symbolic_replay",
            "origin": "math_symbolic_replay",
            "source": format!("mit_teacher_math_v96/{base_id}"),
            "lane": "vox_codegen",
            "response_mode": "reasoning_trace",
            "task_family": "vox_reasoning",
            "rating": 5,
        })
        .to_string(),
        "math_symbolic_replay",
    )
    .ok()??;
    (row.total_tokens_est() <= 980 && row.think_tokens_est <= 440).then_some((row, None))
}
