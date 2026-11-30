//! Orthogonal AST-distinct `adt_match` (`13 x 12 = 156` singletons), `actor`/`workflow` surface seeds,
//! plus delegation to `fsm_seeds` (`200` `state_machine` singletons).

#[path = "fsm_extra_seeds.rs"]
mod fsm_extra_seeds;
#[path = "fsm_seeds.rs"]
mod fsm_seeds;

use super::GapfillSeed;

#[allow(clippy::type_complexity)]
fn build_adt_stage_a(
    a_kind: usize,
    tname: &str,
    sname: &str,
) -> (String, String, Box<dyn Fn(i64, i64) -> i64>) {
    match a_kind {
        0 => (
            format!("type {tname} =\n    | AddDelta(d: int)\n    | ResetZero"),
            format!(
                "fn {sname}(acc: int, raw: int) to int {{\n    let cmd: {tname} = if raw == 0 {{ ResetZero }} else {{ AddDelta(raw) }}\n    return match cmd {{\n        AddDelta(d) => acc + d\n        ResetZero => 0\n    }}\n}}"
            ),
            Box::new(|acc, r| if r == 0 { 0 } else { acc + r }),
        ),
        1 => (
            format!(
                "type {tname} =\n    | Credit(c: int)\n    | Debit(c: int, floor_ok: bool)\n    | Hold"
            ),
            format!(
                "fn {sname}(bal: int, raw: int) to int {{\n    let cmd: {tname} = if raw > 0 {{ Credit(raw) }} else if raw == 0 {{ Hold }} else {{ Debit(-raw, bal >= -raw) }}\n    return match cmd {{\n        Credit(c) => bal + c\n        Debit(c, ok) => if ok {{ bal - c }} else {{ bal }}\n        Hold => bal\n    }}\n}}"
            ),
            Box::new(|bal, r| {
                if r > 0 {
                    bal + r
                } else if r == 0 {
                    bal
                } else if bal >= -r {
                    bal + r
                } else {
                    bal
                }
            }),
        ),
        2 => (
            format!(
                "type {tname} =\n    | Boost(pts: int, mult: int)\n    | Decay(loss: int)\n    | ClampCap(cap: int)"
            ),
            format!(
                "fn {sname}(sc: int, raw: int) to int {{\n    let cmd: {tname} = if raw > 0 {{ Boost(raw, 2) }} else if raw == 0 {{ ClampCap(40) }} else {{ Decay(-raw) }}\n    return match cmd {{\n        Boost(p, m) => sc + p * m\n        Decay(l) => if sc > l {{ sc - l }} else {{ 0 }}\n        ClampCap(cap) => if sc > cap {{ cap }} else {{ sc }}\n    }}\n}}"
            ),
            Box::new(|sc, r| {
                if r > 0 {
                    sc + r * 2
                } else if r == 0 {
                    sc.min(40)
                } else {
                    (sc + r).max(0)
                }
            }),
        ),
        3 => (
            format!(
                "type {tname} =\n    | ShiftUp(d: int)\n    | FlipSign\n    | WrapMod(m: int)\n    | NudgeOne"
            ),
            format!(
                "fn {sname}(v: int, raw: int) to int {{\n    let cmd: {tname} = if raw > 5 {{ ShiftUp(raw) }} else if raw > 0 {{ NudgeOne }} else if raw == 0 {{ FlipSign }} else {{ WrapMod(-raw) }}\n    return match cmd {{\n        ShiftUp(d) => v + d\n        NudgeOne => v + 1\n        FlipSign => -v\n        WrapMod(m) => if v >= 0 {{ v % m }} else {{ (-v) % m }}\n    }}\n}}"
            ),
            Box::new(|v, r| {
                if r > 5 {
                    v + r
                } else if r > 0 {
                    v + 1
                } else if r == 0 {
                    -v
                } else {
                    v.abs() % (-r)
                }
            }),
        ),
        4 => (
            format!(
                "type {tname} =\n    | TaggedGain(label: str, amt: int)\n    | PenaltyStep(amt: int)"
            ),
            format!(
                "fn {sname}(cur: int, raw: int) to int {{\n    let cmd: {tname} = if raw >= 0 {{ TaggedGain(\"ok\", raw) }} else {{ PenaltyStep(-raw) }}\n    return match cmd {{\n        TaggedGain(lbl, a) => cur + a + lbl.len()\n        PenaltyStep(a) => cur - a\n    }}\n}}"
            ),
            Box::new(|cur, r| if r >= 0 { cur + r + 2 } else { cur + r }),
        ),
        5 => (
            format!(
                "type {tname} =\n    | HalveVal\n    | DoubleCapped(hi: int)\n    | OffsetBy(k: int)"
            ),
            format!(
                "fn {sname}(x: int, raw: int) to int {{\n    let cmd: {tname} = if raw == 0 {{ HalveVal }} else if raw > 8 {{ DoubleCapped(100) }} else {{ OffsetBy(raw) }}\n    return match cmd {{\n        HalveVal => x / 2\n        DoubleCapped(hi) => if x * 2 > hi {{ hi }} else {{ x * 2 }}\n        OffsetBy(k) => x + k\n    }}\n}}"
            ),
            Box::new(|x, r| {
                if r == 0 {
                    x / 2
                } else if r > 8 {
                    (x * 2).min(100)
                } else {
                    x + r
                }
            }),
        ),
        6 => (
            format!("type {tname} =\n    | PairMix(a: int, b: int)\n    | FloorAt(lo: int)"),
            format!(
                "fn {sname}(x: int, raw: int) to int {{\n    let cmd: {tname} = if raw >= 0 {{ PairMix(raw, 3) }} else {{ FloorAt(0) }}\n    return match cmd {{\n        PairMix(a, b) => x + a - b\n        FloorAt(lo) => if x < lo {{ lo }} else {{ x }}\n    }}\n}}"
            ),
            Box::new(|x, r| if r >= 0 { x + r - 3 } else { x.max(0) }),
        ),
        7 => (
            format!("type {tname} =\n    | BatchAdd(items: list[int])\n    | DrainHalf"),
            format!(
                "fn {sname}(x: int, raw: int) to int {{\n    let cmd: {tname} = if raw >= 0 {{ BatchAdd([raw, 1]) }} else {{ DrainHalf }}\n    return match cmd {{\n        BatchAdd(xs) => x + xs[0].unwrap() + xs.len()\n        DrainHalf => x - x / 2\n    }}\n}}"
            ),
            Box::new(|x, r| if r >= 0 { x + r + 2 } else { x - x / 2 }),
        ),
        8 => (
            format!(
                "type {tname} =\n    | GuardedStep(delta: int, enabled: bool)\n    | HardReset(base: int)"
            ),
            format!(
                "fn {sname}(x: int, raw: int) to int {{\n    let cmd: {tname} = if raw == 0 {{ HardReset(5) }} else {{ GuardedStep(raw, x < 50) }}\n    return match cmd {{\n        GuardedStep(d, ok) => if ok {{ x + d }} else {{ x - 1 }}\n        HardReset(b) => b\n    }}\n}}"
            ),
            Box::new(|x, r| {
                if r == 0 {
                    5
                } else if x < 50 {
                    x + r
                } else {
                    x - 1
                }
            }),
        ),
        9 => (
            format!(
                "type {tname} =\n    | StepUp\n    | StepDown\n    | Jump(k: int)\n    | SnapZero\n    | Mirror"
            ),
            format!(
                "fn {sname}(x: int, raw: int) to int {{\n    let cmd: {tname} = if raw == 0 {{ SnapZero }} else if raw == 5 {{ Mirror }} else if raw > 0 {{ Jump(raw) }} else if raw == -2 {{ StepDown }} else {{ StepUp }}\n    return match cmd {{\n        StepUp => x + 1\n        StepDown => x - 1\n        Jump(k) => x + k\n        SnapZero => 0\n        Mirror => -x\n    }}\n}}"
            ),
            Box::new(|x, r| {
                if r == 0 {
                    0
                } else if r == 5 {
                    -x
                } else if r > 0 {
                    x + r
                } else if r == -2 {
                    x - 1
                } else {
                    x + 1
                }
            }),
        ),
        10 => (
            format!(
                "type {tname} =\n    | WeightedStep(val: int, tripling: bool)\n    | FallbackAdd\n    | ClearAll"
            ),
            format!(
                "fn {sname}(x: int, raw: int) to int {{\n    let cmd: {tname} = if raw == 0 {{ FallbackAdd }} else if raw < -3 {{ ClearAll }} else {{ WeightedStep(raw, raw > 6) }}\n    return match cmd {{\n        WeightedStep(v, tr) => if tr {{ x + v * 3 }} else {{ x + v }}\n        FallbackAdd => x + 2\n        ClearAll => 1\n    }}\n}}"
            ),
            Box::new(|x, r| {
                if r == 0 {
                    x + 2
                } else if r < -3 {
                    1
                } else if r > 6 {
                    x + r * 3
                } else {
                    x + r
                }
            }),
        ),
        11 => (
            format!(
                "type {tname} =\n    | CheckedAdd(v: int)\n    | SaturateLow(lo: int, pad: int)\n    | NoOp"
            ),
            format!(
                "fn {sname}(x: int, raw: int) to int {{\n    let cmd: {tname} = if raw == 0 {{ NoOp }} else if raw > 0 {{ CheckedAdd(raw) }} else {{ SaturateLow(4, 2) }}\n    return match cmd {{\n        CheckedAdd(v) => x + v\n        SaturateLow(lo, p) => if x < lo {{ lo + p }} else {{ x - 2 }}\n        NoOp => x\n    }}\n}}"
            ),
            Box::new(|x, r| {
                if r == 0 {
                    x
                } else if r > 0 {
                    x + r
                } else if x < 4 {
                    6
                } else {
                    x - 2
                }
            }),
        ),
        _ => (
            format!("type {tname} =\n    | Affine(mul: int, bias: int)\n    | AbsFold"),
            format!(
                "fn {sname}(x: int, raw: int) to int {{\n    let cmd: {tname} = if raw < 0 {{ AbsFold }} else {{ Affine(1, raw) }}\n    return match cmd {{\n        Affine(m, b) => x * m + b\n        AbsFold => if x < 0 {{ -x }} else {{ x }}\n    }}\n}}"
            ),
            Box::new(|x, r| if r < 0 { x.abs() } else { x + r }),
        ),
    }
}

