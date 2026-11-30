//! Orthogonal 2-stage AST-distinct `data_structures` verified problem generator (`12 x 11 = 132` singletons).
//!
//! Zero `%` modulo wrap-around: each of the 12 container stages and 11 structural query stages has a
//! genuinely distinct Stream B token AST (varying loops, stdlib operations, and ADT `type` + `match`).

use super::super::GapfillSeed;
use super::fmt_ints;

#[allow(clippy::type_complexity)]
fn build_ds_stage_a(
    c_kind: usize,
    cname: &str,
) -> (
    &'static str,
    String,
    String,
    Box<dyn Fn(&[i64]) -> Vec<i64>>,
) {
    match c_kind {
        0 => (
            "simulate a LIFO stack where `v >= 0` pushes `v` and `v < 0` pops the top item if non-empty",
            String::new(),
            format!(
                "fn {cname}(ops: list[int]) to list[int] {{\n    let mut st: list[int] = []\n    for v in ops {{\n        if v >= 0 {{\n            st = st.push(v)\n        }} else if st.len() > 0 {{\n            st = st.remove_at(st.len() - 1)\n        }}\n    }}\n    return st\n}}"
            ),
            Box::new(|ops| {
                let mut st = Vec::new();
                for &v in ops {
                    if v >= 0 {
                        st.push(v);
                    } else {
                        st.pop();
                    }
                }
                st
            }),
        ),
        1 => (
            "maintain a strictly increasing monotonic stack popping trailing elements `>= v` before pushing `v`",
            String::new(),
            format!(
                "fn {cname}(ops: list[int]) to list[int] {{\n    let mut st: list[int] = []\n    for v in ops {{\n        while st.len() > 0 and st[st.len() - 1].unwrap() >= v {{\n            st = st.remove_at(st.len() - 1)\n        }}\n        st = st.push(v)\n    }}\n    return st\n}}"
            ),
            Box::new(|ops| {
                let mut st: Vec<i64> = Vec::new();
                for &v in ops {
                    while st.last().is_some_and(|&t| t >= v) {
                        st.pop();
                    }
                    st.push(v);
                }
                st
            }),
        ),
        2 => (
            "maintain a non-increasing monotonic stack over non-negative inputs (`v < 0` clears the stack)",
            String::new(),
            format!(
                "fn {cname}(ops: list[int]) to list[int] {{\n    let mut st: list[int] = []\n    let mut i: int = 0\n    while i < ops.len() {{\n        let v: int = ops[i].unwrap()\n        if v < 0 {{\n            st = []\n        }} else {{\n            while st.len() > 0 and st[st.len() - 1].unwrap() < v {{\n                st = st.remove_at(st.len() - 1)\n            }}\n            st = st.push(v)\n        }}\n        i = i + 1\n    }}\n    return st\n}}"
            ),
            Box::new(|ops| {
                let mut st: Vec<i64> = Vec::new();
                for &v in ops {
                    if v < 0 {
                        st.clear();
                    } else {
                        while st.last().is_some_and(|&t| t < v) {
                            st.pop();
                        }
                        st.push(v);
                    }
                }
                st
            }),
        ),
        3 => (
            "simulate a capacity-4 FIFO queue evicting index `0` on overflow and dequeuing front when `v < 0`",
            String::new(),
            format!(
                "fn {cname}(ops: list[int]) to list[int] {{\n    let mut q: list[int] = []\n    for v in ops {{\n        if v < 0 {{\n            if q.len() > 0 {{ q = q.remove_at(0) }}\n        }} else {{\n            if q.len() == 4 {{ q = q.remove_at(0) }}\n            q = q.push(v)\n        }}\n    }}\n    return q\n}}"
            ),
            Box::new(|ops| {
                let mut q = Vec::new();
                for &v in ops {
                    if v < 0 {
                        if !q.is_empty() {
                            q.remove(0);
                        }
                    } else {
                        if q.len() == 4 {
                            q.remove(0);
                        }
                        q.push(v);
                    }
                }
                q
            }),
        ),
        4 => (
            "maintain an insertion-ordered unique set (`v >= 0` inserts if absent; `v < 0` deletes `-v`)",
            String::new(),
            format!(
                "fn {cname}(ops: list[int]) to list[int] {{\n    let mut s: list[int] = []\n    for v in ops {{\n        if v >= 0 {{\n            if not s.contains(v) {{ s = s.push(v) }}\n        }} else {{\n            let target: int = -v\n            let mut nxt: list[int] = []\n            for x in s {{ if x != target {{ nxt = nxt.push(x) }} }}\n            s = nxt\n        }}\n    }}\n    return s\n}}"
            ),
            Box::new(|ops| {
                let mut s = Vec::new();
                for &v in ops {
                    if v >= 0 {
                        if !s.contains(&v) {
                            s.push(v);
                        }
                    } else {
                        s.retain(|&x| x != -v);
                    }
                }
                s
            }),
        ),
        5 => (
            "simulate a capacity-4 LRU recency list moving accessed non-negative keys to the back",
            String::new(),
            format!(
                "fn {cname}(ops: list[int]) to list[int] {{\n    let mut lru: list[int] = []\n    for v in ops {{\n        if v >= 0 {{\n            let mut filtered: list[int] = []\n            for x in lru {{ if x != v {{ filtered = filtered.push(x) }} }}\n            if filtered.len() == 4 {{ filtered = filtered.remove_at(0) }}\n            lru = filtered.push(v)\n        }}\n    }}\n    return lru\n}}"
            ),
            Box::new(|ops| {
                let mut lru = Vec::new();
                for &v in ops {
                    if v >= 0 {
                        lru.retain(|&x| x != v);
                        if lru.len() == 4 {
                            lru.remove(0);
                        }
                        lru.push(v);
                    }
                }
                lru
            }),
        ),
        6 => (
            "accumulate a 5-bucket frequency histogram `abs(v) % 5` across all inputs",
            String::new(),
            format!(
                "fn {cname}(ops: list[int]) to list[int] {{\n    let mut hist: list[int] = [0, 0, 0, 0, 0]\n    for v in ops {{\n        let mag: int = if v < 0 {{ -v }} else {{ v }}\n        let slot: int = mag % 5\n        let mut nxt: list[int] = []\n        for i in range(0, 5) {{\n            if i == slot {{ nxt = nxt.push(hist[i].unwrap() + 1) }} else {{ nxt = nxt.push(hist[i].unwrap()) }}\n        }}\n        hist = nxt\n    }}\n    return hist\n}}"
            ),
            Box::new(|ops| {
                let mut h = vec![0i64; 5];
                for &v in ops {
                    h[(v.unsigned_abs() as usize) % 5] += 1;
                }
                h
            }),
        ),
        7 => (
            "compute the 2-element sliding maximum envelope `max(ops[i], ops[i + 1])`",
            String::new(),
            format!(
                "fn {cname}(ops: list[int]) to list[int] {{\n    let mut wmax: list[int] = []\n    let mut i: int = 0\n    while i + 1 < ops.len() {{\n        let a: int = ops[i].unwrap()\n        let b: int = ops[i + 1].unwrap()\n        if a >= b {{ wmax = wmax.push(a) }} else {{ wmax = wmax.push(b) }}\n        i = i + 1\n    }}\n    return wmax\n}}"
            ),
            Box::new(|ops| ops.windows(2).map(|w| w[0].max(w[1])).collect()),
        ),
        8 => (
            "route even numbers to the front of a deque and odd numbers to the back",
            String::new(),
            format!(
                "fn {cname}(ops: list[int]) to list[int] {{\n    let mut dq: list[int] = []\n    for v in ops {{\n        if v % 2 == 0 {{\n            let mut nxt: list[int] = [v]\n            for x in dq {{ nxt = nxt.push(x) }}\n            dq = nxt\n        }} else {{\n            dq = dq.push(v)\n        }}\n    }}\n    return dq\n}}"
            ),
            Box::new(|ops| {
                let mut dq = Vec::new();
                for &v in ops {
                    if v % 2 == 0 {
                        dq.insert(0, v);
                    } else {
                        dq.push(v);
                    }
                }
                dq
            }),
        ),
        9 => {
            let tname = format!("StackOp_{cname}");
            (
                "decode integer ops into an ADT (`PushVal`, `DupTop`, `PopOne`) and execute against a stack",
                format!("type {tname} =\n    | PushVal(x: int)\n    | DupTop\n    | PopOne\n\n"),
                format!(
                    "type {tname} =\n    | PushVal(x: int)\n    | DupTop\n    | PopOne\n\nfn {cname}(ops: list[int]) to list[int] {{\n    let mut st: list[int] = []\n    for raw in ops {{\n        let op: {tname} = if raw == 0 {{ DupTop }} else if raw < 0 {{ PopOne }} else {{ PushVal(raw) }}\n        st = match op {{\n            PushVal(x) => st.push(x)\n            DupTop => if st.len() > 0 {{ st.push(st[st.len() - 1].unwrap()) }} else {{ st }}\n            PopOne => if st.len() > 0 {{ st.remove_at(st.len() - 1) }} else {{ st }}\n        }}\n    }}\n    return st\n}}"
                ),
                Box::new(|ops| {
                    let mut st = Vec::new();
                    for &r in ops {
                        if r == 0 {
                            if let Some(&t) = st.last() {
                                st.push(t);
                            }
                        } else if r < 0 {
                            st.pop();
                        } else {
                            st.push(r);
                        }
                    }
                    st
                }),
            )
        }
        10 => (
            "maintain a sorted ascending priority list via insertion-position scan on non-negative inputs",
            String::new(),
            format!(
                "fn {cname}(ops: list[int]) to list[int] {{\n    let mut pq: list[int] = []\n    for v in ops {{\n        if v >= 0 {{\n            let mut nxt: list[int] = []\n            let mut placed: bool = false\n            for x in pq {{\n                if not placed and v < x {{\n                    nxt = nxt.push(v)\n                    placed = true\n                }}\n                nxt = nxt.push(x)\n            }}\n            if not placed {{ nxt = nxt.push(v) }}\n            pq = nxt\n        }}\n    }}\n    return pq\n}}"
            ),
            Box::new(|ops| {
                let mut pq: Vec<i64> = ops.iter().copied().filter(|&v| v >= 0).collect();
                pq.sort_unstable();
                pq
            }),
        ),
        _ => {
            let tname = format!("RunCell_{cname}");
            (
                "compress adjacent equal integers into ADT `RunEntry(val, count)` cells and emit `val * count` products",
                format!("type {tname} =\n    | RunEntry(val: int, count: int)\n\n"),
                format!(
                    "type {tname} =\n    | RunEntry(val: int, count: int)\n\nfn {cname}(ops: list[int]) to list[int] {{\n    if ops.len() == 0 {{ return [] }}\n    let mut runs: list[{tname}] = []\n    let mut cur_v: int = ops[0].unwrap()\n    let mut cur_c: int = 1\n    for i in range(1, ops.len()) {{\n        let v: int = ops[i].unwrap()\n        if v == cur_v {{\n            cur_c = cur_c + 1\n        }} else {{\n            runs = runs.push(RunEntry(cur_v, cur_c))\n            cur_v = v\n            cur_c = 1\n        }}\n    }}\n    runs = runs.push(RunEntry(cur_v, cur_c))\n    let mut out: list[int] = []\n    for cell in runs {{\n        let prod: int = match cell {{\n            RunEntry(val, count) => val * count\n        }}\n        out = out.push(prod)\n    }}\n    return out\n}}"
                ),
                Box::new(|ops| {
                    let mut runs: Vec<(i64, i64)> = Vec::new();
                    for &v in ops {
                        if let Some(last) = runs.last_mut()
                            && last.0 == v
                        {
                            last.1 += 1;
                        } else {
                            runs.push((v, 1));
                        }
                    }
                    runs.into_iter().map(|(v, c)| v * c).collect()
                }),
            )
        }
    }
}

