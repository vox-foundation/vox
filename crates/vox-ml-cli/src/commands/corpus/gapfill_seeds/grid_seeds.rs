//! Orthogonal 2-stage AST-distinct `matrix_grid` verified problem generator (`11 x 10 = 110` singletons).

use super::super::GapfillSeed;

fn fmt_grid(g: &[Vec<i64>]) -> String {
    let rows: Vec<String> = g
        .iter()
        .map(|r| {
            let cells: Vec<String> = r.iter().map(i64::to_string).collect();
            format!("[{}]", cells.join(", "))
        })
        .collect();
    format!("[{}]", rows.join(", "))
}

#[allow(clippy::type_complexity)]
fn build_grid_stage_a(
    m_kind: usize,
    tname: &str,
) -> (
    &'static str,
    String,
    Box<dyn Fn(&[Vec<i64>]) -> Vec<Vec<i64>>>,
) {
    match m_kind {
        0 => (
            "transpose `R x C` matrix into `C x R`",
            format!(
                "fn {tname}(g: list[list[int]]) to list[list[int]] {{\n    if g.len() == 0 {{ return [] }}\n    let first_r: list[int] = g[0].unwrap()\n    let cols: int = first_r.len()\n    let mut out: list[list[int]] = []\n    for c in range(0, cols) {{\n        let mut row: list[int] = []\n        for r in range(0, g.len()) {{\n            let src_r: list[int] = g[r].unwrap()\n            row = row.push(src_r[c].unwrap())\n        }}\n        out = out.push(row)\n    }}\n    return out\n}}"
            ),
            Box::new(|g| {
                if g.is_empty() {
                    return vec![];
                }
                (0..g[0].len())
                    .map(|c| (0..g.len()).map(|r| g[r][c]).collect())
                    .collect()
            }),
        ),
        1 => (
            "mirror each row horizontally and add row index `r` to every mirrored cell",
            format!(
                "fn {tname}(g: list[list[int]]) to list[list[int]] {{\n    let mut out: list[list[int]] = []\n    for r in range(0, g.len()) {{\n        let rev: list[int] = g[r].unwrap().reversed()\n        let mut nr: list[int] = []\n        for v in rev {{ nr = nr.push(v + r) }}\n        out = out.push(nr)\n    }}\n    return out\n}}"
            ),
            Box::new(|g| {
                g.iter()
                    .enumerate()
                    .map(|(r, row)| row.iter().rev().map(|&v| v + r as i64).collect())
                    .collect()
            }),
        ),
        2 => (
            "clamp negative cells to `0` and add `1` to strictly positive cells",
            format!(
                "fn {tname}(g: list[list[int]]) to list[list[int]] {{\n    let mut out: list[list[int]] = []\n    for row in g {{\n        let mut nr: list[int] = []\n        for v in row {{\n            if v < 0 {{ nr = nr.push(0) }} else if v > 0 {{ nr = nr.push(v + 1) }} else {{ nr = nr.push(0) }}\n        }}\n        out = out.push(nr)\n    }}\n    return out\n}}"
            ),
            Box::new(|g| {
                g.iter()
                    .map(|r| {
                        r.iter()
                            .map(|&v| {
                                if v < 0 {
                                    0
                                } else if v > 0 {
                                    v + 1
                                } else {
                                    0
                                }
                            })
                            .collect()
                    })
                    .collect()
            }),
        ),
        3 => (
            "compute row-wise running prefix sums",
            format!(
                "fn {tname}(g: list[list[int]]) to list[list[int]] {{\n    let mut out: list[list[int]] = []\n    for row in g {{\n        let mut nr: list[int] = []\n        let mut s: int = 0\n        for v in row {{\n            s = s + v\n            nr = nr.push(s)\n        }}\n        out = out.push(nr)\n    }}\n    return out\n}}"
            ),
            Box::new(|g| {
                g.iter()
                    .map(|r| {
                        let mut s = 0;
                        r.iter()
                            .map(|&v| {
                                s += v;
                                s
                            })
                            .collect()
                    })
                    .collect()
            }),
        ),
        4 => (
            "add `(r * 2 + c)` coordinate bias to every cell `g[r][c]`",
            format!(
                "fn {tname}(g: list[list[int]]) to list[list[int]] {{\n    let mut out: list[list[int]] = []\n    for r in range(0, g.len()) {{\n        let row: list[int] = g[r].unwrap()\n        let mut nr: list[int] = []\n        for c in range(0, row.len()) {{\n            nr = nr.push(row[c].unwrap() + r * 2 + c)\n        }}\n        out = out.push(nr)\n    }}\n    return out\n}}"
            ),
            Box::new(|g| {
                g.iter()
                    .enumerate()
                    .map(|(r, row)| {
                        row.iter()
                            .enumerate()
                            .map(|(c, &v)| v + (r * 2 + c) as i64)
                            .collect()
                    })
                    .collect()
            }),
        ),
        5 => (
            "flip row order top-to-bottom and negate odd-indexed rows",
            format!(
                "fn {tname}(g: list[list[int]]) to list[list[int]] {{\n    let rev: list[list[int]] = g.reversed()\n    let mut out: list[list[int]] = []\n    for r in range(0, rev.len()) {{\n        let row: list[int] = rev[r].unwrap()\n        if r % 2 == 1 {{\n            let mut neg: list[int] = []\n            for v in row {{ neg = neg.push(-v) }}\n            out = out.push(neg)\n        }} else {{\n            out = out.push(row)\n        }}\n    }}\n    return out\n}}"
            ),
            Box::new(|g| {
                g.iter()
                    .rev()
                    .enumerate()
                    .map(|(r, row)| {
                        if r % 2 == 1 {
                            row.iter().map(|&v| -v).collect()
                        } else {
                            row.clone()
                        }
                    })
                    .collect()
            }),
        ),
        6 => (
            "double cells on the main diagonal `r == c` leaving off-diagonal cells unchanged",
            format!(
                "fn {tname}(g: list[list[int]]) to list[list[int]] {{\n    let mut out: list[list[int]] = []\n    for r in range(0, g.len()) {{\n        let row: list[int] = g[r].unwrap()\n        let mut nr: list[int] = []\n        for c in range(0, row.len()) {{\n            let v: int = row[c].unwrap()\n            if r == c {{ nr = nr.push(v * 2) }} else {{ nr = nr.push(v) }}\n        }}\n        out = out.push(nr)\n    }}\n    return out\n}}"
            ),
            Box::new(|g| {
                g.iter()
                    .enumerate()
                    .map(|(r, row)| {
                        row.iter()
                            .enumerate()
                            .map(|(c, &v)| if r == c { v * 2 } else { v })
                            .collect()
                    })
                    .collect()
            }),
        ),
        7 => (
            "center each row relative to its leading column `row[c] - row[0]`",
            format!(
                "fn {tname}(g: list[list[int]]) to list[list[int]] {{\n    let mut out: list[list[int]] = []\n    for row in g {{\n        if row.len() == 0 {{\n            out = out.push([])\n        }} else {{\n            let base: int = row[0].unwrap()\n            let mut nr: list[int] = []\n            for v in row {{ nr = nr.push(v - base) }}\n            out = out.push(nr)\n        }}\n    }}\n    return out\n}}"
            ),
            Box::new(|g| {
                g.iter()
                    .map(|r| {
                        if r.is_empty() {
                            vec![]
                        } else {
                            r.iter().map(|&v| v - r[0]).collect()
                        }
                    })
                    .collect()
            }),
        ),
        8 => (
            "apply checkerboard sign inversion `(-1)^(r + c) * g[r][c]`",
            format!(
                "fn {tname}(g: list[list[int]]) to list[list[int]] {{\n    let mut out: list[list[int]] = []\n    let mut r: int = 0\n    while r < g.len() {{\n        let row: list[int] = g[r].unwrap()\n        let mut nr: list[int] = []\n        for c in range(0, row.len()) {{\n            let v: int = row[c].unwrap()\n            if (r + c) % 2 == 1 {{ nr = nr.push(-v) }} else {{ nr = nr.push(v) }}\n        }}\n        out = out.push(nr)\n        r = r + 1\n    }}\n    return out\n}}"
            ),
            Box::new(|g| {
                g.iter()
                    .enumerate()
                    .map(|(r, row)| {
                        row.iter()
                            .enumerate()
                            .map(|(c, &v)| if (r + c) % 2 == 1 { -v } else { v })
                            .collect()
                    })
                    .collect()
            }),
        ),
        9 => (
            "clamp every cell into the bounded interval `[-5, 6]`",
            format!(
                "fn {tname}(g: list[list[int]]) to list[list[int]] {{\n    let mut out: list[list[int]] = []\n    for row in g {{\n        let mut nr: list[int] = []\n        for v in row {{\n            if v > 6 {{ nr = nr.push(6) }} else if v < -5 {{ nr = nr.push(-5) }} else {{ nr = nr.push(v) }}\n        }}\n        out = out.push(nr)\n    }}\n    return out\n}}"
            ),
            Box::new(|g| {
                g.iter()
                    .map(|r| r.iter().map(|&v| v.clamp(-5, 6)).collect())
                    .collect()
            }),
        ),
        10 => (
            "replace each cell with `abs(v) * 2` on even rows and `v - 1` on odd rows",
            format!(
                "fn {tname}(g: list[list[int]]) to list[list[int]] {{\n    let mut out: list[list[int]] = []\n    for r in range(0, g.len()) {{\n        let row: list[int] = g[r].unwrap()\n        let mut nr: list[int] = []\n        for v in row {{\n            if r % 2 == 0 {{\n                let mag: int = if v < 0 {{ -v }} else {{ v }}\n                nr = nr.push(mag * 2)\n            }} else {{\n                nr = nr.push(v - 1)\n            }}\n        }}\n        out = out.push(nr)\n    }}\n    return out\n}}"
            ),
            Box::new(|g| {
                g.iter()
                    .enumerate()
                    .map(|(r, row)| {
                        row.iter()
                            .map(|&v| if r % 2 == 0 { v.abs() * 2 } else { v - 1 })
                            .collect()
                    })
                    .collect()
            }),
        ),
        11 => (
            "rotate each non-empty row left by 1 column (`row[1..] ++ [row[0]]`)",
            format!(
                "fn {tname}(g: list[list[int]]) to list[list[int]] {{\n    let mut out: list[list[int]] = []\n    for row in g {{\n        if row.len() <= 1 {{\n            out = out.push(row)\n        }} else {{\n            let mut nr: list[int] = []\n            for c in range(1, row.len()) {{ nr = nr.push(row[c].unwrap()) }}\n            nr = nr.push(row[0].unwrap())\n            out = out.push(nr)\n        }}\n    }}\n    return out\n}}"
            ),
            Box::new(|g| {
                g.iter()
                    .map(|r| {
                        if r.len() <= 1 {
                            r.clone()
                        } else {
                            let mut nr = r[1..].to_vec();
                            nr.push(r[0]);
                            nr
                        }
                    })
                    .collect()
            }),
        ),
        _ => (
            "compute horizontal adjacent sums `row[c] + row[c - 1]` (`row[0]` kept at column `0`)",
            format!(
                "fn {tname}(g: list[list[int]]) to list[list[int]] {{\n    let mut out: list[list[int]] = []\n    for row in g {{\n        let mut nr: list[int] = []\n        for c in range(0, row.len()) {{\n            if c == 0 {{ nr = nr.push(row[0].unwrap()) }} else {{ nr = nr.push(row[c].unwrap() + row[c - 1].unwrap()) }}\n        }}\n        out = out.push(nr)\n    }}\n    return out\n}}"
            ),
            Box::new(|g| {
                g.iter()
                    .map(|r| {
                        (0..r.len())
                            .map(|c| if c == 0 { r[0] } else { r[c] + r[c - 1] })
                            .collect()
                    })
                    .collect()
            }),
        ),
    }
}

