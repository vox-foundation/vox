//! Orthogonal 2-stage AST-distinct `algorithm` verified problem generator (`10 x 9 = 90` singletons)
//! plus delegation to `ds_seeds` (`12 x 11 = 132` `data_structures` singletons).

#[path = "ds_seeds.rs"]
mod ds_seeds;

use super::GapfillSeed;

pub(crate) fn fmt_ints(xs: &[i64]) -> String {
    let parts: Vec<String> = xs.iter().map(i64::to_string).collect();
    format!("[{}]", parts.join(", "))
}

fn eval_alg_stage_a(kind: usize, xs: &[i64]) -> Vec<i64> {
    match kind {
        0 => xs.iter().map(|&v| if v < 0 { -v } else { v }).collect(),
        1 => {
            let (mut out, mut acc) = (Vec::with_capacity(xs.len()), 0i64);
            for &v in xs {
                acc += v;
                out.push(acc);
            }
            out
        }
        2 => (0..xs.len())
            .map(|i| if i == 0 { xs[0] } else { xs[i] - xs[i - 1] })
            .collect(),
        3 => xs
            .iter()
            .copied()
            .filter(|&v| v != 0)
            .map(|v| if v > 0 { v + 2 } else { v - 2 })
            .collect(),
        4 => xs
            .iter()
            .map(|&v| {
                if v > 40 {
                    40
                } else if v < -40 {
                    -40
                } else {
                    v * 2
                }
            })
            .collect(),
        5 => xs
            .iter()
            .enumerate()
            .map(|(i, &v)| if i % 2 == 0 { v * 2 + 1 } else { v - 3 })
            .collect(),
        6 => {
            let mut out = Vec::new();
            for &v in xs {
                if out.last().copied() != Some(v) {
                    out.push(v);
                }
            }
            out
        }
        7 => xs.iter().rev().map(|&v| v + 3).collect(),
        8 => xs.windows(2).map(|w| w[0] + w[1]).collect(),
        _ => {
            let mut ev = Vec::new();
            let mut od = Vec::new();
            for &v in xs {
                if v % 2 == 0 {
                    ev.push(v);
                } else {
                    od.push(v);
                }
            }
            ev.extend(od);
            ev
        }
    }
}

fn emit_alg_stage_a(kind: usize, fname: &str) -> (&'static str, String) {
    match kind {
        0 => (
            "convert each element to its non-negative magnitude",
            format!(
                "fn {fname}(xs: list[int]) to list[int] {{\n    let mut out: list[int] = []\n    for v in xs {{\n        if v < 0 {{\n            out = out.push(-v)\n        }} else {{\n            out = out.push(v)\n        }}\n    }}\n    return out\n}}"
            ),
        ),
        1 => (
            "compute the running cumulative prefix sums",
            format!(
                "fn {fname}(xs: list[int]) to list[int] {{\n    let mut out: list[int] = []\n    let mut acc: int = 0\n    for v in xs {{\n        acc = acc + v\n        out = out.push(acc)\n    }}\n    return out\n}}"
            ),
        ),
        2 => (
            "compute first-order adjacent differences (`xs[0]` followed by `xs[i] - xs[i - 1]`)",
            format!(
                "fn {fname}(xs: list[int]) to list[int] {{\n    let mut out: list[int] = []\n    let mut i: int = 0\n    while i < xs.len() {{\n        if i == 0 {{\n            out = out.push(xs[0].unwrap())\n        }} else {{\n            out = out.push(xs[i].unwrap() - xs[i - 1].unwrap())\n        }}\n        i = i + 1\n    }}\n    return out\n}}"
            ),
        ),
        3 => (
            "drop zero entries and shift positive values by `+2` and negative values by `-2`",
            format!(
                "fn {fname}(xs: list[int]) to list[int] {{\n    let mut out: list[int] = []\n    for v in xs {{\n        if v > 0 {{\n            out = out.push(v + 2)\n        }} else if v < 0 {{\n            out = out.push(v - 2)\n        }}\n    }}\n    return out\n}}"
            ),
        ),
        4 => (
            "saturate outside `[-40, 40]` and double in-range entries",
            format!(
                "fn {fname}(xs: list[int]) to list[int] {{\n    let mut out: list[int] = []\n    for v in xs {{\n        if v > 40 {{\n            out = out.push(40)\n        }} else if v < -40 {{\n            out = out.push(-40)\n        }} else {{\n            out = out.push(v * 2)\n        }}\n    }}\n    return out\n}}"
            ),
        ),
        5 => (
            "transform even indices via `2 * v + 1` and odd indices via `v - 3`",
            format!(
                "fn {fname}(xs: list[int]) to list[int] {{\n    let mut out: list[int] = []\n    for i in range(0, xs.len()) {{\n        let v: int = xs[i].unwrap()\n        if i % 2 == 0 {{\n            out = out.push(v * 2 + 1)\n        }} else {{\n            out = out.push(v - 3)\n        }}\n    }}\n    return out\n}}"
            ),
        ),
        6 => (
            "deduplicate consecutive equal runs to a single value per run",
            format!(
                "fn {fname}(xs: list[int]) to list[int] {{\n    let mut out: list[int] = []\n    for v in xs {{\n        if out.len() == 0 {{\n            out = out.push(v)\n        }} else if out[out.len() - 1].unwrap() != v {{\n            out = out.push(v)\n        }}\n    }}\n    return out\n}}"
            ),
        ),
        7 => (
            "reverse the sequence and add `3` to every element",
            format!(
                "fn {fname}(xs: list[int]) to list[int] {{\n    let rev: list[int] = xs.reversed()\n    let mut out: list[int] = []\n    for v in rev {{\n        out = out.push(v + 3)\n    }}\n    return out\n}}"
            ),
        ),
        8 => (
            "compute pairwise sums `xs[i] + xs[i + 1]` over adjacent windows of size 2",
            format!(
                "fn {fname}(xs: list[int]) to list[int] {{\n    let mut out: list[int] = []\n    let mut i: int = 0\n    while i + 1 < xs.len() {{\n        let pair_sum: int = xs[i].unwrap() + xs[i + 1].unwrap()\n        out = out.push(pair_sum)\n        i = i + 1\n    }}\n    return out\n}}"
            ),
        ),
        _ => (
            "stable-partition all even integers ahead of all odd integers",
            format!(
                "fn {fname}(xs: list[int]) to list[int] {{\n    let mut evens: list[int] = []\n    let mut odds: list[int] = []\n    for v in xs {{\n        if v % 2 == 0 {{\n            evens = evens.push(v)\n        }} else {{\n            odds = odds.push(v)\n        }}\n    }}\n    for o in odds {{\n        evens = evens.push(o)\n    }}\n    return evens\n}}"
            ),
        ),
    }
}