#[allow(clippy::type_complexity)]
fn build_adt_stage_b(
    r_kind: usize,
    sname: &str,
    fname: &str,
    step_sim: Box<dyn Fn(i64, i64) -> i64>,
) -> (String, Box<dyn Fn(&[i64]) -> i64>) {
    match r_kind {
        0 => (
            format!(
                "fn {fname}(codes: list[int]) to int {{\n    let mut acc: int = 10\n    for c in codes {{\n        acc = {sname}(acc, c)\n    }}\n    return acc + codes.len()\n}}"
            ),
            Box::new(move |cs| cs.iter().fold(10i64, |a, &c| step_sim(a, c)) + cs.len() as i64),
        ),
        1 => (
            format!(
                "fn {fname}(codes: list[int]) to int {{\n    let mut acc: int = 5\n    let mut peak: int = 5\n    for c in codes {{\n        acc = {sname}(acc, c)\n        if acc > peak {{ peak = acc }}\n    }}\n    return peak * 10 + acc\n}}"
            ),
            Box::new(move |cs| {
                let (mut a, mut pk) = (5i64, 5i64);
                for &c in cs {
                    a = step_sim(a, c);
                    pk = pk.max(a);
                }
                pk * 10 + a
            }),
        ),
        2 => (
            format!(
                "fn {fname}(codes: list[int]) to int {{\n    let mut acc: int = 8\n    let mut sum_states: int = 0\n    for c in codes {{\n        acc = {sname}(acc, c)\n        sum_states = sum_states + acc\n    }}\n    return sum_states\n}}"
            ),
            Box::new(move |cs| {
                let (mut a, mut s) = (8i64, 0i64);
                for &c in cs {
                    a = step_sim(a, c);
                    s += a;
                }
                s
            }),
        ),
        3 => (
            format!(
                "fn {fname}(codes: list[int]) to int {{\n    let mut acc: int = 12\n    let mut changes: int = 0\n    for c in codes {{\n        let prev: int = acc\n        acc = {sname}(acc, c)\n        if acc != prev {{ changes = changes + 1 }}\n    }}\n    return acc * 10 + changes\n}}"
            ),
            Box::new(move |cs| {
                let (mut a, mut ch) = (12i64, 0i64);
                for &c in cs {
                    let p = a;
                    a = step_sim(a, c);
                    if a != p {
                        ch += 1;
                    }
                }
                a * 10 + ch
            }),
        ),
        4 => (
            format!(
                "fn {fname}(codes: list[int]) to int {{\n    let mut acc: int = 6\n    for i in range(0, codes.len()) {{\n        if i % 2 == 0 {{\n            acc = {sname}(acc, codes[i].unwrap())\n        }} else {{\n            acc = acc + 1\n        }}\n    }}\n    return acc\n}}"
            ),
            Box::new(move |cs| {
                let mut a = 6i64;
                for (i, &c) in cs.iter().enumerate() {
                    if i % 2 == 0 {
                        a = step_sim(a, c);
                    } else {
                        a += 1;
                    }
                }
                a
            }),
        ),
        5 => (
            format!(
                "fn {fname}(codes: list[int]) to int {{\n    let rev: list[int] = codes.reversed()\n    let mut acc: int = 4\n    for c in rev {{\n        acc = {sname}(acc, c)\n    }}\n    return acc\n}}"
            ),
            Box::new(move |cs| cs.iter().rev().fold(4i64, |a, &c| step_sim(a, c))),
        ),
        6 => (
            format!(
                "fn {fname}(codes: list[int]) to int {{\n    let mut acc: int = 15\n    let mut pos_cnt: int = 0\n    for c in codes {{\n        acc = {sname}(acc, c)\n        if acc > 0 {{ pos_cnt = pos_cnt + 1 }}\n    }}\n    return pos_cnt * 100 + acc\n}}"
            ),
            Box::new(move |cs| {
                let (mut a, mut pc) = (15i64, 0i64);
                for &c in cs {
                    a = step_sim(a, c);
                    if a > 0 {
                        pc += 1;
                    }
                }
                pc * 100 + a
            }),
        ),
        7 => (
            format!(
                "fn {fname}(codes: list[int]) to int {{\n    let mut acc: int = 20\n    let mut lo: int = 20\n    for c in codes {{\n        acc = {sname}(acc, c)\n        if acc < lo {{ lo = acc }}\n    }}\n    return acc - lo\n}}"
            ),
            Box::new(move |cs| {
                let (mut a, mut lo) = (20i64, 20i64);
                for &c in cs {
                    a = step_sim(a, c);
                    lo = lo.min(a);
                }
                a - lo
            }),
        ),
        8 => (
            format!(
                "fn {fname}(codes: list[int]) to int {{\n    let mut acc: int = 7\n    let mut idx: int = 0\n    while idx < codes.len() {{\n        acc = {sname}(acc, codes[idx].unwrap() + idx)\n        idx = idx + 1\n    }}\n    return acc\n}}"
            ),
            Box::new(move |cs| {
                cs.iter()
                    .enumerate()
                    .fold(7i64, |a, (i, &c)| step_sim(a, c + i as i64))
            }),
        ),
        9 => (
            format!(
                "fn {fname}(codes: list[int]) to int {{\n    let mut hist: list[int] = []\n    let mut acc: int = 9\n    for c in codes {{\n        acc = {sname}(acc, c)\n        hist = hist.push(acc)\n    }}\n    if hist.len() == 0 {{ return 9 }}\n    return hist[0].unwrap() + hist[hist.len() - 1].unwrap()\n}}"
            ),
            Box::new(move |cs| {
                if cs.is_empty() {
                    return 9;
                }
                let mut a = 9i64;
                let mut h = Vec::new();
                for &c in cs {
                    a = step_sim(a, c);
                    h.push(a);
                }
                h[0] + h[h.len() - 1]
            }),
        ),
        10 => (
            format!(
                "fn {fname}(codes: list[int]) to int {{\n    let mut acc: int = 11\n    let mut up_steps: int = 0\n    for c in codes {{\n        let nxt: int = {sname}(acc, c)\n        if nxt > acc {{ up_steps = up_steps + 1 }}\n        acc = nxt\n    }}\n    return up_steps * 50 + acc\n}}"
            ),
            Box::new(move |cs| {
                let (mut a, mut u) = (11i64, 0i64);
                for &c in cs {
                    let n = step_sim(a, c);
                    if n > a {
                        u += 1;
                    }
                    a = n;
                }
                u * 50 + a
            }),
        ),
        _ => (
            format!(
                "fn {fname}(codes: list[int]) to int {{\n    let mut a1: int = 3\n    let mut a2: int = 14\n    for c in codes {{\n        a1 = {sname}(a1, c)\n        a2 = {sname}(a2, -c)\n    }}\n    return a1 + a2\n}}"
            ),
            Box::new(move |cs| {
                let (mut a1, mut a2) = (3i64, 14i64);
                for &c in cs {
                    a1 = step_sim(a1, c);
                    a2 = step_sim(a2, -c);
                }
                a1 + a2
            }),
        ),
    }
}