#[allow(clippy::type_complexity)]
fn build_grid_stage_b(
    r_kind: usize,
    tname: &str,
    rname: &str,
) -> (&'static str, String, Box<dyn Fn(&[Vec<i64>]) -> i64>) {
    match r_kind {
        0 => (
            "return main diagonal trace `sum(m[i][i])` plus row count",
            format!(
                "fn {rname}(g: list[list[int]]) to int {{\n    let m: list[list[int]] = {tname}(g)\n    if m.len() == 0 {{ return 0 }}\n    let mut tr: int = 0\n    for i in range(0, m.len()) {{\n        let row: list[int] = m[i].unwrap()\n        if i < row.len() {{ tr = tr + row[i].unwrap() }}\n    }}\n    return tr + m.len()\n}}"
            ),
            Box::new(|m| {
                if m.is_empty() {
                    0
                } else {
                    (0..m.len())
                        .filter_map(|i| m[i].get(i).copied())
                        .sum::<i64>()
                        + m.len() as i64
                }
            }),
        ),
        1 => (
            "return `max_row_sum - min_row_sum` spread (`0` if empty)",
            format!(
                "fn {rname}(g: list[list[int]]) to int {{\n    let m: list[list[int]] = {tname}(g)\n    if m.len() == 0 {{ return 0 }}\n    let mut hi: int = -999999\n    let mut lo: int = 999999\n    for row in m {{\n        let mut s: int = 0\n        for v in row {{ s = s + v }}\n        if s > hi {{ hi = s }}\n        if s < lo {{ lo = s }}\n    }}\n    return hi - lo\n}}"
            ),
            Box::new(|m| {
                if m.is_empty() {
                    0
                } else {
                    let sums: Vec<i64> = m.iter().map(|r| r.iter().sum()).collect();
                    sums.iter().max().unwrap() - sums.iter().min().unwrap()
                }
            }),
        ),
        2 => (
            "return outer perimeter border cell sum",
            format!(
                "fn {rname}(g: list[list[int]]) to int {{\n    let m: list[list[int]] = {tname}(g)\n    let rows: int = m.len()\n    let mut sum: int = 0\n    for r in range(0, rows) {{\n        let row: list[int] = m[r].unwrap()\n        let cols: int = row.len()\n        for c in range(0, cols) {{\n            if r == 0 or r == rows - 1 or c == 0 or c == cols - 1 {{ sum = sum + row[c].unwrap() }}\n        }}\n    }}\n    return sum\n}}"
            ),
            Box::new(|m| {
                let rows = m.len();
                let mut s = 0;
                for (r, row) in m.iter().enumerate() {
                    let cols = row.len();
                    for (c, &v) in row.iter().enumerate() {
                        if r == 0 || r + 1 == rows || c == 0 || c + 1 == cols {
                            s += v;
                        }
                    }
                }
                s
            }),
        ),
        3 => (
            "return minimum right-or-down DP path sum from `(0, 0)` to `(R-1, C-1)` (`0` if empty)",
            format!(
                "fn {rname}(g: list[list[int]]) to int {{\n    let m: list[list[int]] = {tname}(g)\n    if m.len() == 0 {{ return 0 }}\n    let first_r: list[int] = m[0].unwrap()\n    let cols: int = first_r.len()\n    let mut dp: list[int] = []\n    let mut run: int = 0\n    for c in range(0, cols) {{\n        run = run + first_r[c].unwrap()\n        dp = dp.push(run)\n    }}\n    for r in range(1, m.len()) {{\n        let row: list[int] = m[r].unwrap()\n        let mut ndp: list[int] = [dp[0].unwrap() + row[0].unwrap()]\n        for c in range(1, cols) {{\n            let up: int = dp[c].unwrap()\n            let left: int = ndp[c - 1].unwrap()\n            let best_prev: int = if up < left {{ up }} else {{ left }}\n            ndp = ndp.push(best_prev + row[c].unwrap())\n        }}\n        dp = ndp\n    }}\n    return dp[cols - 1].unwrap()\n}}"
            ),
            Box::new(|m| {
                if m.is_empty() || m[0].is_empty() {
                    return 0;
                }
                let cols = m[0].len();
                let mut dp = vec![0i64; cols];
                dp[0] = m[0][0];
                for c in 1..cols {
                    dp[c] = dp[c - 1] + m[0][c];
                }
                for row in &m[1..] {
                    dp[0] += row[0];
                    for c in 1..cols {
                        dp[c] = dp[c].min(dp[c - 1]) + row[c];
                    }
                }
                dp[cols - 1]
            }),
        ),
        4 => (
            "sum cells strictly greater than `3` plus `10 * count`",
            format!(
                "fn {rname}(g: list[list[int]]) to int {{\n    let m: list[list[int]] = {tname}(g)\n    let mut cnt: int = 0\n    let mut total: int = 0\n    for row in m {{\n        for v in row {{\n            if v > 3 {{\n                cnt = cnt + 1\n                total = total + v\n            }}\n        }}\n    }}\n    return total + cnt * 10\n}}"
            ),
            Box::new(|m| {
                let (mut c, mut t) = (0i64, 0i64);
                for &v in m.iter().flatten() {
                    if v > 3 {
                        c += 1;
                        t += v;
                    }
                }
                t + c * 10
            }),
        ),
        5 => (
            "return checkerboard parity difference `sum((r+c)%2==0) - sum((r+c)%2==1)`",
            format!(
                "fn {rname}(g: list[list[int]]) to int {{\n    let m: list[list[int]] = {tname}(g)\n    let mut diff: int = 0\n    for r in range(0, m.len()) {{\n        let row: list[int] = m[r].unwrap()\n        for c in range(0, row.len()) {{\n            if (r + c) % 2 == 0 {{ diff = diff + row[c].unwrap() }} else {{ diff = diff - row[c].unwrap() }}\n        }}\n    }}\n    return diff\n}}"
            ),
            Box::new(|m| {
                m.iter()
                    .enumerate()
                    .map(|(r, row)| {
                        row.iter()
                            .enumerate()
                            .map(|(c, &v)| if (r + c) % 2 == 0 { v } else { -v })
                            .sum::<i64>()
                    })
                    .sum()
            }),
        ),
        6 => (
            "return anti-diagonal sum `m[i][cols - 1 - i]` minus first cell (`0` if empty)",
            format!(
                "fn {rname}(g: list[list[int]]) to int {{\n    let m: list[list[int]] = {tname}(g)\n    if m.len() == 0 {{ return 0 }}\n    let mut s: int = 0\n    for i in range(0, m.len()) {{\n        let row: list[int] = m[i].unwrap()\n        if row.len() > i {{ s = s + row[row.len() - 1 - i].unwrap() }}\n    }}\n    let first_r: list[int] = m[0].unwrap()\n    let top_left: int = first_r[0].unwrap()\n    return s - top_left\n}}"
            ),
            Box::new(|m| {
                if m.is_empty() {
                    0
                } else {
                    m.iter()
                        .enumerate()
                        .filter(|(i, r)| r.len() > *i)
                        .map(|(i, r)| r[r.len() - 1 - i])
                        .sum::<i64>()
                        - m[0][0]
                }
            }),
        ),
        7 => (
            "return global maximum minus global minimum cell value (`0` if empty)",
            format!(
                "fn {rname}(g: list[list[int]]) to int {{\n    let m: list[list[int]] = {tname}(g)\n    if m.len() == 0 {{ return 0 }}\n    let first_r: list[int] = m[0].unwrap()\n    let mut lo: int = first_r[0].unwrap()\n    let mut hi: int = lo\n    for row in m {{\n        for v in row {{\n            if v < lo {{ lo = v }}\n            if v > hi {{ hi = v }}\n        }}\n    }}\n    return hi - lo\n}}"
            ),
            Box::new(|m| {
                let flat: Vec<i64> = m.iter().flatten().copied().collect();
                if flat.is_empty() {
                    0
                } else {
                    flat.iter().max().unwrap() - flat.iter().min().unwrap()
                }
            }),
        ),
        8 => (
            "count rows that are non-decreasing left-to-right weighted by `100` plus total row count",
            format!(
                "fn {rname}(g: list[list[int]]) to int {{\n    let m: list[list[int]] = {tname}(g)\n    if m.len() == 0 {{ return 0 }}\n    let mut sorted_rows: int = 0\n    for row in m {{\n        let mut ok: bool = true\n        let mut c: int = 1\n        while c < row.len() {{\n            if row[c].unwrap() < row[c - 1].unwrap() {{ ok = false }}\n            c = c + 1\n        }}\n        if ok {{ sorted_rows = sorted_rows + 1 }}\n    }}\n    return sorted_rows * 100 + m.len()\n}}"
            ),
            Box::new(|m| {
                if m.is_empty() {
                    0
                } else {
                    m.iter()
                        .filter(|r| r.windows(2).all(|w| w[0] <= w[1]))
                        .count() as i64
                        * 100
                        + m.len() as i64
                }
            }),
        ),
        _ => (
            "sum `(r + 1) * row_max(r)` across all non-empty rows (`0` if empty)",
            format!(
                "fn {rname}(g: list[list[int]]) to int {{\n    let m: list[list[int]] = {tname}(g)\n    let mut weighted: int = 0\n    for r in range(0, m.len()) {{\n        let row: list[int] = m[r].unwrap()\n        if row.len() > 0 {{\n            let mut rmax: int = row[0].unwrap()\n            for v in row {{ if v > rmax {{ rmax = v }} }}\n            weighted = weighted + (r + 1) * rmax\n        }}\n    }}\n    return weighted\n}}"
            ),
            Box::new(|m| {
                m.iter()
                    .enumerate()
                    .filter_map(|(r, row)| row.iter().max().map(|&mx| (r as i64 + 1) * mx))
                    .sum()
            }),
        ),
    }
}