#[allow(clippy::type_complexity)]
fn build_ds_stage_b(
    q_kind: usize,
    cname: &str,
    qname: &str,
) -> (&'static str, String, Box<dyn Fn(&[i64]) -> i64>) {
    match q_kind {
        0 => (
            "return `head * 10 + tail + len` (`0` if empty)",
            format!(
                "fn {qname}(ops: list[int]) to int {{\n    let st: list[int] = {cname}(ops)\n    if st.len() == 0 {{ return 0 }}\n    let head: int = st[0].unwrap()\n    let tail: int = st[st.len() - 1].unwrap()\n    return head * 10 + tail + st.len()\n}}"
            ),
            Box::new(|s| {
                if s.is_empty() {
                    0
                } else {
                    s[0] * 10 + s[s.len() - 1] + s.len() as i64
                }
            }),
        ),
        1 => (
            "return 1-indexed positional dot product `sum((i + 1) * st[i])`",
            format!(
                "fn {qname}(ops: list[int]) to int {{\n    let st: list[int] = {cname}(ops)\n    let mut acc: int = 0\n    for i in range(0, st.len()) {{\n        let term: int = (i + 1) * st[i].unwrap()\n        acc = acc + term\n    }}\n    return acc\n}}"
            ),
            Box::new(|s| s.iter().enumerate().map(|(i, &v)| (i as i64 + 1) * v).sum()),
        ),
        2 => (
            "return `max(st) - min(st)` value range (`0` if empty)",
            format!(
                "fn {qname}(ops: list[int]) to int {{\n    let st: list[int] = {cname}(ops)\n    if st.len() == 0 {{ return 0 }}\n    let mut lo: int = st[0].unwrap()\n    let mut hi: int = lo\n    for v in st {{\n        if v < lo {{ lo = v }}\n        if v > hi {{ hi = v }}\n    }}\n    return hi - lo\n}}"
            ),
            Box::new(|s| {
                if s.is_empty() {
                    0
                } else {
                    s.iter().max().unwrap() - s.iter().min().unwrap()
                }
            }),
        ),
        3 => (
            "count entries strictly greater than the first entry (`0` if empty) weighted by `10` plus `st[0]`",
            format!(
                "fn {qname}(ops: list[int]) to int {{\n    let st: list[int] = {cname}(ops)\n    if st.len() == 0 {{ return 0 }}\n    let pivot: int = st[0].unwrap()\n    let mut cnt: int = 0\n    for v in st {{\n        if v > pivot {{ cnt = cnt + 1 }}\n    }}\n    return cnt * 10 + pivot\n}}"
            ),
            Box::new(|s| {
                if s.is_empty() {
                    0
                } else {
                    s.iter().filter(|&&v| v > s[0]).count() as i64 * 10 + s[0]
                }
            }),
        ),
        4 => (
            "compute alternating-sign checksum `st[0] - st[1] + st[2] - ...`",
            format!(
                "fn {qname}(ops: list[int]) to int {{\n    let st: list[int] = {cname}(ops)\n    let mut acc: int = 0\n    let mut idx: int = 0\n    while idx < st.len() {{\n        if idx % 2 == 0 {{ acc = acc + st[idx].unwrap() }} else {{ acc = acc - st[idx].unwrap() }}\n        idx = idx + 1\n    }}\n    return acc\n}}"
            ),
            Box::new(|s| {
                s.iter()
                    .enumerate()
                    .map(|(i, &v)| if i % 2 == 0 { v } else { -v })
                    .sum()
            }),
        ),
        5 => (
            "return total sum plus reversed first element (`-1` if empty)",
            format!(
                "fn {qname}(ops: list[int]) to int {{\n    let st: list[int] = {cname}(ops)\n    if st.len() == 0 {{ return -1 }}\n    let rev: list[int] = st.reversed()\n    let mut sum: int = 0\n    for v in rev {{ sum = sum + v }}\n    return sum + rev[0].unwrap()\n}}"
            ),
            Box::new(|s| {
                if s.is_empty() {
                    -1
                } else {
                    s.iter().sum::<i64>() + s[s.len() - 1]
                }
            }),
        ),
        6 => (
            "count adjacent strictly ascending pairs `st[i] < st[i + 1]`",
            format!(
                "fn {qname}(ops: list[int]) to int {{\n    let st: list[int] = {cname}(ops)\n    let mut up: int = 0\n    let mut i: int = 0\n    while i + 1 < st.len() {{\n        if st[i].unwrap() < st[i + 1].unwrap() {{ up = up + 1 }}\n        i = i + 1\n    }}\n    return up\n}}"
            ),
            Box::new(|s| s.windows(2).filter(|w| w[0] < w[1]).count() as i64),
        ),
        7 => (
            "sum squared even entries minus odd entry count",
            format!(
                "fn {qname}(ops: list[int]) to int {{\n    let st: list[int] = {cname}(ops)\n    let mut sq: int = 0\n    let mut odds: int = 0\n    for v in st {{\n        if v % 2 == 0 {{ sq = sq + v * v }} else {{ odds = odds + 1 }}\n    }}\n    return sq - odds\n}}"
            ),
            Box::new(|s| s.iter().map(|&v| if v % 2 == 0 { v * v } else { -1 }).sum()),
        ),
        8 => (
            "count distinct elements in the final container",
            format!(
                "fn {qname}(ops: list[int]) to int {{\n    let st: list[int] = {cname}(ops)\n    let mut seen: list[int] = []\n    for v in st {{\n        if not seen.contains(v) {{ seen = seen.push(v) }}\n    }}\n    return seen.len() * 100 + st.len()\n}}"
            ),
            Box::new(|s| {
                let mut u = Vec::new();
                for &v in s {
                    if !u.contains(&v) {
                        u.push(v);
                    }
                }
                u.len() as i64 * 100 + s.len() as i64
            }),
        ),
        9 => (
            "compute symmetric outer-to-inner pair product sum `st[l] * st[r]`",
            format!(
                "fn {qname}(ops: list[int]) to int {{\n    let st: list[int] = {cname}(ops)\n    if st.len() == 0 {{ return 0 }}\n    let mut l: int = 0\n    let mut r: int = st.len() - 1\n    let mut prod_sum: int = 0\n    while l <= r {{\n        prod_sum = prod_sum + st[l].unwrap() * st[r].unwrap()\n        l = l + 1\n        r = r - 1\n    }}\n    return prod_sum\n}}"
            ),
            Box::new(|s| {
                if s.is_empty() {
                    return 0;
                }
                let (mut l, mut r, mut acc) = (0usize, s.len() - 1, 0i64);
                while l <= r {
                    acc += s[l] * s[r];
                    if r == 0 {
                        break;
                    }
                    l += 1;
                    r -= 1;
                }
                acc
            }),
        ),
        _ => (
            "return middle element `st[len / 2]` plus container length (`0` if empty)",
            format!(
                "fn {qname}(ops: list[int]) to int {{\n    let st: list[int] = {cname}(ops)\n    let n: int = st.len()\n    if n == 0 {{ return 0 }}\n    let mid: int = st[n / 2].unwrap()\n    return mid + n\n}}"
            ),
            Box::new(|s| {
                if s.is_empty() {
                    0
                } else {
                    s[s.len() / 2] + s.len() as i64
                }
            }),
        ),
    }
}