#[must_use]
pub fn build_adt_fsm_and_surface_seeds() -> Vec<GapfillSeed> {
    let mut out = Vec::with_capacity(410);
    let c1 = [7i64, -3, 0, 11, -4];
    let c2 = [5i64, 9, -2];
    for a_kind in 0..13usize {
        for r_kind in 0..12usize {
            let tname = format!("DomainCmd_{a_kind}_{r_kind}");
            let sname = format!("step_cmd_{a_kind}_{r_kind}");
            let fname = format!("eval_cmds_{a_kind}_{r_kind}");
            let (adt_decl, step_vox, step_sim) = build_adt_stage_a(a_kind, &tname, &sname);
            let (r_vox, r_sim) = build_adt_stage_b(r_kind, &sname, &fname, step_sim);
            let v1 = r_sim(&c1);
            let v2 = r_sim(&c2);
            let think_only = (a_kind + r_kind * 2) % 4 == 0;
            out.push(GapfillSeed {
                id: format!("v96_adt2_{a_kind}_{r_kind}"),
                category: "adt_match".into(),
                spec_prose: format!("Define ADT `{tname}`, exhaustive reducer `{sname}(acc, raw)`, and driver `{fname}(codes)`."),
                signature: format!("type {tname} = ...\nfn {sname}(acc: int, raw: int) to int\nfn {fname}(codes: list[int]) to int"),
                reference_vox: format!("{adt_decl}\n\n{step_vox}\n\n{r_vox}"),
                test_harness: Some(format!(
                    "fn __vox_eval_harness() to str {{\n    assert({fname}([7, -3, 0, 11, -4]) == {v1})\n    assert({fname}([5, 9, -2]) == {v2})\n    return \"ok\"\n}}"
                )),
                wrong_stub: Some(format!("{adt_decl}\n\nfn {sname}(acc: int, raw: int) to int {{ return 0 }}\nfn {fname}(codes: list[int]) to int {{ return -33333 }}")),
                think_plan: think_only.then(|| format!("1. Declare algebraic type `{tname}` and handle every variant exhaustively in `{sname}` via `match`.\n2. Fold `{fname}` across `codes` maintaining state invariants.")),
                emit_think_bridge: think_only,
                difficulty: 6,
            });
        }
    }

    out.extend(fsm_seeds::build_fsm_seeds());
    out.extend(fsm_extra_seeds::build_fsm_extra_seeds());

    // Distinct `actor` and `workflow` surface declarations (`workflow >= 55`, `actor >= 35`).
    for v in 0..24usize {
        let act_name = format!("TelemetryActor_{v}");
        let sched = if v % 2 == 1 {
            format!(
                "\n\n@scheduled(\"{}m\")\nfn flush_tick_{v}() to int {{\n    return {}\n}}",
                (v % 6 + 1) * 5,
                v + 1
            )
        } else {
            String::new()
        };
        let body_extra = match v % 4 {
            0 => "if val < 0 { return 0 }\n        return val * weight + 2",
            1 => {
                "let scaled: int = val + weight\n        return if scaled > 100 { 100 } else { scaled }"
            }
            2 => "let diff: int = val - weight\n        return if diff < 0 { -diff } else { diff }",
            _ => "return (val * 2) + (weight % 7)",
        };
        out.push(GapfillSeed {
            id: format!("v96_actor_mod_{v}"),
            category: "workflow_actor_mcp".into(),
            spec_prose: format!("Define Vox `actor {act_name}` with typed `on` message handlers."),
            signature: format!("actor {act_name} {{ ... }}"),
            reference_vox: format!("actor {act_name} {{\n    on record_metric(val: int, weight: int) to int {{\n        {body_extra}\n    }}\n    on status_tag(ok: bool) to str {{\n        if ok {{ return \"healthy\" }}\n        return \"degraded\"\n    }}\n}}{sched}"),
            test_harness: None,
            wrong_stub: None,
            think_plan: None,
            emit_think_bridge: false,
            difficulty: 5,
        });

        let a1 = format!("verify_input_{v}");
        let a2 = format!("commit_record_{v}");
        let wf = format!("process_saga_{v}");
        let step_logic = match v % 4 {
            0 => "if amount <= 0 { return Error(\"non_positive\") }\n    return Ok(amount * 2)",
            1 => "if amount > 10000 { return Error(\"overflow\") }\n    return Ok(amount + 10)",
            2 => {
                "if amount % 2 == 1 and amount < 0 { return Error(\"neg_odd\") }\n    return Ok(amount * 3 + 1)"
            }
            _ => "if amount == 0 { return Ok(1) }\n    return Ok(amount)",
        };
        out.push(GapfillSeed {
            id: format!("v96_workflow_mod_{v}"),
            category: "workflow_actor_mcp".into(),
            spec_prose: format!("Define durable `activity` steps `{a1}` and `{a2}` composed inside `workflow {wf}` via `?`."),
            signature: format!("workflow {wf}(amount: int, tag: str) to Result[str]"),
            reference_vox: format!("activity {a1}(amount: int) to Result[int] {{\n    {step_logic}\n}}\n\nactivity {a2}(norm: int, tag: str) to Result[str] {{\n    if len(tag) == 0 {{ return Error(\"empty_tag\") }}\n    return Ok(tag + \":\" + str(norm))\n}}\n\nworkflow {wf}(amount: int, tag: str) to Result[str] {{\n    let n = {a1}(amount)?\n    let res = {a2}(n, tag)?\n    return Ok(res)\n}}"),
            test_harness: None,
            wrong_stub: None,
            think_plan: None,
            emit_think_bridge: false,
            difficulty: 5,
        });
    }
    out
}
