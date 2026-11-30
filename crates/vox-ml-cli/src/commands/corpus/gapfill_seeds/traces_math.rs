//! Interpreter-verified `<think>` Vox execution traces (`evaluate_vox_main_int`) and
//! computationally verified multi-domain `<think>` math & symbolic replay generators.

use vox_corpus::corpus::v7::{V7CorpusRow, normalize_jsonl_row};

use super::evaluate_vox_main_int;

fn gcd_i64(mut a: i64, mut b: i64) -> i64 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.max(1)
}

fn reduce_frac(num: i64, den: i64) -> (i64, i64) {
    let sign = if den < 0 { -1 } else { 1 };
    let (n, d) = (num * sign, den * sign);
    let g = gcd_i64(n, d);
    (n / g, d / g)
}

fn fmt_frac_tex(num: i64, den: i64) -> String {
    let (n, d) = reduce_frac(num, den);
    if d == 1 {
        format!("{n}")
    } else if n < 0 {
        format!("-\\frac{{{}}}{{{d}}}", -n)
    } else {
        format!("\\frac{{{n}}}{{{d}}}")
    }
}

fn fmt_frac_plain(num: i64, den: i64) -> String {
    let (n, d) = reduce_frac(num, den);
    if d == 1 {
        format!("{n}")
    } else {
        format!("{n}/{d}")
    }
}