fn eval_alg_stage_b(kind: usize, ys: &[i64]) -> i64 {
    if ys.is_empty() {
        return 0;
    }
    match kind {
        0 => {
            let (mut best, mut cur) = (ys[0], ys[0]);
            for &v in &ys[1..] {
                cur = (cur + v).max(v);
                best = best.max(cur);
            }
            best
        }
        1 => {
            let (mut p2, mut p1) = (0i64, 0i64);
            for &v in ys {
                let nxt = p1.max(p2 + v.max(0));
                p2 = p1;
                p1 = nxt;
            }
            p1
        }
        2 => {
            let mut dp = vec![1i64; ys.len()];
            let mut best = 1i64;
            for i in 0..ys.len() {
                for j in 0..i {
                    if ys[j] < ys[i] && dp[j] + 1 > dp[i] {
                        dp[i] = dp[j] + 1;
                    }
                }
                best = best.max(dp[i]);
            }
            best
        }
        3 => {
            let mut inv = 0i64;
            for i in 0..ys.len() {
                for j in (i + 1)..ys.len() {
                    if ys[i] > ys[j] {
                        inv += 1;
                    }
                }
            }
            inv
        }
        4 => {
            let (mut l, mut r, mut best) = (0usize, ys.len() - 1, 0i64);
            while l < r {
                let hl = ys[l].max(0);
                let hr = ys[r].max(0);
                best = best.max(hl.min(hr) * (r - l) as i64);
                if hl <= hr {
                    l += 1;
                } else {
                    r -= 1;
                }
            }
            best
        }
        5 => {
            let (mut best, mut cur) = (1i64, 1i64);
            for i in 1..ys.len() {
                if (ys[i] - ys[i - 1]).abs() <= 5 {
                    cur += 1;
                    best = best.max(cur);
                } else {
                    cur = 1;
                }
            }
            best
        }
        6 => {
            let total: i64 = ys.iter().sum();
            let (mut left, mut best) = (0i64, i64::MAX);
            for &v in ys {
                left += v;
                best = best.min((total - 2 * left).abs());
            }
            best
        }
        7 => {
            // Best single buy-then-sell profit `max_{i < j} max(0, ys[j] - ys[i])`
            let (mut min_so_far, mut best) = (ys[0], 0i64);
            for &v in &ys[1..] {
                best = best.max(v - min_so_far);
                min_so_far = min_so_far.min(v);
            }
            best
        }
        _ => {
            // Strict local peaks (`ys[i] > ys[i-1]` and `ys[i] > ys[i+1]`) weighted sum `sum(ys[i]) + count * 10`
            let (mut cnt, mut s) = (0i64, 0i64);
            for i in 1..ys.len().saturating_sub(1) {
                if ys[i] > ys[i - 1] && ys[i] > ys[i + 1] {
                    cnt += 1;
                    s += ys[i];
                }
            }
            s + cnt * 10
        }
    }
}