#[must_use]
pub(super) fn build_grid_seeds() -> Vec<GapfillSeed> {
    let mut out = Vec::with_capacity(130);
    let g1 = vec![vec![3i64, -1, 4], vec![2, 5, 0], vec![6, 1, 8]];
    let g2 = vec![vec![1i64, 7], vec![4, 2]];
    for m_kind in 0..13usize {
        for r_kind in 0..10usize {
            let tname = format!("grid_xform_{m_kind}_{r_kind}");
            let rname = format!("grid_metric_{m_kind}_{r_kind}");
            let (m_desc, m_vox, m_sim) = build_grid_stage_a(m_kind, &tname);
            let (r_desc, r_vox, r_sim) = build_grid_stage_b(r_kind, &tname, &rname);
            let v1 = r_sim(&m_sim(&g1));
            let v2 = r_sim(&m_sim(&g2));
            let v0 = r_sim(&m_sim(&[]));
            let think_only = (m_kind + r_kind * 3) % 5 == 0;
            out.push(GapfillSeed {
                id: format!("v96_mg2_{m_kind}_{r_kind}"),
                category: "matrix_grid".into(),
                spec_prose: format!("Implement `{tname}(g)` to {m_desc}, then `{rname}(g)` to {r_desc}."),
                signature: format!("fn {tname}(g: list[list[int]]) to list[list[int]]\nfn {rname}(g: list[list[int]]) to int"),
                reference_vox: format!("{m_vox}\n\n{r_vox}"),
                test_harness: Some(format!(
                    "fn __vox_eval_harness() to str {{\n    assert({rname}({}) == {v1})\n    assert({rname}({}) == {v2})\n    assert({rname}([]) == {v0})\n    return \"ok\"\n}}",
                    fmt_grid(&g1),
                    fmt_grid(&g2)
                )),
                wrong_stub: Some(format!("fn {tname}(g: list[list[int]]) to list[list[int]] {{ return [] }}\nfn {rname}(g: list[list[int]]) to int {{ return -44444 }}")),
                think_plan: think_only.then(|| format!("1. Guard `g.len() == 0` first.\n2. In `{tname}`, {m_desc} using `.unwrap()` on `list[list[int]]`.\n3. In `{rname}`, {r_desc}.")),
                emit_think_bridge: think_only,
                difficulty: 6,
            });
        }
    }
    out
}