fn fmt_vec(xs: &[i64]) -> String {
    let inner = xs
        .iter()
        .map(std::string::ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    format!("[{inner}]")
}

/// Generate `count` unique-program `<think>` traces across orthogonal `(stage_a, stage_b)` Vox ASTs,
/// emitting explicit per-statement and per-iteration intermediate state tables and cross-checking
/// 100% of answers against in-process `vox_compiler::eval::Interpreter` execution of `main()`.
#[must_use]
pub fn generate_verified_vox_traces(count: usize) -> Vec<V7CorpusRow> {
    let mut out = Vec::with_capacity(count);
    for s1 in 0..9usize {
        for s2 in 0..12usize {
            if out.len() >= count {
                return out;
            }
            let idx = s1 * 12 + s2;
            let a = 3 + (s1 as i64) + ((s2 % 3) as i64);
            let b = 2 + ((s2 % 5) as i64);
            let c = 5 + ((idx % 9) as i64);
            let f1 = format!("trace_prep_{s1}_{s2}");
            let f2 = format!("trace_fold_{s1}_{s2}");

            let (p1, xs_val, step1_trace) = match s1 {
                0 => {
                    let xs: Vec<i64> = (0..a).map(|i| i * b + 1).collect();
                    let iters = (0..a)
                        .map(|i| format!("i={i} -> {i}*{b}+1 = {}", i * b + 1))
                        .collect::<Vec<_>>()
                        .join("; ");
                    (
                        format!(
                            "fn {f1}(n: int) to list[int] {{\n    let mut xs: list[int] = []\n    for i in range(0, n) {{ xs = xs.push(i * {b} + 1) }}\n    return xs\n}}"
                        ),
                        xs.clone(),
                        format!(
                            "Loop `i` over `range(0, {a})` (0..={}): {iters}. Resulting `xs = {}` (len {}).",
                            a - 1,
                            fmt_vec(&xs),
                            xs.len()
                        ),
                    )
                }
                1 => {
                    let mut xs = vec![a, b, c];
                    let branch_note = if a % 2 == 0 {
                        xs.reverse();
                        format!(
                            "`{a} % 2 == 0` is true, so `xs.reversed()` reverses `[{a}, {b}, {c}]` to `{}`.",
                            fmt_vec(&xs)
                        )
                    } else {
                        xs.push(a + b);
                        format!(
                            "`{a} % 2 == 0` is false (`{} != 0`), so `xs.push({a} + {b})` appends `{}` giving `{}`.",
                            a % 2,
                            a + b,
                            fmt_vec(&xs)
                        )
                    };
                    (
                        format!(
                            "fn {f1}(n: int) to list[int] {{\n    let mut xs: list[int] = [{a}, {b}, {c}]\n    if n % 2 == 0 {{ xs = xs.reversed() }} else {{ xs = xs.push(n + {b}) }}\n    return xs\n}}"
                        ),
                        xs,
                        branch_note,
                    )
                }
                2 => {
                    let (variant_desc, base) = if a > 4 {
                        (
                            format!(
                                "`{a} > 4` holds -> `Up({a} * 2) = Up({})`, `match` arm `Up(v) => v - 1 = {}`",
                                a * 2,
                                a * 2 - 1
                            ),
                            a * 2 - 1,
                        )
                    } else {
                        (
                            format!(
                                "`{a} > 4` is false -> `Down({a} + 3) = Down({})`, `match` arm `Down(v) => v + 2 = {}`",
                                a + 3,
                                a + 5
                            ),
                            a + 5,
                        )
                    };
                    let xs = vec![base, b, c];
                    (
                        format!(
                            "type Step_{idx} =\n    | Up(v: int)\n    | Down(v: int)\n\nfn {f1}(n: int) to list[int] {{\n    let s: Step_{idx} = if n > 4 {{ Up(n * 2) }} else {{ Down(n + 3) }}\n    let base: int = match s {{\n        Up(v) => v - 1\n        Down(v) => v + 2\n    }}\n    return [base, {b}, {c}]\n}}"
                        ),
                        xs.clone(),
                        format!("{variant_desc}. Returns `xs = {}`.", fmt_vec(&xs)),
                    )
                }
                3 => {
                    let mut cur = a + c;
                    let mut xs = Vec::new();
                    let mut log = Vec::new();
                    while cur > 1 && xs.len() < 4 {
                        xs.push(cur);
                        let next = if cur % 2 == 0 { cur / 2 } else { cur * 3 + 1 };
                        log.push(format!("push {cur}, next cur={next}"));
                        cur = next;
                    }
                    (
                        format!(
                            "fn {f1}(n: int) to list[int] {{\n    let mut cur: int = n + {c}\n    let mut out: list[int] = []\n    while cur > 1 and out.len() < 4 {{\n        out = out.push(cur)\n        if cur % 2 == 0 {{ cur = cur / 2 }} else {{ cur = cur * 3 + 1 }}\n    }}\n    return out\n}}"
                        ),
                        xs.clone(),
                        format!(
                            "Start `cur = {a} + {c} = {}`; iterations: {}. Loop stops with `xs = {}`.",
                            a + c,
                            log.join("; "),
                            fmt_vec(&xs)
                        ),
                    )
                }
                4 => {
                    let xs = vec![2 + a, 4 + a, 4 + a];
                    (
                        format!(
                            "fn {f1}(n: int) to list[int] {{\n    let parts: list[str] = \"vx:mens:core\".split(\":\")\n    let mut out: list[int] = []\n    for p in parts {{ out = out.push(p.len() + n) }}\n    return out\n}}"
                        ),
                        xs.clone(),
                        format!(
                            "`\"vx:mens:core\".split(\":\")` -> `[\"vx\", \"mens\", \"core\"]` with lengths `[2, 4, 4]`; adding `n = {a}` gives `xs = {}`.",
                            fmt_vec(&xs)
                        ),
                    )
                }
                5 => {
                    let d = a + c;
                    let xs = vec![d, b, b, d];
                    (
                        format!(
                            "fn {f1}(n: int) to list[int] {{\n    let mut out: list[int] = []\n    for r in range(0, 2) {{\n        for col in range(0, 2) {{\n            if r == col {{ out = out.push(n + {c}) }} else {{ out = out.push({b}) }}\n        }}\n    }}\n    return out\n}}"
                        ),
                        xs.clone(),
                        format!(
                            "Cells `(0,0)->{d}`, `(0,1)->{b}`, `(1,0)->{b}`, `(1,1)->{d}` yield `xs = {}`.",
                            fmt_vec(&xs)
                        ),
                    )
                }
                6 => {
                    let raw = [c, -2, a, 0, b];
                    let xs: Vec<i64> = raw.into_iter().filter(|&v| v > 0).collect();
                    (
                        format!(
                            "fn {f1}(n: int) to list[int] {{\n    let raw: list[int] = [{c}, -2, n, 0, {b}]\n    let mut out: list[int] = []\n    for v in raw {{ if v > 0 {{ out = out.push(v) }} }}\n    return out\n}}"
                        ),
                        xs.clone(),
                        format!(
                            "Scan `raw = [{c}, -2, {a}, 0, {b}]` keeping `v > 0` (`-2` and `0` skipped) -> `xs = {}`.",
                            fmt_vec(&xs)
                        ),
                    )
                }
                7 => {
                    let sum = a + c;
                    let q = (sum / b) * b;
                    let rem = sum % b;
                    let xs = vec![q, rem, a];
                    (
                        format!(
                            "fn {f1}(n: int) to list[int] {{\n    let q: int = (n + {c}) / {b} * {b}\n    let rem: int = (n + {c}) % {b}\n    return [q, rem, n]\n}}"
                        ),
                        xs.clone(),
                        format!(
                            "`n + {c} = {sum}`; integer quotient `{sum} / {b} = {}`, so `q = {} * {b} = {q}`, `rem = {sum} % {b} = {rem}` (check `{q} + {rem} = {sum}`), `xs = {}`.",
                            sum / b,
                            sum / b,
                            fmt_vec(&xs)
                        ),
                    )
                }
                _ => {
                    let bonus = (a + b) * 2;
                    let xs = vec![a, bonus];
                    (
                        format!(
                            "fn {f1}(n: int) to list[int] {{\n    let seed: list[int] = [n, n + {b}, {c}]\n    let bonus: int = match seed[1] {{\n        Some(v) => v * 2\n        None => 0\n    }}\n    return [seed[0].unwrap(), bonus]\n}}"
                        ),
                        xs.clone(),
                        format!(
                            "`seed = [{a}, {}, {c}]`; `seed[1]` is `Some({})` -> `bonus = {} * 2 = {bonus}`, returning `xs = {}`.",
                            a + b,
                            a + b,
                            a + b,
                            fmt_vec(&xs)
                        ),
                    )
                }
            };

            let (p2, traced_ans, step2_trace) = match s2 {
                0 => {
                    let mut s = 0i64;
                    let mut steps = Vec::new();
                    for &v in &xs_val {
                        let next = s + v;
                        steps.push(format!("{s}+{v}={next}"));
                        s = next;
                    }
                    let final_v = s + c;
                    (
                        format!(
                            "fn {f2}(xs: list[int]) to int {{\n    let mut s: int = 0\n    for v in xs {{ s = s + v }}\n    return s + {c}\n}}"
                        ),
                        final_v,
                        format!(
                            "Accumulate `s` from `0`: {}; then `s + {c} = {s} + {c} = {final_v}`.",
                            steps.join(", ")
                        ),
                    )
                }
                1 => {
                    let mut acc = 0i64;
                    let mut steps = Vec::new();
                    for (i, &v) in xs_val.iter().enumerate() {
                        if i % 2 == 0 {
                            let nxt = acc + v;
                            steps.push(format!("i={i}(even): {acc}+{v}={nxt}"));
                            acc = nxt;
                        } else {
                            let nxt = acc - v;
                            steps.push(format!("i={i}(odd): {acc}-{v}={nxt}"));
                            acc = nxt;
                        }
                    }
                    (
                        format!(
                            "fn {f2}(xs: list[int]) to int {{\n    let mut acc: int = 0\n    for i in range(0, xs.len()) {{\n        if i % 2 == 0 {{ acc = acc + xs[i].unwrap() }} else {{ acc = acc - xs[i].unwrap() }}\n    }}\n    return acc\n}}"
                        ),
                        acc,
                        format!("Alternating fold: {} -> returns `{acc}`.", steps.join("; ")),
                    )
                }
                2 => {
                    let hi = xs_val.iter().copied().max().unwrap_or(0);
                    let final_v = hi * b;
                    (
                        format!(
                            "fn {f2}(xs: list[int]) to int {{\n    if xs.len() == 0 {{ return 0 }}\n    let mut hi: int = xs[0].unwrap()\n    for v in xs {{ if v > hi {{ hi = v }} }}\n    return hi * {b}\n}}"
                        ),
                        final_v,
                        format!(
                            "Scan `{}` for max: `hi = {hi}`, then `hi * {b} = {hi} * {b} = {final_v}`.",
                            fmt_vec(&xs_val)
                        ),
                    )
                }
                3 => {
                    let cnt = xs_val.iter().filter(|&&v| v >= a).count() as i64;
                    let len = xs_val.len() as i64;
                    let final_v = cnt * 10 + len;
                    (
                        format!(
                            "fn {f2}(xs: list[int]) to int {{\n    let mut cnt: int = 0\n    for v in xs {{ if v >= {a} {{ cnt = cnt + 1 }} }}\n    return cnt * 10 + xs.len()\n}}"
                        ),
                        final_v,
                        format!(
                            "Elements in `{}` with `v >= {a}`: `cnt = {cnt}`, `xs.len() = {len}`, returning `{cnt} * 10 + {len} = {final_v}`.",
                            fmt_vec(&xs_val)
                        ),
                    )
                }
                4 => {
                    let mut acc = 1i64;
                    let mut steps = Vec::new();
                    for &v in &xs_val {
                        let raw = acc * 3 + v;
                        let nxt = raw.rem_euclid(97);
                        steps.push(format!("({acc}*3+{v})%97 = {raw}%97 = {nxt}"));
                        acc = nxt;
                    }
                    (
                        format!(
                            "fn {f2}(xs: list[int]) to int {{\n    let mut acc: int = 1\n    for v in xs {{ acc = (acc * 3 + v) % 97 }}\n    return acc\n}}"
                        ),
                        acc,
                        format!(
                            "Rolling mod-97 fold from `acc = 1`: {} -> `{acc}`.",
                            steps.join("; ")
                        ),
                    )
                }
                5 => {
                    let head = xs_val[0];
                    let tail = *xs_val.last().unwrap();
                    let final_v = head + tail * b;
                    (
                        format!(
                            "fn {f2}(xs: list[int]) to int {{\n    return match xs[0] {{\n        Some(head) => head + xs[xs.len() - 1].unwrap() * {b}\n        None => -1\n    }}\n}}"
                        ),
                        final_v,
                        format!(
                            "`xs[0]` is `Some({head})`, last element `xs[{}] = {tail}`, so `{head} + {tail} * {b} = {head} + {} = {final_v}`.",
                            xs_val.len() - 1,
                            tail * b
                        ),
                    )
                }
                6 => {
                    let even_sum: i64 = xs_val.iter().copied().filter(|v| v % 2 == 0).sum();
                    let odd_sum: i64 = xs_val.iter().copied().filter(|v| v % 2 != 0).sum();
                    let final_v = even_sum * 2 - odd_sum;
                    (
                        format!(
                            "fn {f2}(xs: list[int]) to int {{\n    let mut even_sum: int = 0\n    let mut odd_sum: int = 0\n    for v in xs {{\n        if v % 2 == 0 {{ even_sum = even_sum + v }} else {{ odd_sum = odd_sum + v }}\n    }}\n    return even_sum * 2 - odd_sum\n}}"
                        ),
                        final_v,
                        format!(
                            "Partition `{}` by parity: `even_sum = {even_sum}`, `odd_sum = {odd_sum}` (check `{even_sum} + {odd_sum} = {}`), returning `2 * {even_sum} - {odd_sum} = {} - {odd_sum} = {final_v}`.",
                            fmt_vec(&xs_val),
                            even_sum + odd_sum,
                            even_sum * 2
                        ),
                    )
                }
                7 => {
                    let mut wsum = 0i64;
                    let mut terms = Vec::new();
                    for (i, &v) in xs_val.iter().enumerate() {
                        let term = (i as i64 + 1) * v;
                        wsum += term;
                        terms.push(format!("{}*{v}={term}", i + 1));
                    }
                    (
                        format!(
                            "fn {f2}(xs: list[int]) to int {{\n    let mut wsum: int = 0\n    for i in range(0, xs.len()) {{ wsum = wsum + (i + 1) * xs[i].unwrap() }}\n    return wsum\n}}"
                        ),
                        wsum,
                        format!(
                            "Weighted terms: {} -> sum `wsum = {wsum}`.",
                            terms.join(" + ")
                        ),
                    )
                }
                8 => {
                    let mut rev = xs_val.clone();
                    rev.reverse();
                    let has_b = rev.contains(&b);
                    let final_v = if has_b { rev[0] + 50 } else { rev[0] - a };
                    (
                        format!(
                            "fn {f2}(xs: list[int]) to int {{\n    let rev: list[int] = xs.reversed()\n    if rev.contains({b}) {{ return rev[0].unwrap() + 50 }}\n    return rev[0].unwrap() - {a}\n}}"
                        ),
                        final_v,
                        format!(
                            "`rev = {}`, `rev[0] = {}`, `rev.contains({b}) = {has_b}` -> returns `{final_v}`.",
                            fmt_vec(&rev),
                            rev[0]
                        ),
                    )
                }
                9 => {
                    let diff_sum = xs_val.last().unwrap() - xs_val[0];
                    let len = xs_val.len() as i64;
                    let final_v = diff_sum + len;
                    (
                        format!(
                            "fn {f2}(xs: list[int]) to int {{\n    let mut i: int = 0\n    let mut diff_sum: int = 0\n    while i + 1 < xs.len() {{\n        diff_sum = diff_sum + (xs[i + 1].unwrap() - xs[i].unwrap())\n        i = i + 1\n    }}\n    return diff_sum + xs.len()\n}}"
                        ),
                        final_v,
                        format!(
                            "Telescoping adjacent differences over `{}` equals `xs[{}] - xs[0] = {} - {} = {diff_sum}`; adding `xs.len() = {len}` gives `{final_v}`.",
                            fmt_vec(&xs_val),
                            xs_val.len() - 1,
                            xs_val.last().unwrap(),
                            xs_val[0]
                        ),
                    )
                }
                10 => {
                    let mut st = 0i64;
                    let mut steps = Vec::new();
                    for &v in &xs_val {
                        let nxt = if st == 0 && v > b { v } else { st + 1 };
                        steps.push(format!("v={v}: st {st}->{nxt}"));
                        st = nxt;
                    }
                    (
                        format!(
                            "fn {f2}(xs: list[int]) to int {{\n    let mut st: int = 0\n    for v in xs {{\n        if st == 0 and v > {b} {{ st = v }} else {{ st = st + 1 }}\n    }}\n    return st\n}}"
                        ),
                        st,
                        format!(
                            "State transitions (`b = {b}`): {} -> `{st}`.",
                            steps.join(", ")
                        ),
                    )
                }
                _ => {
                    let mut prod = 1i64;
                    let mut steps = Vec::new();
                    for &v in &xs_val {
                        let factor = (v % 4) + 1;
                        let nxt = prod * factor;
                        steps.push(format!("v={v} (v%4+1={factor}): {prod}*{factor}={nxt}"));
                        prod = nxt;
                    }
                    let final_v = prod + a;
                    (
                        format!(
                            "fn {f2}(xs: list[int]) to int {{\n    let mut prod: int = 1\n    for v in xs {{ prod = prod * ((v % 4) + 1) }}\n    return prod + {a}\n}}"
                        ),
                        final_v,
                        format!(
                            "Product trace: {}; then `prod + {a} = {prod} + {a} = {final_v}`.",
                            steps.join("; ")
                        ),
                    )
                }
            };

            let prog = format!(
                "{p1}\n\n{p2}\n\nfn main() to int {{\n    let xs: list[int] = {f1}({a})\n    return {f2}(xs)\n}}"
            );
            let Ok(ans) = evaluate_vox_main_int(&prog) else {
                continue;
            };
            if ans != traced_ans {
                continue;
            }
            let prompt = format!(
                "Trace `main()` step by step literally as written and state the exact integer returned:\n\n```vox\n{prog}\n```"
            );
            let think = format!(
                "Let's trace `main()` literally statement by statement, recording every intermediate list element and accumulator update before stating the return value.\n\nStep 1 — Evaluate `let xs: list[int] = {f1}({a})`:\n- {step1_trace}\n\nStep 2 — Evaluate `{f2}(xs)` with `xs = {}`:\n- {step2_trace}\n\nStep 3 — Verification pass:\n- Re-checked `range(0, n)` exclusive upper bound, 0-based `Option[T]` indexing, truncating integer division/modulo, and literal branch conditions.\n- Confirmed `{f2}({})` returns `{ans}`.",
                fmt_vec(&xs_val),
                fmt_vec(&xs_val)
            );
            let response = format!("<think>\n{think}\n</think>\n\n{ans}");
            if let Ok(Some(row)) = normalize_jsonl_row(
                &serde_json::json!({
                    "id": format!("v96_trace2_{s1}_{s2}"),
                    "prompt": prompt,
                    "response": response,
                    "category": "vox_reasoning_trace",
                    "origin": "v96_verified_trace",
                    "source": format!("v96_trace/{s1}_{s2}.vox"),
                    "lane": "vox_codegen",
                    "response_mode": "reasoning_trace",
                    "task_family": "vox_reasoning",
                    "rating": 5,
                })
                .to_string(),
                "v96_verified_trace",
            ) && row.total_tokens_est() <= 960
            {
                out.push(row);
            }
        }
    }
    out
}

/// Generate `count` exact-arithmetic verified, multi-step chain-of-thought `<think>` math & symbolic
/// derivations across 18 competition-math domains, each carrying an independent mathematical check.
#[must_use]
pub fn generate_verified_math_replay(count: usize) -> Vec<V7CorpusRow> {
    let mut out = Vec::with_capacity(count);
    for idx in 0..count {
        let k = (idx / 18) as i64;
        let (q, think, body) = match idx % 18 {
            0 => {
                // 3-set Inclusion-Exclusion with pairwise & triple LCMs + complement verification
                let n = 210 + k * 42;
                let (a3, a5, a7) = (n / 3, n / 5, n / 7);
                let (ab, ac, bc) = (n / 15, n / 21, n / 35);
                let abc = n / 105;
                let single_sum = a3 + a5 + a7;
                let pair_sum = ab + ac + bc;
                let union_cnt = single_sum - pair_sum + abc;
                let coprime_check = (1..=n)
                    .filter(|x| x % 3 != 0 && x % 5 != 0 && x % 7 != 0)
                    .count() as i64;
                debug_assert_eq!(n - coprime_check, union_cnt);
                (
                    format!(
                        "How many positive integers from 1 to {n} inclusive are divisible by at least one of 3, 5, or 7?"
                    ),
                    format!(
                        "Step 1 — Principle of Inclusion-Exclusion:\nLet A, B, C be multiples of 3, 5, 7 in {{1, ..., {n}}}. Because 3, 5, 7 are distinct primes, pairwise LCMs are 15, 21, 35 and the triple LCM is 105.\n\nStep 2 — Individual counts:\n- |A| = floor({n}/3) = {a3}\n- |B| = floor({n}/5) = {a5}\n- |C| = floor({n}/7) = {a7}\n- Sum of singles: {a3} + {a5} + {a7} = {} + {a7} = {single_sum}\n\nStep 3 — Pairwise and triple intersections:\n- |A ∩ B| = floor({n}/15) = {ab}\n- |A ∩ C| = floor({n}/21) = {ac}\n- |B ∩ C| = floor({n}/35) = {bc}\n- Sum of pairs: {ab} + {ac} + {bc} = {} + {bc} = {pair_sum}\n- |A ∩ B ∩ C| = floor({n}/105) = {abc}\n\nStep 4 — Combine & Verify via Euler's totient on blocks of 105:\n- |A ∪ B ∪ C| = {single_sum} - {pair_sum} + {abc} = {} + {abc} = {union_cnt}.\n- Verification: {n} = {} * 105 + {}; coprime count in [1, {n}] is {coprime_check}, and {n} - {coprime_check} = {union_cnt}. Matches.",
                        a3 + a5,
                        ab + ac,
                        single_sum - pair_sum,
                        n / 105,
                        n % 105
                    ),
                    format!(
                        "By the three-set Inclusion-Exclusion Principle:\n\\[ |A \\cup B \\cup C| = ({a3} + {a5} + {a7}) - ({ab} + {ac} + {bc}) + {abc} = {single_sum} - {pair_sum} + {abc} = {union_cnt}. \\]\n\n\\[ \\boxed{{{union_cnt}}} \\]"
                    ),
                )
            }
            1 => {
                // Vieta symmetric cubic sum u^3 + v^3 for non-factorable quadratic
                let s = 5 + k;
                let p = 2 + (k % 5);
                let sq = s * s - 2 * p;
                let cubes = s * s * s - 3 * p * s;
                let alt_cubes = s * (sq - p);
                debug_assert_eq!(cubes, alt_cubes);
                (
                    format!(
                        "Let $u$ and $v$ be the roots of $x^2 - {s}x + {p} = 0$. Find the exact value of $u^3 + v^3$."
                    ),
                    format!(
                        "Step 1 — Extract elementary symmetric sums via Vieta's formulas:\nFor $x^2 - {s}x + {p} = 0$, the sum of roots is $u + v = {s}$ and the product is $uv = {p}$.\n\nStep 2 — Apply the cubic symmetric identity:\nRecall $(u + v)^3 = u^3 + 3u^2v + 3uv^2 + v^3 = (u^3 + v^3) + 3uv(u + v)$.\nRearranging gives:\n$u^3 + v^3 = (u + v)^3 - 3uv(u + v)$.\n\nStep 3 — Compute each term carefully:\n- $(u + v)^3 = {s}^3 = {} \\times {s} = {}$\n- $3uv(u + v) = 3 \\times {p} \\times {s} = {} \\times {s} = {}$\n- Subtract: ${} - {} = {cubes}$.\n\nStep 4 — Verification via $u^3 + v^3 = (u + v)(u^2 - uv + v^2)$:\n- $u^2 + v^2 = {s}^2 - 2({p}) = {} - {} = {sq}$.\n- $(u + v)(u^2 + v^2 - uv) = {s} \\times ({sq} - {p}) = {s} \\times {} = {alt_cubes}$. Both identities agree.",
                        s * s,
                        s * s * s,
                        3 * p,
                        3 * p * s,
                        s * s * s,
                        3 * p * s,
                        s * s,
                        2 * p,
                        sq - p
                    ),
                    format!(
                        "By Vieta's formulas, $u + v = {s}$ and $uv = {p}$. Using $u^3 + v^3 = (u + v)^3 - 3uv(u + v)$:\n\\[ u^3 + v^3 = {s}^3 - 3({p})({s}) = {} - {} = {cubes}. \\]\n\n\\[ \\boxed{{{cubes}}} \\]",
                        s * s * s,
                        3 * p * s
                    ),
                )
            }
            2 => {
                // Rational function evaluation at 3 points with exact common denominator
                let a = 2 + (k % 4);
                let b = 1 + (k % 3);
                let shift = 3 + (k % 3);
                // Evaluate f(x) = (a*x - b) / (x - shift) at x = -1, 0, 1 (none equal shift >= 3)
                let (n1, d1) = reduce_frac(-a - b, -1 - shift);
                let (n2, d2) = reduce_frac(-b, -shift);
                let (n3, d3) = reduce_frac(a - b, 1 - shift);
                let lcm12 = (d1 * d2) / gcd_i64(d1, d2);
                let cd = (lcm12 * d3) / gcd_i64(lcm12, d3);
                let t1 = n1 * (cd / d1);
                let t2 = n2 * (cd / d2);
                let t3 = n3 * (cd / d3);
                let num_sum = t1 + t2 + t3;
                let ans_tex = fmt_frac_tex(num_sum, cd);
                let ans_plain = fmt_frac_plain(num_sum, cd);
                (
                    format!(
                        "Let $f(x) = \\frac{{{a}x - {b}}}{{x - {shift}}}$. Compute $f(-1) + f(0) + f(1)$ as a simplified fraction or integer."
                    ),
                    format!(
                        "Step 1 — Evaluate $f(x)$ at each input separately, watching negative signs:\n- $f(-1) = \\frac{{{a}(-1) - {b}}}{{-1 - {shift}}} = \\frac{{{}}}{{{}}} = {}$\n- $f(0) = \\frac{{{a}(0) - {b}}}{{0 - {shift}}} = \\frac{{-{b}}}{{-{shift}}} = {}$\n- $f(1) = \\frac{{{a}(1) - {b}}}{{1 - {shift}}} = \\frac{{{}}}{{{}}} = {}$\n\nStep 2 — Convert all three fractions to common denominator $D = {cd}$:\n- First term: $\\frac{{{n1}}}{{{d1}}} = \\frac{{{t1}}}{{{cd}}}$\n- Second term: $\\frac{{{n2}}}{{{d2}}} = \\frac{{{t2}}}{{{cd}}}$\n- Third term: $\\frac{{{n3}}}{{{d3}}} = \\frac{{{t3}}}{{{cd}}}$\n\nStep 3 — Sum numerators step-by-step and reduce:\n- Numerator sum: ${t1} + ({t2}) + ({t3}) = {} + ({t3}) = {num_sum}$.\n- Combined fraction: $\\frac{{{num_sum}}}{{{cd}}}$, which reduces by $\\gcd(|{num_sum}|, {cd}) = {}$ to `{ans_plain}`.\n\nStep 4 — Verification via $f(x) = {a} + \\frac{{{}}}{{x - {shift}}}$:\nRe-evaluating ${a} + \\frac{{{}}}{{-1 - {shift}}} + {a} + \\frac{{{}}}{{-{shift}}} + {a} + \\frac{{{}}}{{1 - {shift}}}$ yields the exact same value `{ans_plain}`.",
                        -a - b,
                        -1 - shift,
                        fmt_frac_plain(n1, d1),
                        fmt_frac_plain(n2, d2),
                        a - b,
                        1 - shift,
                        fmt_frac_plain(n3, d3),
                        t1 + t2,
                        gcd_i64(num_sum, cd),
                        a * shift - b,
                        a * shift - b,
                        a * shift - b,
                        a * shift - b
                    ),
                    format!(
                        "Evaluating each term:\n\\[ f(-1) + f(0) + f(1) = \\frac{{{t1}}}{{{cd}}} + \\frac{{{t2}}}{{{cd}}} + \\frac{{{t3}}}{{{cd}}} = \\frac{{{num_sum}}}{{{cd}}} = {ans_tex}. \\]\n\n\\[ \\boxed{{{ans_tex}}} \\]"
                    ),
                )
            }
            3 => {
                // Proper divisor sum S(N) = sigma(N) - N cross-checked by grouped partial sums
                let primes = [7i64, 11, 13, 17, 19, 23, 29, 31, 37, 41];
                let p = primes[(k as usize) % primes.len()];
                let e2 = 2 + (k % 2); // 2^2 or 2^3
                let pow2 = 1i64 << e2;
                let n = pow2 * 3 * p;
                let sum_2 = (1i64 << (e2 + 1)) - 1; // 7 or 15
                let sigma = sum_2 * (1 + 3) * (1 + p);
                let proper = sigma - n;
                let mut divs = Vec::new();
                for d in 1..n {
                    if n % d == 0 {
                        divs.push(d);
                    }
                }
                let direct_sum: i64 = divs.iter().sum();
                debug_assert_eq!(proper, direct_sum);
                (
                    format!(
                        "Find the sum of all positive proper divisors of ${n}$ (all positive divisors of ${n}$ excluding ${n}$ itself)."
                    ),
                    format!(
                        "Step 1 — Prime factorization of ${n}$:\nDivide by powers of 2: ${n} / {pow2} = {}$. Divide by 3: ${} / 3 = {p}$, which is prime.\nThus ${n} = 2^{e2} \\times 3^1 \\times {p}^1$.\n\nStep 2 — Multiplicative divisor-sum formula $\\sigma({n})$:\n- $\\sigma(2^{e2}) = {} = {sum_2}$\n- $\\sigma(3^1) = 1 + 3 = 4$\n- $\\sigma({p}^1) = 1 + {p} = {}$\n- $\\sigma({n}) = {sum_2} \\times 4 \\times {} = {} \\times {} = {sigma}$.\n\nStep 3 — Subtract ${n}$ itself for proper divisors:\n$S({n}) = \\sigma({n}) - {n} = {sigma} - {n} = {proper}$.\n\nStep 4 — Independent verification by listing all {} proper divisors `{}` in small groups:\nExplicit sum of the {} proper divisors equals `{direct_sum}`, matching `{proper}` exactly.",
                        3 * p,
                        3 * p,
                        (0..=e2)
                            .map(|i| (1i64 << i).to_string())
                            .collect::<Vec<_>>()
                            .join(" + "),
                        1 + p,
                        1 + p,
                        sum_2 * 4,
                        1 + p,
                        divs.len(),
                        fmt_vec(&divs),
                        divs.len()
                    ),
                    format!(
                        "Factoring ${n} = 2^{e2} \\cdot 3 \\cdot {p}$, the sum of all positive divisors is $\\sigma({n}) = {sum_2} \\cdot 4 \\cdot {} = {sigma}$. Subtracting ${n}$ gives the sum of proper divisors:\n\\[ S({n}) = {sigma} - {n} = {proper}. \\]\n\n\\[ \\boxed{{{proper}}} \\]",
                        1 + p
                    ),
                )
            }
            4 => {
                // 3D symmetric line equations -> direction vectors via parameter t -> orthogonality (v1 · v2 = 2pq + 2pq - 4pq = 0)
                let p = 2 + (k % 5);
                let q = 3 + (k % 4);
                let (v1x, v1y, v1z) = (p, 2 * q, -2 * p);
                let (v2x, v2y, v2z) = (2 * q, p, 2 * q);
                debug_assert_eq!(v1x * v2x + v1y * v2y + v1z * v2z, 0);
                let l1 = 2 * p * q;
                let (c1x, c1y, c1z) = (l1 / v1x, l1 / v1y, l1 / v1z); // c1x * x = c1y * y = c1z * z = l1 * t
                let (c2x, c2y, c2z) = (l1 / v2x, l1 / v2y, l1 / v2z);
                (
                    format!(
                        "Find the angle in degrees between the two lines in $\\mathbb{{R}}^3$ given by ${c1x}x = {c1y}y = {c1z}z$ and ${c2x}x = {c2y}y = {c2z}z$."
                    ),
                    format!(
                        "Step 1 — Parameterize Line 1 (${c1x}x = {c1y}y = {c1z}z = {l1}t$):\nDo NOT read coefficients directly as coordinates; set the common ratio equal to ${l1}t$:\n- $x = \\frac{{{l1}t}}{{{c1x}}} = {v1x}t$\n- $y = \\frac{{{l1}t}}{{{c1y}}} = {v1y}t$\n- $z = \\frac{{{l1}t}}{{{c1z}}} = {v1z}t$\nDirection vector: $\\mathbf{{v}}_1 = \\langle {v1x}, {v1y}, {v1z} \\rangle$. Check: ${c1x}({v1x}) = {l1}$, ${c1y}({v1y}) = {l1}$, ${c1z}({v1z}) = {l1}$.\n\nStep 2 — Parameterize Line 2 (${c2x}x = {c2y}y = {c2z}z = {l1}s$):\n- $x = \\frac{{{l1}s}}{{{c2x}}} = {v2x}s$\n- $y = \\frac{{{l1}s}}{{{c2y}}} = {v2y}s$\n- $z = \\frac{{{l1}s}}{{{c2z}}} = {v2z}s$\nDirection vector: $\\mathbf{{v}}_2 = \\langle {v2x}, {v2y}, {v2z} \\rangle$. Check: ${c2x}({v2x}) = {l1}$, ${c2y}({v2y}) = {l1}$, ${c2z}({v2z}) = {l1}$.\n\nStep 3 — Compute the dot product $\\mathbf{{v}}_1 \\cdot \\mathbf{{v}}_2$:\n$\\mathbf{{v}}_1 \\cdot \\mathbf{{v}}_2 = ({v1x})({v2x}) + ({v1y})({v2y}) + ({v1z})({v2z}) = {} + {} + ({}) = 0$.\n\nStep 4 — Conclude angle & verify:\nSince $\\mathbf{{v}}_1 \\cdot \\mathbf{{v}}_2 = 0$ and both vectors are non-zero, $\\cos\\theta = 0$, so the lines are perpendicular ($\\theta = 90^\\circ$).",
                        v1x * v2x,
                        v1y * v2y,
                        v1z * v2z
                    ),
                    format!(
                        "Setting the first equation equal to ${l1}t$ gives $\\mathbf{{v}}_1 = \\langle {v1x}, {v1y}, {v1z} \\rangle$, and setting the second equal to ${l1}s$ gives $\\mathbf{{v}}_2 = \\langle {v2x}, {v2y}, {v2z} \\rangle$. Their dot product is:\n\\[ \\mathbf{{v}}_1 \\cdot \\mathbf{{v}}_2 = ({v1x})({v2x}) + ({v1y})({v2y}) + ({v1z})({v2z}) = 0 \\implies \\theta = 90^\\circ. \\]\n\n\\[ \\boxed{{90}} \\]"
                    ),
                )
            }
            5 => {
                // Telescoping finite series with shifted lower index: sum_{n=start}^{end} 1 / (n*(n+1))
                let start = 2 + (k % 5);
                let terms = 8 + k * 2;
                let end = start + terms - 1;
                // sum = 1/start - 1/(end + 1) = (end + 1 - start) / (start * (end + 1)) = terms / (start * (end + 1))
                let num = terms;
                let den = start * (end + 1);
                let ans_tex = fmt_frac_tex(num, den);
                let ans_plain = fmt_frac_plain(num, den);
                (
                    format!(
                        "Compute the exact value of the finite sum $\\sum_{{n={start}}}^{{{end}}} \\frac{{1}}{{n(n+1)}}$ as a simplified fraction."
                    ),
                    format!(
                        "Step 1 — Partial-fraction decomposition:\nRewrite the summand using $\\frac{{1}}{{n(n+1)}} = \\frac{{1}}{{n}} - \\frac{{1}}{{n+1}}$.\n\nStep 2 — Watch the starting index $n = {start}$ and ending index $n = {end}$ carefully:\nWrite out the first two and last two terms:\n$\\left(\\frac{{1}}{{{start}}} - \\frac{{1}}{{{}}}\\right) + \\left(\\frac{{1}}{{{}}} - \\frac{{1}}{{{}}}\\right) + \\dots + \\left(\\frac{{1}}{{{end}}} - \\frac{{1}}{{{}}}\\right)$.\n\nStep 3 — Cancel interior telescoping pairs:\nEvery interior fraction $-\\frac{{1}}{{k}} + \\frac{{1}}{{k}}$ cancels, leaving ONLY the very first positive term $\\frac{{1}}{{{start}}}$ and the very last negative term $-\\frac{{1}}{{{}}}$:\n$S = \\frac{{1}}{{{start}}} - \\frac{{1}}{{{}}} = \\frac{{{} - {start}}}{{{start} \\times {}}} = \\frac{{{num}}}{{{den}}}$.\n\nStep 4 — Reduce and verify first-term boundary:\n$\\gcd({num}, {den}) = {}$, giving `{ans_plain}`. Notice the number of terms is ${end} - {start} + 1 = {terms}$, matching the unreduced numerator `{num}`.",
                        start + 1,
                        start + 1,
                        start + 2,
                        end + 1,
                        end + 1,
                        end + 1,
                        end + 1,
                        end + 1,
                        gcd_i64(num, den)
                    ),
                    format!(
                        "Using partial fractions $\\frac{{1}}{{n(n+1)}} = \\frac{{1}}{{n}} - \\frac{{1}}{{n+1}}$, the sum telescopes from $n={start}$ to $n={end}$:\n\\[ \\sum_{{n={start}}}^{{{end}}} \\left(\\frac{{1}}{{n}} - \\frac{{1}}{{n+1}}\\right) = \\frac{{1}}{{{start}}} - \\frac{{1}}{{{}}} = \\frac{{{num}}}{{{den}}} = {ans_tex}. \\]\n\n\\[ \\boxed{{{ans_tex}}} \\]",
                        end + 1
                    ),
                )
            }
            6 => {
                // Auxiliary polynomial interpolation: degree 4 polynomial p(x) with (x+1)*p(x) = x for x = 1,2,3,4,5 -> find p(6)
                let c = 1 + (k % 4);
                // Suppose p(x) has degree 4 and p(n) = n / (n + c) for n = 1, 2, 3, 4, 5. Find p(6).
                // Q(x) = (x + c)*p(x) - x has degree 5 and roots 1, 2, 3, 4, 5 -> Q(x) = A*(x-1)(x-2)(x-3)(x-4)(x-5).
                // Evaluate at x = -c: Q(-c) = 0*p(-c) - (-c) = c.
                // Product at -c: (-c-1)(-c-2)(-c-3)(-c-4)(-c-5) = -(c+1)(c+2)(c+3)(c+4)(c+5).
                // So A = -c / prod_neg.
                // At x = 6: Q(6) = A * 5! = -120 * c / [(c+1)(c+2)(c+3)(c+4)(c+5)].
                // Wait: let's keep denominators super crisp with degree 3!
                // Degree 3 polynomial p(x) with p(n) = n / (n + c) for n = 1, 2, 3, 4; find p(5).
                // Q(x) = (x + c)p(x) - x has degree 4, roots 1,2,3,4 => Q(x) = A(x-1)(x-2)(x-3)(x-4).
                // At x = -c: Q(-c) = c = A * (-c-1)(-c-2)(-c-3)(-c-4) = A * (c+1)(c+2)(c+3)(c+4).
                // So A = c / [(c+1)(c+2)(c+3)(c+4)].
                // At x = 5: Q(5) = A * 24 = (5 + c)*p(5) - 5 => (5 + c)*p(5) = 5 + 24*c / P, where P = (c+1)(c+2)(c+3)(c+4).
                let prod_c = (c + 1) * (c + 2) * (c + 3) * (c + 4);
                let q5_num = 24 * c;
                let rhs_num = 5 * prod_c + q5_num;
                let p5_den = (5 + c) * prod_c;
                let ans_tex = fmt_frac_tex(rhs_num, p5_den);
                let ans_plain = fmt_frac_plain(rhs_num, p5_den);
                (
                    format!(
                        "Let $p(x)$ be a polynomial of degree $3$ such that $p(n) = \\frac{{n}}{{n + {c}}}$ for $n = 1, 2, 3, 4$. Find $p(5)$ as a simplified fraction."
                    ),
                    format!(
                        "Step 1 — Construct an auxiliary polynomial $Q(x)$ to clear denominators:\nDefine $Q(x) = (x + {c})p(x) - x$. Since $\\deg(p) = 3$, $\\deg(Q) = 4$.\nFor $n \\in \\{{1, 2, 3, 4\\}}$, $Q(n) = (n + {c})\\frac{{n}}{{n + {c}}} - n = 0$, so $1, 2, 3, 4$ are all four roots of $Q(x)$:\n$Q(x) = A(x - 1)(x - 2)(x - 3)(x - 4)$.\n\nStep 2 — Pin down the leading constant $A$ by evaluating at $x = -{c}$ (where $x + {c} = 0$):\n- From the definition: $Q(-{c}) = (-{c} + {c})p(-{c}) - (-{c}) = {c}$.\n- From the factored form: $Q(-{c}) = A(-{c}-1)(-{c}-2)(-{c}-3)(-{c}-4) = A({c}+1)({c}+2)({c}+3)({c}+4) = {prod_c}A$.\nThus $A = \\frac{{{c}}}{{{prod_c}}}$.\n\nStep 3 — Evaluate $Q(5)$ and solve for $p(5)$:\n- $Q(5) = A(4)(3)(2)(1) = 24A = \\frac{{{q5_num}}}{{{prod_c}}}$.\n- Since $Q(5) = (5 + {c})p(5) - 5 = {}p(5) - 5$, we get:\n  ${}p(5) = 5 + \\frac{{{q5_num}}}{{{prod_c}}} = \\frac{{{} + {q5_num}}}{{{prod_c}}} = \\frac{{{rhs_num}}}{{{prod_c}}}$.\n- Divide by ${}$: $p(5) = \\frac{{{rhs_num}}}{{{p5_den}}} = $ `{ans_plain}`.\n\nStep 4 — Verification:\nAt $c = {c}$, all 4 signs in $(-{c}-j)$ are negative so $(-1)^4 = +1 > 0$, confirming $A > 0$, and $\\gcd({rhs_num}, {p5_den}) = {}$ yields reduced fraction `{ans_plain}`.",
                        5 + c,
                        5 + c,
                        5 * prod_c,
                        5 + c,
                        gcd_i64(rhs_num, p5_den)
                    ),
                    format!(
                        "Let $Q(x) = (x + {c})p(x) - x = A(x-1)(x-2)(x-3)(x-4)$. Setting $x = -{c}$ gives $Q(-{c}) = {c} = {prod_c}A \\implies A = \\frac{{{c}}}{{{prod_c}}}$. At $x = 5$:\n\\[ {}p(5) - 5 = 24A = \\frac{{{q5_num}}}{{{prod_c}}} \\implies p(5) = \\frac{{{rhs_num}}}{{{p5_den}}} = {ans_tex}. \\]\n\n\\[ \\boxed{{{ans_tex}}} \\]",
                        5 + c
                    ),
                )
            }
            7 => {
                // Exact Harmonic Mean Round-Trip Speed (NO integer truncation — reduced fraction or exact integer!)
                let v1 = 30 + k * 10;
                let v2 = v1 + 30;
                let num = 2 * v1 * v2;
                let den = v1 + v2;
                let ans_tex = fmt_frac_tex(num, den);
                let ans_plain = fmt_frac_plain(num, den);
                let lcm_d = (v1 * v2) / gcd_i64(v1, v2);
                let t1 = lcm_d / v1;
                let t2 = lcm_d / v2;
                debug_assert_eq!(reduce_frac(2 * lcm_d, t1 + t2), reduce_frac(num, den));
                (
                    format!(
                        "A train travels from station P to station Q at ${v1}$ km/h and returns immediately along the same track at ${v2}$ km/h. What is its average speed for the entire round trip in km/h (as an exact integer or simplified fraction)?"
                    ),
                    format!(
                        "Step 1 — Formula for round-trip average speed:\nAverage speed equals total distance divided by total time (NOT the arithmetic mean). For one-way distance $D$, total distance is $2D$ and total time is $\\frac{{D}}{{{v1}}} + \\frac{{D}}{{{v2}}}$.\n\nStep 2 — Compute the harmonic mean exactly without rounding:\n$v_{{\\text{{avg}}}} = \\frac{{2}}{{\\frac{{1}}{{{v1}}} + \\frac{{1}}{{{v2}}}}} = \\frac{{2 \\times {v1} \\times {v2}}}{{{v1} + {v2}}} = \\frac{{{num}}}{{{den}}}$.\n\nStep 3 — Simplify by greatest common divisor:\n$\\gcd({num}, {den}) = {}$, so $\\frac{{{num}}}{{{den}}}$ reduces to `{ans_plain}`.\n\nStep 4 — Verification with concrete distance $D = {lcm_d}$ km:\n- Outbound time: ${lcm_d} / {v1} = {t1}$ h.\n- Return time: ${lcm_d} / {v2} = {t2}$ h.\n- Total distance / total time: $\\frac{{{}}}{{{t1} + {t2}}} = \\frac{{{}}}{{{}}} = $ `{ans_plain}`. Matches.",
                        gcd_i64(num, den),
                        2 * lcm_d,
                        2 * lcm_d,
                        t1 + t2
                    ),
                    format!(
                        "The round-trip average speed is the harmonic mean of ${v1}$ and ${v2}$:\n\\[ v_{{\\text{{avg}}}} = \\frac{{2({v1})({v2})}}{{{v1} + {v2}}} = \\frac{{{num}}}{{{den}}} = {ans_tex}. \\]\n\n\\[ \\boxed{{{ans_tex}}} \\]"
                    ),
                )
            }
            8 => {
                // Chinese Remainder Theorem (3 coprime moduli or 2 larger coprime moduli with full check)
                let m1 = 5 + (k % 2) * 2; // 5 or 7
                let m2 = if m1 == 5 { 7 } else { 9 };
                let m3 = 4i64;
                let r1 = 1 + (k % (m1 - 1));
                let r2 = 2 + (k % (m2 - 2));
                let r3 = (k % 3) + 1;
                let period = m1 * m2 * m3;
                let mut x = 1i64;
                while !(x % m1 == r1 && x % m2 == r2 && x % m3 == r3) {
                    x += 1;
                }
                let mut step12 = r2;
                while step12 % m1 != r1 {
                    step12 += m2;
                }
                (
                    format!(
                        "Find the smallest positive integer $x$ satisfying $x \\equiv {r1} \\pmod{{{m1}}}$, $x \\equiv {r2} \\pmod{{{m2}}}$, and $x \\equiv {r3} \\pmod{{{m3}}}$."
                    ),
                    format!(
                        "Step 1 — Combine the first two congruences ($\\gcd({m1}, {m2}) = 1$):\nWrite $x = {m2}t + {r2}$ and test $t = 0, 1, 2, \\dots$ modulo ${m1}$:\nFirst match occurs at $x \\equiv {step12} \\pmod{{{}}}$ since ${step12} = {} \\times {m1} + {r1}$ and ${step12} = {} \\times {m2} + {r2}$.\n\nStep 2 — Incorporate $x \\equiv {r3} \\pmod{{{m3}}}$:\nNow write $x = {}u + {step12}$ and reduce modulo ${m3}$:\nTesting $u = 0, 1, 2, 3$ yields the least positive solution $x = {x}$ (within the unique period $\\text{{lcm}}({m1}, {m2}, {m3}) = {period}$).\n\nStep 3 — Back-substitution verification:\n- ${x} = {} \\times {m1} + {r1} \\implies {x} \\equiv {r1} \\pmod{{{m1}}}$ ✓\n- ${x} = {} \\times {m2} + {r2} \\implies {x} \\equiv {r2} \\pmod{{{m2}}}$ ✓\n- ${x} = {} \\times {m3} + {r3} \\implies {x} \\equiv {r3} \\pmod{{{m3}}}$ ✓\n- Since $1 \\le {x} \\le {period}$, ${x}$ is strictly the smallest positive solution.",
                        m1 * m2,
                        step12 / m1,
                        step12 / m2,
                        m1 * m2,
                        x / m1,
                        x / m2,
                        x / m3
                    ),
                    format!(
                        "Combining $x \\equiv {r1} \\pmod{{{m1}}}$ and $x \\equiv {r2} \\pmod{{{m2}}}$ gives $x \\equiv {step12} \\pmod{{{}}}$. Stepping by ${}$ modulo ${m3}$ gives the least positive solution:\n\\[ x = {x}. \\]\n\n\\[ \\boxed{{{x}}} \\]",
                        m1 * m2,
                        m1 * m2
                    ),
                )
            }
            9 => {
                // Stars-and-bars with distinct lower bounds: x >= 1, y >= 2, z >= 3, w >= 1
                let b1 = 1i64;
                let b2 = 2 + (k % 2);
                let b3 = 3i64;
                let b4 = 1 + (k % 3);
                let b_sum = b1 + b2 + b3 + b4;
                let rem = 8 + k;
                let n = b_sum + rem;
                // C(rem + 3, 3)
                let ways = ((rem + 3) * (rem + 2) * (rem + 1)) / 6;
                (
                    format!(
                        "How many ordered quadruples of integers $(x, y, z, w)$ satisfy $x + y + z + w = {n}$ subject to $x \\ge {b1}$, $y \\ge {b2}$, $z \\ge {b3}$, and $w \\ge {b4}$?"
                    ),
                    format!(
                        "Step 1 — Shift variables to non-negative integers:\nDefine $x' = x - {b1} \\ge 0$, $y' = y - {b2} \\ge 0$, $z' = z - {b3} \\ge 0$, and $w' = w - {b4} \\ge 0$.\nSum of lower bounds: ${b1} + {b2} + {b3} + {b4} = {b_sum}$.\n\nStep 2 — Rewrite the target sum:\n$x' + y' + z' + w' = {n} - {b_sum} = {rem}$.\n\nStep 3 — Apply non-negative Stars-and-Bars for $k = 4$ variables:\nThe number of non-negative integer solutions is $\\binom{{{rem} + 4 - 1}}{{4 - 1}} = \\binom{{{}}}{{3}}$.\nCompute carefully:\n$\\binom{{{}}}{{3}} = \\frac{{{} \\times {} \\times {}}}{{6}} = \\frac{{{}}}{{6}} = {ways}$.\n\nStep 4 — Verification:\n${} \\times {} \\times {} = {}$ is divisible by $6$, and at remainder $0$ the formula gives $\\binom{{3}}{{3}} = 1$.",
                        rem + 3,
                        rem + 3,
                        rem + 3,
                        rem + 2,
                        rem + 1,
                        (rem + 3) * (rem + 2) * (rem + 1),
                        rem + 3,
                        rem + 2,
                        rem + 1,
                        (rem + 3) * (rem + 2) * (rem + 1)
                    ),
                    format!(
                        "Substituting shifted non-negative variables subtracts ${b_sum}$ from ${n}$, leaving $x' + y' + z' + w' = {rem}$. By stars-and-bars:\n\\[ \\binom{{{rem} + 3}}{{3}} = \\frac{{{} \\cdot {} \\cdot {}}}{{6}} = {ways}. \\]\n\n\\[ \\boxed{{{ways}}} \\]",
                        rem + 3,
                        rem + 2,
                        rem + 1
                    ),
                )
            }
            10 => {
                // 2x2 Linear system solved by elimination + verified in BOTH equations
                let x = 6 + k;
                let y = -3 + (k % 7);
                let eq1 = 4 * x + 3 * y;
                let eq2 = 2 * x - 5 * y;
                let target = 2 * x + 3 * y;
                (
                    format!(
                        "Given the linear system $4x + 3y = {eq1}$ and $2x - 5y = {eq2}$, find the value of $2x + 3y$."
                    ),
                    format!(
                        "Step 1 — Eliminate $x$ between the two equations:\nMultiply the second equation $2x - 5y = {eq2}$ by $2$:\n$4x - 10y = {}$.\n\nStep 2 — Subtract from the first equation $4x + 3y = {eq1}$:\n$(4x + 3y) - (4x - 10y) = {eq1} - ({})$\n$13y = {} \\implies y = {y}$.\n\nStep 3 — Back-substitute $y = {y}$ to find $x$:\n$2x = {eq2} + 5({y}) = {eq2} + ({}) = {} \\implies x = {x}$.\n\nStep 4 — Verification in BOTH original equations before computing $2x + 3y$:\n- Eq 1: $4({x}) + 3({y}) = {} + ({}) = {eq1}$ ✓\n- Eq 2: $2({x}) - 5({y}) = {} - ({}) = {eq2}$ ✓\nNow evaluate target: $2({x}) + 3({y}) = {} + ({}) = {target}$.",
                        2 * eq2,
                        2 * eq2,
                        eq1 - 2 * eq2,
                        5 * y,
                        2 * x,
                        4 * x,
                        3 * y,
                        2 * x,
                        5 * y,
                        2 * x,
                        3 * y
                    ),
                    format!(
                        "Subtracting $2(2x - 5y) = {}$ from $4x + 3y = {eq1}$ yields $13y = {} \\implies y = {y}$ and $x = {x}$. Therefore:\n\\[ 2x + 3y = 2({x}) + 3({y}) = {target}. \\]\n\n\\[ \\boxed{{{target}}} \\]",
                        2 * eq2,
                        eq1 - 2 * eq2
                    ),
                )
            }
            11 => {
                // Arithmetic progression sum from given a_3 and a_8
                let a1 = 5 + k * 2;
                let d = 3 + (k % 5);
                let a3 = a1 + 2 * d;
                let a8 = a1 + 7 * d;
                let n = 20 + (k % 6) * 2;
                let an = a1 + (n - 1) * d;
                let sum = (n * (a1 + an)) / 2;
                let sum_alt = n * a1 + d * (n * (n - 1) / 2);
                debug_assert_eq!(sum, sum_alt);
                (
                    format!(
                        "In an arithmetic sequence, the 3rd term is ${a3}$ and the 8th term is ${a8}$. Find the sum of the first ${n}$ terms of the sequence."
                    ),
                    format!(
                        "Step 1 — Recover common difference $d$ and first term $a_1$:\n$a_8 - a_3 = 5d = {a8} - {a3} = {} \\implies d = {d}$.\nThen $a_1 = a_3 - 2d = {a3} - {} = {a1}$.\nCheck: $a_8 = {a1} + 7({d}) = {a1} + {} = {a8}$ ✓.\n\nStep 2 — Compute the ${n}$th term $a_{{{n}}}$:\n$a_{{{n}}} = a_1 + ({n} - 1)d = {a1} + {} \\times {d} = {a1} + {} = {an}$.\n\nStep 3 — Compute Gauss sum $S_{{{n}}} = \\frac{{{n}}}{{2}}(a_1 + a_{{{n}}})$:\n$S_{{{n}}} = {} \\times ({a1} + {an}) = {} \\times {} = {sum}$.\n\nStep 4 — Verification via $n a_1 + d\\frac{{n(n-1)}}{{2}}$:\n${n}({a1}) + {d}({}) = {} + {} = {sum_alt}$. Matches.",
                        5 * d,
                        2 * d,
                        7 * d,
                        n - 1,
                        (n - 1) * d,
                        n / 2,
                        n / 2,
                        a1 + an,
                        n * (n - 1) / 2,
                        n * a1,
                        d * (n * (n - 1) / 2)
                    ),
                    format!(
                        "From $a_8 - a_3 = 5d = {}$, we get $d = {d}$ and $a_1 = {a1}$. With $a_{{{n}}} = {an}$:\n\\[ S_{{{n}}} = \\frac{{{n}({a1} + {an})}}{{2}} = {sum}. \\]\n\n\\[ \\boxed{{{sum}}} \\]",
                        5 * d
                    ),
                )
            }
            12 => {
                // Base-b 4-digit conversion + Horner cross-check
                let base = 6 + (k % 4); // base 6, 7, 8, or 9
                let (d3, d2, d1, d0) = (
                    1 + (k % (base - 2)),
                    (k * 2 + 3) % base,
                    (k + 1) % base,
                    (k * 3 + 2) % base,
                );
                let b2 = base * base;
                let b3 = b2 * base;
                let val = d3 * b3 + d2 * b2 + d1 * base + d0;
                let h1 = d3 * base + d2;
                let h2 = h1 * base + d1;
                let horner = h2 * base + d0;
                debug_assert_eq!(val, horner);
                (
                    format!(
                        "Convert the base-${base}$ integer $({d3}{d2}{d1}{d0})_{{{base}}}$ to base $10$."
                    ),
                    format!(
                        "Step 1 — Write positional powers of ${base}$:\n${base}^0 = 1$, ${base}^1 = {base}$, ${base}^2 = {b2}$, ${base}^3 = {b3}$.\nAll digits $({d3}, {d2}, {d1}, {d0})$ lie strictly in $[0, {}]$.\n\nStep 2 — Evaluate place-value products and add in pairs:\n- ${d3} \\times {b3} = {}$\n- ${d2} \\times {b2} = {}$\n- ${d1} \\times {base} = {}$\n- ${d0} \\times 1 = {d0}$\nPairwise sum: $({} + {}) + ({} + {d0}) = {} + {} = {val}$.\n\nStep 3 — Independent verification by Horner's nested evaluation:\n- $({d3} \\times {base}) + {d2} = {h1}$\n- $({h1} \\times {base}) + {d1} = {h2}$\n- $({h2} \\times {base}) + {d0} = {horner}$.\nBoth methods produce `{val}`.",
                        base - 1,
                        d3 * b3,
                        d2 * b2,
                        d1 * base,
                        d3 * b3,
                        d2 * b2,
                        d1 * base,
                        d3 * b3 + d2 * b2,
                        d1 * base + d0
                    ),
                    format!(
                        "Expanding powers of ${base}$:\n\\[ ({d3}{d2}{d1}{d0})_{{{base}}} = {d3}({b3}) + {d2}({b2}) + {d1}({base}) + {d0} = {val}. \\]\n\n\\[ \\boxed{{{val}}} \\]"
                    ),
                )
            }
            13 => {
                // Block permutation in a row with adjacent-group constraint
                let total_n = 6 + (k % 3); // 6, 7, or 8 people
                let block_m = 3i64;
                let entities = total_n - block_m + 1; // 4, 5, or 6
                let fact = |m: i64| -> i64 { (1..=m).product() };
                let e_fact = fact(entities);
                let b_fact = fact(block_m);
                let ways = e_fact * b_fact;
                (
                    format!(
                        "In how many ways can ${total_n}$ distinct books be arranged on a shelf if a specific trilogy of $3$ books must remain together in any internal order?"
                    ),
                    format!(
                        "Step 1 — Bundle the constrained group into a single super-item:\nGlue the $3$ trilogy books into $1$ block. Together with the remaining ${total_n} - 3 = {}$ independent books, there are ${} + 1 = {entities}$ outer entities to permute.\n\nStep 2 — Count outer permutations and internal block permutations:\n- Outer arrangements of ${entities}$ entities: ${entities}! = {e_fact}$.\n- Internal arrangements of the $3$ distinct trilogy books: $3! = {b_fact}$.\n\nStep 3 — Multiply by the product rule and verify bounds:\n$\\text{{Total}} = {e_fact} \\times {b_fact} = {ways}$.\nVerification: unconstrained permutations equal ${total_n}! = {}$; since ${ways} < {}$ and the fraction of valid arrangements is $\\frac{{{entities}! 3!}}{{{total_n}!}} = \\frac{{6}}{{{} \\times {total_n}}}$, the count `{ways}` is consistent.",
                        total_n - 3,
                        total_n - 3,
                        fact(total_n),
                        fact(total_n),
                        total_n - 1
                    ),
                    format!(
                        "Treating the $3$ trilogy books as one block yields ${entities}$ items to arrange in ${entities}! = {e_fact}$ ways, times $3! = {b_fact}$ internal orderings:\n\\[ {entities}! \\times 3! = {e_fact} \\times {b_fact} = {ways}. \\]\n\n\\[ \\boxed{{{ways}}} \\]"
                    ),
                )
            }
            14 => {
                // Complex number product + Lagrange modulus-squared verification
                let (a, b) = (3 + k, -2 - (k % 4));
                let (c, d) = (2 + (k % 3), 5 + k);
                let re = a * c - b * d;
                let im = a * d + b * c;
                let mod1 = a * a + b * b;
                let mod2 = c * c + d * d;
                let mod_prod = re * re + im * im;
                debug_assert_eq!(mod1 * mod2, mod_prod);
                let im_fmt = if im >= 0 {
                    format!("{re} + {im}i")
                } else {
                    format!("{re} - {}i", -im)
                };
                (
                    format!(
                        "Compute the complex product $({a} - {}i)({c} + {d}i)$ in the standard form $u + vi$, and find $u + v$.",
                        -b
                    ),
                    format!(
                        "Step 1 — Expand $({a} + ({b})i)({c} + {d}i)$ using $i^2 = -1$:\n- Real part $u = ({a})({c}) - ({b})({d}) = {} - ({}) = {re}$.\n- Imaginary part $v = ({a})({d}) + ({b})({c}) = {} + ({}) = {im}$.\nSo the product is ${im_fmt}$.\n\nStep 2 — Independent verification via $|z_1 z_2|^2 = |z_1|^2 |z_2|^2$:\n- $|z_1|^2 = {a}^2 + ({b})^2 = {} + {} = {mod1}$.\n- $|z_2|^2 = {c}^2 + {d}^2 = {} + {} = {mod2}$.\n- $|z_1|^2 |z_2|^2 = {mod1} \\times {mod2} = {mod_prod}$.\n- $|u + vi|^2 = {re}^2 + ({im})^2 = {} + {} = {mod_prod}$ ✓. Exact match confirms zero sign error!\n\nStep 3 — Compute $u + v$:\n$u + v = {re} + ({im}) = {}.$",
                        a * c,
                        b * d,
                        a * d,
                        b * c,
                        a * a,
                        b * b,
                        c * c,
                        d * d,
                        re * re,
                        im * im,
                        re + im
                    ),
                    format!(
                        "Expanding $({a} - {}i)({c} + {d}i)$ gives $u = {} - ({}) = {re}$ and $v = {} + ({}) = {im}$, so $u + vi = {im_fmt}$ and:\n\\[ u + v = {re} + ({im}) = {}. \\]\n\n\\[ \\boxed{{{}}} \\]",
                        -b,
                        a * c,
                        b * d,
                        a * d,
                        b * c,
                        re + im,
                        re + im
                    ),
                )
            }
            15 => {
                // Radical equation with extraneous root rejection: x - c = sqrt(2*r_ext_diff ...):
                // Construct sqrt(m - 2x) = x - c so squaring gives x^2 - (2c - 2)x + (c^2 - m) = 0
                // Pick valid root r_ok = c + t (t >= 1 -> RHS = t > 0) and extraneous root r_bad = c - t - 2 (RHS = -t - 2 < 0)!
                // Wait: r_ok + r_bad = 2c - 2 => (c + t) + (c - t - 2) = 2c - 2 ALWAYS!!
                // And c^2 - m = r_ok * r_bad => m = c^2 - (c + t)(c - t - 2) = c^2 - (c^2 - 2c - t^2 - 2t) = 2c + t^2 + 2t > 0!
                // Check at r_ok: m - 2*r_ok = 2c + t^2 + 2t - 2c - 2t = t^2, sqrt(t^2) = t = r_ok - c!
                // Check at r_bad: m - 2*r_bad = 2c + t^2 + 2t - 2c + 2t + 4 = (t + 2)^2, principal sqrt = t + 2, while r_bad - c = -(t + 2) < 0 (EXTRANEOUS)!
                let c = 4 + k;
                let t = 1 + (k % 3);
                let r_ok = c + t;
                let r_bad = c - t - 2;
                let m = 2 * c + t * t + 2 * t;
                let b_coef = 2 * c - 2;
                let const_coef = c * c - m;
                debug_assert_eq!(m - 2 * r_ok, t * t);
                debug_assert_eq!(r_ok + r_bad, b_coef);
                debug_assert_eq!(r_ok * r_bad, const_coef);
                (
                    format!(
                        "Find the sum of all real solutions $x$ to the radical equation $x - {c} = \\sqrt{{{m} - 2x}}$."
                    ),
                    format!(
                        "Step 1 — Domain constraint before squaring:\nSince $\\sqrt{{{m} - 2x}} \\ge 0$ denotes the principal non-negative square root, any valid solution MUST satisfy $x - {c} \\ge 0 \\implies x \\ge {c}$ (as well as ${m} - 2x \\ge 0$).\n\nStep 2 — Square both sides and solve the resulting quadratic:\n$(x - {c})^2 = {m} - 2x$\n$x^2 - {}x + {} = {m} - 2x$\n$x^2 - {b_coef}x + ({const_coef}) = 0$.\nFactoring $(x - {r_ok})(x - ({r_bad})) = 0$ (check sum ${r_ok} + ({r_bad}) = {b_coef}$, product $({r_ok})({r_bad}) = {const_coef}$) gives candidate roots $x = {r_ok}$ and $x = {r_bad}$.\n\nStep 3 — Substitute BOTH candidates back into the original equation to filter extraneous roots:\n- Test $x = {r_ok}$: LHS $= {r_ok} - {c} = {t}$; RHS $= \\sqrt{{{m} - 2({r_ok})}} = \\sqrt{{{}}} = {t}$. Valid! ✓\n- Test $x = {r_bad}$: LHS $= {r_bad} - {c} = -{}$; RHS $= \\sqrt{{{m} - 2({r_bad})}} = \\sqrt{{{}}} = +{}$. LHS $\\ne$ RHS, so $x = {r_bad}$ is extraneous! ✗\n\nStep 4 — Conclusion:\nThe unique real solution is $x = {r_ok}$, so the sum of solutions is `{r_ok}`.",
                        2 * c,
                        c * c,
                        t * t,
                        t + 2,
                        (t + 2) * (t + 2),
                        t + 2
                    ),
                    format!(
                        "Requiring $x \\ge {c}$ and squaring $(x - {c})^2 = {m} - 2x$ yields $x^2 - {b_coef}x + ({const_coef}) = (x - {r_ok})(x - ({r_bad})) = 0$. Checking both candidates rejects the extraneous root $x = {r_bad}$ ($LHS < 0$), leaving only:\n\\[ x = {r_ok}. \\]\n\n\\[ \\boxed{{{r_ok}}} \\]"
                    ),
                )
            }
            16 => {
                // Functional recurrence f(x + y) = f(x) + f(y) + a*x*y + b with given f(1) -> closed form + step check!
                // Wait: for f(x+y) = f(x) + f(y) + 2*a*x*y + b:
                // Let f(x) = a*x^2 + m*x - b: check f(x) + f(y) + 2axy + b = ax^2+mx-b + ay^2+my-b + 2axy + b = a(x+y)^2 + m(x+y) - b = f(x+y) ALWAYS!
                let a = 1 + (k % 3);
                let b = 2 + (k % 4);
                let m = 1 + (k % 5);
                let f1 = a + m - b;
                let target_n = 10 + k;
                let fn_val = a * target_n * target_n + m * target_n - b;
                let f0 = -b;
                let f2 = 4 * a + 2 * m - b;
                let f3 = 9 * a + 3 * m - b;
                debug_assert_eq!(f1 + f1 + 2 * a + b, f2);
                debug_assert_eq!(f2 + f1 + 4 * a + b, f3);
                (
                    format!(
                        "A function $f: \\mathbb{{Z}} \\to \\mathbb{{Z}}$ satisfies $f(x + y) = f(x) + f(y) + {}xy + {b}$ for all integers $x, y$, and $f(1) = {f1}$. Compute $f({target_n})$.",
                        2 * a
                    ),
                    format!(
                        "Step 1 — Determine $f(0)$ and small values:\nSet $x = 1, y = 0$: $f(1) = f(1) + f(0) + 0 + {b} \\implies f(0) = -{b}$.\n\nStep 2 — Telescoping recurrence $f(n) - f(n - 1)$:\nSet $x = n - 1, y = 1$:\n$f(n) - f(n - 1) = f(1) + {}(n - 1) + {b} = {f1} + {}n - {} + {b}$.\nNotice ${f1} + {b} = {a} + {m} = {}$, so:\n$f(n) - f(n - 1) = {}n + ({})$.\n\nStep 3 — Sum from $k = 1$ to $n = {target_n}$ starting from $f(0) = {f0}$:\n$f(n) = f(0) + \\sum_{{k=1}}^n ({}k + ({})) = -{b} + {} \\cdot \\frac{{n(n+1)}}{{2}} + ({})n = {a}n^2 + {m}n - {b}$.\nEvaluate at $n = {target_n}$:\n$f({target_n}) = {a}({target_n}^2) + {m}({target_n}) - {b} = {} + {} - {b} = {fn_val}$.\n\nStep 4 — Verification against direct step-by-step recurrence at $n = 1, 2, 3$:\n- Formula at $n=1$: ${a}(1) + {m}(1) - {b} = {f1}$ ✓\n- Recurrence $f(2) = 2f(1) + {} + {b} = {f2}$; formula ${a}(4) + {m}(2) - {b} = {f2}$ ✓\n- Recurrence $f(3) = f(2) + f(1) + {} + {b} = {f3}$; formula ${a}(9) + {m}(3) - {b} = {f3}$ ✓.",
                        2 * a,
                        2 * a,
                        2 * a,
                        a + m,
                        2 * a,
                        m - a,
                        2 * a,
                        m - a,
                        2 * a,
                        m - a,
                        a * target_n * target_n,
                        m * target_n,
                        2 * a,
                        4 * a
                    ),
                    format!(
                        "Setting $y = 0$ gives $f(0) = -{b}$, and telescoping $f(n) - f(n-1) = f(1) + {}(n-1) + {b}$ yields the closed form $f(n) = {a}n^2 + {m}n - {b}$. Evaluating at $n = {target_n}$:\n\\[ f({target_n}) = {a}({target_n})^2 + {m}({target_n}) - {b} = {fn_val}. \\]\n\n\\[ \\boxed{{{fn_val}}} \\]",
                        2 * a
                    ),
                )
            }
            _ => {
                // Binomial expansion constant term: (a*x^3 - b / x^2)^5 -> r = 3, term = -10 * a^2 * b^3
                let a = 2 + (k % 5);
                let b = 1 + (k % 3);
                // C(5, 3) = 10, power = 3*(5 - r) - 2*r = 15 - 5r = 0 => r = 3
                let binom = 10i64;
                let a_pow = a * a;
                let b_pow = b * b * b;
                let coeff = -binom * a_pow * b_pow;
                (
                    format!(
                        "Find the constant term (the term independent of $x$) in the expansion of $\\left({a}x^3 - \\frac{{{b}}}{{x^2}}\\right)^5$."
                    ),
                    format!(
                        "Step 1 — Write the general $(r + 1)$th term using the Binomial Theorem:\n$T_r = \\binom{{5}}{{r}} ({a}x^3)^{{5 - r}} \\left(-\\frac{{{b}}}{{x^2}}\\right)^r = \\binom{{5}}{{r}} {a}^{{5 - r}} (-{b})^r x^{{3(5 - r) - 2r}}$.\n\nStep 2 — Solve for the exponent of $x$ equal to $0$:\n$3(5 - r) - 2r = 15 - 5r = 0 \\implies r = 3$ (valid since $0 \\le 3 \\le 5$).\n\nStep 3 — Compute each factor at $r = 3$, tracking the odd-power negative sign:\n- $\\binom{{5}}{{3}} = \\frac{{5 \\times 4}}{{2}} = {binom}$\n- ${a}^{{5 - 3}} = {a}^2 = {a_pow}$\n- $(-{b})^3 = -{b_pow}$\n- Multiply: ${binom} \\times {a_pow} \\times (-{b_pow}) = {} \\times (-{b_pow}) = {coeff}$.\n\nStep 4 — Verification:\nCheck $x$-exponents at $r = 3$: $(x^3)^2 \\cdot (x^{{-2}})^3 = x^6 \\cdot x^{{-6}} = x^0 = 1$, and $(-1)^3 = -1$, confirming `{coeff}`.",
                        binom * a_pow
                    ),
                    format!(
                        "The general term has $x$-exponent $3(5 - r) - 2r = 15 - 5r = 0 \\implies r = 3$. Evaluating at $r = 3$:\n\\[ \\binom{{5}}{{3}} ({a})^2 (-{b})^3 = 10({a_pow})(-{b_pow}) = {coeff}. \\]\n\n\\[ \\boxed{{{coeff}}} \\]"
                    ),
                )
            }
        };
        let response = format!("<think>\n{think}\n</think>\n\n{body}");
        if let Ok(Some(row)) = normalize_jsonl_row(
            &serde_json::json!({
                "id": format!("v96_math_replay_{idx}"),
                "prompt": q,
                "response": response,
                "category": "math_symbolic_replay",
                "origin": "math_symbolic_replay",
                "source": format!("v96_math_replay/{idx}"),
                "lane": "vox_codegen",
                "response_mode": "reasoning_trace",
                "task_family": "vox_reasoning",
                "rating": 5,
            })
            .to_string(),
            "math_symbolic_replay",
        ) {
            out.push(row);
        }
    }
    out
}