fn emit_alg_stage_b(kind: usize, hname: &str, mname: &str) -> (&'static str, String) {
    match kind {
        0 => (
            "return the maximum contiguous non-empty subarray sum (`0` if empty)",
            format!(
                "fn {mname}(xs: list[int]) to int {{\n    let ys: list[int] = {hname}(xs)\n    if ys.len() == 0 {{ return 0 }}\n    let mut best: int = ys[0].unwrap()\n    let mut cur: int = ys[0].unwrap()\n    for i in range(1, ys.len()) {{\n        let v: int = ys[i].unwrap()\n        if cur + v > v {{ cur = cur + v }} else {{ cur = v }}\n        if cur > best {{ best = cur }}\n    }}\n    return best\n}}"
            ),
        ),
        1 => (
            "compute the maximum non-adjacent subset sum via 1D DP (`0` floor per element)",
            format!(
                "fn {mname}(xs: list[int]) to int {{\n    let ys: list[int] = {hname}(xs)\n    let mut prev2: int = 0\n    let mut prev1: int = 0\n    for v in ys {{\n        let gain: int = if v > 0 {{ v }} else {{ 0 }}\n        let take: int = prev2 + gain\n        let nxt: int = if take > prev1 {{ take }} else {{ prev1 }}\n        prev2 = prev1\n        prev1 = nxt\n    }}\n    return prev1\n}}"
            ),
        ),
        2 => (
            "compute the length of the longest strictly increasing subsequence (`0` if empty)",
            format!(
                "fn {mname}(xs: list[int]) to int {{\n    let ys: list[int] = {hname}(xs)\n    if ys.len() == 0 {{ return 0 }}\n    let mut dp: list[int] = []\n    for idx_init in range(0, ys.len()) {{ dp = dp.push(1) }}\n    let mut best: int = 1\n    for i in range(0, ys.len()) {{\n        let mut best_i: int = dp[i].unwrap()\n        for j in range(0, i) {{\n            if ys[j].unwrap() < ys[i].unwrap() {{\n                let cand: int = dp[j].unwrap() + 1\n                if cand > best_i {{ best_i = cand }}\n            }}\n        }}\n        let mut next_dp: list[int] = []\n        for k in range(0, dp.len()) {{\n            if k == i {{ next_dp = next_dp.push(best_i) }} else {{ next_dp = next_dp.push(dp[k].unwrap()) }}\n        }}\n        dp = next_dp\n        if best_i > best {{ best = best_i }}\n    }}\n    return best\n}}"
            ),
        ),
        3 => (
            "count strict index inversions `(i < j` with `ys[i] > ys[j])`",
            format!(
                "fn {mname}(xs: list[int]) to int {{\n    let ys: list[int] = {hname}(xs)\n    let mut inv: int = 0\n    for i in range(0, ys.len()) {{\n        for j in range(i + 1, ys.len()) {{\n            if ys[i].unwrap() > ys[j].unwrap() {{ inv = inv + 1 }}\n        }}\n    }}\n    return inv\n}}"
            ),
        ),
        4 => (
            "find the maximum two-pointer container area `min(max(0, ys[l]), max(0, ys[r])) * (r - l)`",
            format!(
                "fn {mname}(xs: list[int]) to int {{\n    let ys: list[int] = {hname}(xs)\n    if ys.len() < 2 {{ return 0 }}\n    let mut l: int = 0\n    let mut r: int = ys.len() - 1\n    let mut best: int = 0\n    while l < r {{\n        let hl: int = if ys[l].unwrap() > 0 {{ ys[l].unwrap() }} else {{ 0 }}\n        let hr: int = if ys[r].unwrap() > 0 {{ ys[r].unwrap() }} else {{ 0 }}\n        let h: int = if hl < hr {{ hl }} else {{ hr }}\n        let area: int = h * (r - l)\n        if area > best {{ best = area }}\n        if hl <= hr {{ l = l + 1 }} else {{ r = r - 1 }}\n    }}\n    return best\n}}"
            ),
        ),
        5 => (
            "find the longest contiguous run with adjacent absolute difference `<= 5` (`0` if empty)",
            format!(
                "fn {mname}(xs: list[int]) to int {{\n    let ys: list[int] = {hname}(xs)\n    if ys.len() == 0 {{ return 0 }}\n    let mut best: int = 1\n    let mut cur: int = 1\n    for i in range(1, ys.len()) {{\n        let raw_d: int = ys[i].unwrap() - ys[i - 1].unwrap()\n        let d: int = if raw_d < 0 {{ -raw_d }} else {{ raw_d }}\n        if d <= 5 {{\n            cur = cur + 1\n            if cur > best {{ best = cur }}\n        }} else {{\n            cur = 1\n        }}\n    }}\n    return best\n}}"
            ),
        ),
        6 => (
            "minimize `|prefix_sum - suffix_sum|` across all prefix splits (`0` if empty)",
            format!(
                "fn {mname}(xs: list[int]) to int {{\n    let ys: list[int] = {hname}(xs)\n    if ys.len() == 0 {{ return 0 }}\n    let mut total: int = 0\n    for v in ys {{ total = total + v }}\n    let mut left: int = 0\n    let mut best: int = 999999999\n    for v in ys {{\n        left = left + v\n        let raw: int = total - 2 * left\n        let diff: int = if raw < 0 {{ -raw }} else {{ raw }}\n        if diff < best {{ best = diff }}\n    }}\n    return best\n}}"
            ),
        ),
        7 => (
            "compute best single-pass forward gain `max_{i < j} max(0, ys[j] - ys[i])`",
            format!(
                "fn {mname}(xs: list[int]) to int {{\n    let ys: list[int] = {hname}(xs)\n    if ys.len() < 2 {{ return 0 }}\n    let mut min_prev: int = ys[0].unwrap()\n    let mut best: int = 0\n    for i in range(1, ys.len()) {{\n        let v: int = ys[i].unwrap()\n        if v - min_prev > best {{ best = v - min_prev }}\n        if v < min_prev {{ min_prev = v }}\n    }}\n    return best\n}}"
            ),
        ),
        _ => (
            "score interior strict local peaks `sum(ys[i]) + 10 * peak_count`",
            format!(
                "fn {mname}(xs: list[int]) to int {{\n    let ys: list[int] = {hname}(xs)\n    if ys.len() < 3 {{ return 0 }}\n    let mut cnt: int = 0\n    let mut peak_sum: int = 0\n    let mut i: int = 1\n    while i + 1 < ys.len() {{\n        let cur: int = ys[i].unwrap()\n        if cur > ys[i - 1].unwrap() and cur > ys[i + 1].unwrap() {{\n            cnt = cnt + 1\n            peak_sum = peak_sum + cur\n        }}\n        i = i + 1\n    }}\n    return peak_sum + cnt * 10\n}}"
            ),
        ),
    }
}

