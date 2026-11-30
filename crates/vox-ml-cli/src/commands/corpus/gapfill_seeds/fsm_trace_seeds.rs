//! Stage-B trajectory analyzers (`12` distinct ASTs) + `11 x 12 = 132` ADT-FSM seed builder.

#[path = "fsm_trace_stage_a.rs"]
mod fsm_trace_stage_a;

use super::super::super::GapfillSeed;

#[allow(clippy::type_complexity)]
fn build_fsm_trace_stage_b(
    o_kind: usize,
    tr_fn: &str,
    run_fn: &str,
) -> (String, Box<dyn Fn(&[i64]) -> i64>) {
    match o_kind {
        0 => (
            format!(
                "fn {run_fn}(evs: list[str]) to int {{\n    let log: list[int] = {tr_fn}(evs)\n    if log.len() == 0 {{ return 0 }}\n    let first_st: int = log[0].unwrap()\n    let last_st: int = log[log.len() - 1].unwrap()\n    let mut non_zero: int = 0\n    for st in log {{\n        if st != 0 {{ non_zero = non_zero + 1 }}\n    }}\n    return last_st * 10 + first_st + non_zero\n}}"
            ),
            Box::new(|lg| {
                if lg.is_empty() {
                    0
                } else {
                    lg[lg.len() - 1] * 10 + lg[0] + lg.iter().filter(|&&v| v != 0).count() as i64
                }
            }),
        ),
        1 => (
            format!(
                "fn {run_fn}(evs: list[str]) to int {{\n    let log: list[int] = {tr_fn}(evs)\n    let mut changes: int = 0\n    let mut stay: int = 0\n    let mut i: int = 1\n    while i < log.len() {{\n        if log[i].unwrap() != log[i - 1].unwrap() {{ changes = changes + 1 }} else {{ stay = stay + 1 }}\n        i = i + 1\n    }}\n    return changes * 100 + stay\n}}"
            ),
            Box::new(|lg| {
                let ch = lg.windows(2).filter(|w| w[0] != w[1]).count() as i64;
                let st = lg.windows(2).filter(|w| w[0] == w[1]).count() as i64;
                ch * 100 + st
            }),
        ),
        2 => (
            format!(
                "fn {run_fn}(evs: list[str]) to int {{\n    let rev_evs: list[str] = evs.reversed()\n    let log: list[int] = {tr_fn}(rev_evs)\n    if log.len() == 0 {{ return 0 }}\n    let mut acc: int = 0\n    for i in range(0, log.len()) {{\n        if i % 2 == 0 {{ acc = acc + log[i].unwrap() * 2 }} else {{ acc = acc + log[i].unwrap() }}\n    }}\n    return acc\n}}"
            ),
            Box::new(|_| 0),
        ),
        3 => (
            format!(
                "fn {run_fn}(evs: list[str]) to int {{\n    let log: list[int] = {tr_fn}(evs)\n    if log.len() == 0 {{ return 0 }}\n    let mut best_dwell: int = 1\n    let mut cur_dwell: int = 1\n    for i in range(1, log.len()) {{\n        if log[i].unwrap() == log[i - 1].unwrap() {{\n            cur_dwell = cur_dwell + 1\n            if cur_dwell > best_dwell {{ best_dwell = cur_dwell }}\n        }} else {{\n            cur_dwell = 1\n        }}\n    }}\n    return best_dwell * 10 + log[0].unwrap()\n}}"
            ),
            Box::new(|lg| {
                if lg.is_empty() {
                    return 0;
                }
                let (mut best, mut cur) = (1i64, 1i64);
                for w in lg.windows(2) {
                    if w[0] == w[1] {
                        cur += 1;
                        best = best.max(cur);
                    } else {
                        cur = 1;
                    }
                }
                best * 10 + lg[0]
            }),
        ),
        4 => (
            format!(
                "fn {run_fn}(evs: list[str]) to int {{\n    let log: list[int] = {tr_fn}(evs)\n    let mut seen: list[int] = []\n    let mut first_dup: int = -1\n    for st in log {{\n        if seen.contains(st) {{\n            if first_dup < 0 {{ first_dup = st }}\n        }} else {{\n            seen = seen.push(st)\n        }}\n    }}\n    return seen.len() * 100 + first_dup\n}}"
            ),
            Box::new(|lg| {
                let (mut u, mut fd) = (Vec::new(), -1i64);
                for &v in lg {
                    if u.contains(&v) {
                        if fd < 0 {
                            fd = v;
                        }
                    } else {
                        u.push(v);
                    }
                }
                u.len() as i64 * 100 + fd
            }),
        ),
        5 => (
            format!(
                "fn {run_fn}(evs: list[str]) to int {{\n    let log: list[int] = {tr_fn}(evs)\n    if log.len() == 0 {{ return -1 }}\n    let mut hi: int = log[0].unwrap()\n    let mut lo: int = hi\n    for st in log {{\n        if st > hi {{ hi = st }}\n        if st < lo {{ lo = st }}\n    }}\n    return hi - lo + log.len()\n}}"
            ),
            Box::new(|lg| {
                if lg.is_empty() {
                    -1
                } else {
                    lg.iter().max().unwrap() - lg.iter().min().unwrap() + lg.len() as i64
                }
            }),
        ),
        6 => (
            format!(
                "fn {run_fn}(evs: list[str]) to int {{\n    let log: list[int] = {tr_fn}(evs)\n    let mut weighted: int = 0\n    let mut neg_cnt: int = 0\n    for i in range(0, log.len()) {{\n        let v: int = log[i].unwrap()\n        if v < 0 {{ neg_cnt = neg_cnt + 1 }}\n        weighted = weighted + (i + 1) * v\n    }}\n    return weighted + neg_cnt * 50\n}}"
            ),
            Box::new(|lg| {
                lg.iter()
                    .enumerate()
                    .map(|(i, &v)| (i as i64 + 1) * v + if v < 0 { 50 } else { 0 })
                    .sum()
            }),
        ),
        7 => (
            format!(
                "fn {run_fn}(evs: list[str]) to int {{\n    let log: list[int] = {tr_fn}(evs)\n    let mut osc: int = 0\n    let mut i: int = 2\n    while i < log.len() {{\n        if log[i].unwrap() == log[i - 2].unwrap() and log[i].unwrap() != log[i - 1].unwrap() {{\n            osc = osc + 1\n        }}\n        i = i + 1\n    }}\n    return osc * 100 + log.len()\n}}"
            ),
            Box::new(|lg| {
                lg.windows(3)
                    .filter(|w| w[2] == w[0] && w[2] != w[1])
                    .count() as i64
                    * 100
                    + lg.len() as i64
            }),
        ),
        8 => (
            format!(
                "fn {run_fn}(evs: list[str]) to int {{\n    let log: list[int] = {tr_fn}(evs)\n    let mut l: int = 0\n    let mut r: int = log.len() - 1\n    let mut sym: int = 0\n    while l < r {{\n        sym = sym + (log[r].unwrap() - log[l].unwrap())\n        l = l + 1\n        r = r - 1\n    }}\n    return sym\n}}"
            ),
            Box::new(|lg| {
                if lg.len() < 2 {
                    return 0;
                }
                let (mut l, mut r, mut s) = (0usize, lg.len() - 1, 0i64);
                while l < r {
                    s += lg[r] - lg[l];
                    l += 1;
                    r -= 1;
                }
                s
            }),
        ),
        9 => (
            format!(
                "fn {run_fn}(evs: list[str]) to int {{\n    let log: list[int] = {tr_fn}(evs)\n    let mut up_cnt: int = 0\n    let mut down_cnt: int = 0\n    for i in range(1, log.len()) {{\n        if log[i].unwrap() > log[i - 1].unwrap() {{ up_cnt = up_cnt + 1 }} else if log[i].unwrap() < log[i - 1].unwrap() {{ down_cnt = down_cnt + 1 }}\n    }}\n    return up_cnt * 20 - down_cnt\n}}"
            ),
            Box::new(|lg| {
                lg.windows(2)
                    .map(|w| {
                        if w[1] > w[0] {
                            20
                        } else if w[1] < w[0] {
                            -1
                        } else {
                            0
                        }
                    })
                    .sum()
            }),
        ),
        10 => (
            format!(
                "fn {run_fn}(evs: list[str]) to int {{\n    let log: list[int] = {tr_fn}(evs)\n    if log.len() == 0 {{ return 0 }}\n    let target: int = log[log.len() - 1].unwrap()\n    let mut tail_run: int = 0\n    for v in log.reversed() {{\n        if v == target {{ tail_run = tail_run + 1 }} else {{ return tail_run * 10 + target }}\n    }}\n    return tail_run * 10 + target\n}}"
            ),
            Box::new(|lg| {
                if lg.is_empty() {
                    return 0;
                }
                let tgt = *lg.last().unwrap();
                let tr = lg.iter().rev().take_while(|&&v| v == tgt).count() as i64;
                tr * 10 + tgt
            }),
        ),
        _ => (
            format!(
                "fn {run_fn}(evs: list[str]) to int {{\n    let log: list[int] = {tr_fn}(evs)\n    let mut peaks: int = 0\n    let mut peak_sum: int = 0\n    for i in range(1, log.len() - 1) {{\n        let c: int = log[i].unwrap()\n        if c > log[i - 1].unwrap() and c > log[i + 1].unwrap() {{\n            peaks = peaks + 1\n            peak_sum = peak_sum + c\n        }}\n    }}\n    return peaks * 100 + peak_sum\n}}"
            ),
            Box::new(|lg| {
                let (mut p, mut s) = (0i64, 0i64);
                for w in lg.windows(3) {
                    if w[1] > w[0] && w[1] > w[2] {
                        p += 1;
                        s += w[1];
                    }
                }
                p * 100 + s
            }),
        ),
    }
}