#[must_use]
pub(super) fn build_ds_seeds() -> Vec<GapfillSeed> {
    let mut out = Vec::with_capacity(132);
    let d1 = [5i64, 5, 2, 8, -2, 0, 9, 4, 2, 11];
    let d2 = [3i64, 7, 1, 6];
    for c_kind in 0..12usize {
        for q_kind in 0..11usize {
            let idx = c_kind * 11 + q_kind;
            let cname = format!("ds_build_{c_kind}_{q_kind}");
            let qname = format!("ds_eval_{c_kind}_{q_kind}");
            let (c_desc, stub_prefix, c_vox, c_sim) = build_ds_stage_a(c_kind, &cname);
            let (q_desc, q_vox, q_sim) = build_ds_stage_b(q_kind, &cname, &qname);
            let r1 = q_sim(&c_sim(&d1));
            let r2 = q_sim(&c_sim(&d2));
            let think_only = idx < 34;
            out.push(GapfillSeed {
                id: format!("v96_ds2_{c_kind}_{q_kind}"),
                category: "data_structures".into(),
                spec_prose: format!("Implement `{cname}(ops)` to {c_desc}, and `{qname}(ops)` to {q_desc}."),
                signature: format!("fn {cname}(ops: list[int]) to list[int]\nfn {qname}(ops: list[int]) to int"),
                reference_vox: format!("{c_vox}\n\n{q_vox}"),
                test_harness: Some(format!(
                    "fn __vox_eval_harness() to str {{\n    assert({qname}({}) == {r1})\n    assert({qname}({}) == {r2})\n    return \"ok\"\n}}",
                    fmt_ints(&d1),
                    fmt_ints(&d2)
                )),
                wrong_stub: Some(format!("{stub_prefix}fn {cname}(ops: list[int]) to list[int] {{ return [] }}\nfn {qname}(ops: list[int]) to int {{ return -77777 }}")),
                think_plan: think_only.then(|| format!("1. Build `{cname}` to {c_desc} with explicit `list[int]` transitions.\n2. In `{qname}`, {q_desc} while guarding empty-container cases.")),
                emit_think_bridge: think_only,
                difficulty: 6,
            });
        }
    }
    out
}