#[must_use]
pub fn build_algos_and_ds_seeds() -> Vec<GapfillSeed> {
    let mut out = Vec::with_capacity(230);
    let t1 = [4i64, -3, 7, 0, 7, 2, -6, 9];
    let t2 = [12i64, 5, 8, 1, 14];
    for a in 0..10usize {
        for b in 0..9usize {
            let idx = a * 9 + b;
            let hname = format!("prep_seq_{a}_{b}");
            let mname = format!("solve_alg_{a}_{b}");
            let (desc_a, code_a) = emit_alg_stage_a(a, &hname);
            let (desc_b, code_b) = emit_alg_stage_b(b, &hname, &mname);
            let o1 = eval_alg_stage_b(b, &eval_alg_stage_a(a, &t1));
            let o2 = eval_alg_stage_b(b, &eval_alg_stage_a(a, &t2));
            let o_empty = eval_alg_stage_b(b, &eval_alg_stage_a(a, &[]));
            let think_only = idx % 2 == 0;
            out.push(GapfillSeed {
                id: format!("v96_alg2_{a}_{b}"),
                category: "algorithm".into(),
                spec_prose: format!("First write `{hname}(xs)` to {desc_a}, then `{mname}(xs)` to {desc_b}."),
                signature: format!("fn {hname}(xs: list[int]) to list[int]\nfn {mname}(xs: list[int]) to int"),
                reference_vox: format!("{code_a}\n\n{code_b}"),
                test_harness: Some(format!(
                    "fn __vox_eval_harness() to str {{\n    assert({mname}({}) == {o1})\n    assert({mname}({}) == {o2})\n    assert({mname}([]) == {o_empty})\n    return \"ok\"\n}}",
                    fmt_ints(&t1),
                    fmt_ints(&t2)
                )),
                wrong_stub: Some(format!("fn {hname}(xs: list[int]) to list[int] {{ return [] }}\nfn {mname}(xs: list[int]) to int {{ return -99999 }}")),
                think_plan: think_only.then(|| format!("1. In `{hname}`, {desc_a} preserving exact Vox `list[int]` typing.\n2. Guard empty inputs `[]` before indexing.\n3. In `{mname}`, {desc_b} and verify boundary transitions.")),
                emit_think_bridge: think_only,
                difficulty: 6,
            });
        }
    }
    out.extend(ds_seeds::build_ds_seeds());
    out
}