#[must_use]
pub(super) fn build_fsm_trace_seeds() -> Vec<GapfillSeed> {
    let mut out = Vec::with_capacity(132);
    let e1 = [
        "fail", "probe", "ok", "q", "q", "buy", "bad", "bad", "timeout", "vote", "load", "ready",
        "b",
    ];
    let e2 = ["fail", "fail", "q", "cancel", "bad", "ok", "pause", "reset"];
    let fmt_s = |xs: &[&str]| {
        format!(
            "[{}]",
            xs.iter()
                .map(|s| format!("\"{s}\""))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };

    for f_kind in 0..11usize {
        for o_kind in 0..12usize {
            let st_ty = format!("FsmState_{f_kind}_{o_kind}");
            let tr_fn = format!("fsm_trace_{f_kind}_{o_kind}");
            let run_fn = format!("fsm_run_{f_kind}_{o_kind}");
            let (adt_decl, tr_vox, tr_sim) =
                fsm_trace_stage_a::build_fsm_trace_stage_a(f_kind, &st_ty, &tr_fn);
            let (run_vox, analyze_sim) = build_fsm_trace_stage_b(o_kind, &tr_fn, &run_fn);
            let eval_evs = |slice: &[&str]| -> i64 {
                if o_kind == 2 {
                    let rev: Vec<&str> = slice.iter().copied().rev().collect();
                    tr_sim(&rev)
                        .into_iter()
                        .enumerate()
                        .map(|(i, v)| if i % 2 == 0 { v * 2 } else { v })
                        .sum()
                } else {
                    analyze_sim(&tr_sim(slice))
                }
            };
            let v1 = eval_evs(&e1);
            let v2 = eval_evs(&e2);
            let think_only = (f_kind + o_kind * 3) % 4 == 0;
            out.push(GapfillSeed {
                id: format!("v96_fsm_adt_{f_kind}_{o_kind}"),
                category: "state_machine".into(),
                spec_prose: format!("Define FSM state ADT `{st_ty}`, state-code trace recorder `{tr_fn}(evs)`, and analyzer `{run_fn}(evs)`."),
                signature: format!("type {st_ty} = ...\nfn {tr_fn}(evs: list[str]) to list[int]\nfn {run_fn}(evs: list[str]) to int"),
                reference_vox: format!("{adt_decl}\n\n{tr_vox}\n\n{run_vox}"),
                test_harness: Some(format!(
                    "fn __vox_eval_harness() to str {{\n    assert({run_fn}({}) == {v1})\n    assert({run_fn}({}) == {v2})\n    return \"ok\"\n}}",
                    fmt_s(&e1),
                    fmt_s(&e2)
                )),
                wrong_stub: Some(format!("{adt_decl}\n\nfn {tr_fn}(evs: list[str]) to list[int] {{ return [] }}\nfn {run_fn}(evs: list[str]) to int {{ return -22222 }}")),
                think_plan: think_only.then(|| format!("1. Model FSM states in `{st_ty}` and transition exhaustively inside `{tr_fn}` via `match`.\n2. Compute the trajectory invariant in `{run_fn}`.")),
                emit_think_bridge: think_only,
                difficulty: 7,
            });
        }
    }
    out
}
