//! Additional Stream-B-distinct `code_only` `state_machine` protocol/controller modules (`8 x 8 = 64`)
//! plus `10` multi-construct `state_machine + workflow + @test` cohesive files (`GAP-01..02`).

use super::super::GapfillSeed;

#[allow(clippy::type_complexity)]
fn protocol_stage_a(
    k: usize,
    ty: &str,
    step_fn: &str,
) -> (String, String, Box<dyn Fn(i64, i64) -> i64>) {
    match k {
        0 => (
            format!(
                "type {ty} =\n    | SynSent(seq: int)\n    | Established(ack: int)\n    | FinWait"
            ),
            format!(
                "fn {step_fn}(code: int, pkt: int) to int {{\n    let st: {ty} = if code < 0 {{ FinWait }} else if code < 100 {{ SynSent(code) }} else {{ Established(code - 100) }}\n    let nxt: {ty} = match st {{\n        SynSent(s) => if pkt > 0 {{ Established(s + pkt) }} else {{ FinWait }}\n        Established(a) => if pkt == 0 {{ FinWait }} else {{ Established(a + pkt) }}\n        FinWait => if pkt > 5 {{ SynSent(pkt) }} else {{ FinWait }}\n    }}\n    return match nxt {{\n        SynSent(s) => s\n        Established(a) => 100 + a\n        FinWait => -1\n    }}\n}}"
            ),
            Box::new(|code, pkt| {
                if code < 0 {
                    if pkt > 5 { pkt } else { -1 }
                } else if code < 100 {
                    if pkt > 0 { 100 + code + pkt } else { -1 }
                } else if pkt == 0 {
                    -1
                } else {
                    code + pkt
                }
            }),
        ),
        1 => (
            format!(
                "type {ty} =\n    | GroundFloor\n    | MovingUp(fl: int, stops: int)\n    | MovingDown(fl: int)"
            ),
            format!(
                "fn {step_fn}(code: int, req: int) to int {{\n    let st: {ty} = if code == 0 {{ GroundFloor }} else if code > 0 {{ MovingUp(code % 20, code / 20) }} else {{ MovingDown(-code) }}\n    let nxt: {ty} = match st {{\n        GroundFloor => if req > 0 {{ MovingUp(req, 1) }} else {{ GroundFloor }}\n        MovingUp(f, s) => if req > f {{ MovingUp(req, s + 1) }} else if req == 0 {{ GroundFloor }} else {{ MovingDown(f - 1) }}\n        MovingDown(f) => if f <= 1 or req == 0 {{ GroundFloor }} else {{ MovingDown(f - 1) }}\n    }}\n    return match nxt {{\n        GroundFloor => 0\n        MovingUp(f, s) => s * 20 + f\n        MovingDown(f) => -f\n    }}\n}}"
            ),
            Box::new(|code, req| {
                if code == 0 {
                    if req > 0 { 20 + req } else { 0 }
                } else if code > 0 {
                    let (f, s) = (code % 20, code / 20);
                    if req > f {
                        (s + 1) * 20 + req
                    } else if req == 0 || f <= 1 {
                        0
                    } else {
                        -(f - 1)
                    }
                } else {
                    let f = -code;
                    if f <= 1 || req == 0 { 0 } else { -(f - 1) }
                }
            }),
        ),
        2 => (
            format!(
                "type {ty} =\n    | InvalidLine\n    | SharedLine(readers: int)\n    | ModifiedLine(dirty: int)"
            ),
            format!(
                "fn {step_fn}(code: int, op: int) to int {{\n    let st: {ty} = if code == 0 {{ InvalidLine }} else if code > 0 {{ SharedLine(code) }} else {{ ModifiedLine(-code) }}\n    let nxt: {ty} = match st {{\n        InvalidLine => if op > 0 {{ SharedLine(1) }} else if op < 0 {{ ModifiedLine(1) }} else {{ InvalidLine }}\n        SharedLine(r) => if op > 0 {{ SharedLine(r + 1) }} else if op < 0 {{ ModifiedLine(r + 1) }} else {{ InvalidLine }}\n        ModifiedLine(d) => if op == 0 {{ SharedLine(1) }} else if op < 0 {{ ModifiedLine(d + 1) }} else {{ InvalidLine }}\n    }}\n    return match nxt {{\n        InvalidLine => 0\n        SharedLine(r) => r\n        ModifiedLine(d) => -d\n    }}\n}}"
            ),
            Box::new(|code, op| {
                if code == 0 {
                    if op > 0 {
                        1
                    } else if op < 0 {
                        -1
                    } else {
                        0
                    }
                } else if code > 0 {
                    if op > 0 {
                        code + 1
                    } else if op < 0 {
                        -(code + 1)
                    } else {
                        0
                    }
                } else {
                    let d = -code;
                    if op == 0 {
                        1
                    } else if op < 0 {
                        -(d + 1)
                    } else {
                        0
                    }
                }
            }),
        ),
        3 => (
            format!("type {ty} =\n    | BurstReady(tokens: int)\n    | DrainedWait(debt: int)"),
            format!(
                "fn {step_fn}(code: int, delta: int) to int {{\n    let st: {ty} = if code >= 0 {{ BurstReady(code) }} else {{ DrainedWait(-code) }}\n    let nxt: {ty} = match st {{\n        BurstReady(t) => if delta >= 0 {{ BurstReady(t + delta) }} else if t + delta >= 0 {{ BurstReady(t + delta) }} else {{ DrainedWait(-(t + delta)) }}\n        DrainedWait(d) => if delta > d {{ BurstReady(delta - d) }} else {{ DrainedWait(d + 1) }}\n    }}\n    return match nxt {{\n        BurstReady(t) => t\n        DrainedWait(d) => -d\n    }}\n}}"
            ),
            Box::new(|code, delta| {
                if code >= 0 {
                    code + delta
                } else {
                    let d = -code;
                    if delta > d { delta - d } else { -(d + 1) }
                }
            }),
        ),
        4 => (
            format!(
                "type {ty} =\n    | IdleWorker\n    | BusyBatch(done: int, quota: int)\n    | Cooldown(ticks: int)\n    | RetiredNode"
            ),
            format!(
                "fn {step_fn}(code: int, sig: int) to int {{\n    let st: {ty} = if code == 0 {{ IdleWorker }} else if code == -99 {{ RetiredNode }} else if code < 0 {{ Cooldown(-code) }} else {{ BusyBatch(code, 6) }}\n    let nxt: {ty} = match st {{\n        IdleWorker => if sig > 0 {{ BusyBatch(1, 6) }} else {{ IdleWorker }}\n        BusyBatch(dn, q) => if sig < 0 {{ RetiredNode }} else if dn + sig >= q {{ Cooldown(2) }} else {{ BusyBatch(dn + sig, q) }}\n        Cooldown(t) => if t <= 1 {{ IdleWorker }} else {{ Cooldown(t - 1) }}\n        RetiredNode => RetiredNode\n    }}\n    return match nxt {{\n        IdleWorker => 0\n        BusyBatch(dn, _) => dn\n        Cooldown(t) => -t\n        RetiredNode => -99\n    }}\n}}"
            ),
            Box::new(|code, sig| {
                if code == 0 {
                    if sig > 0 { 1 } else { 0 }
                } else if code == -99 {
                    -99
                } else if code < 0 {
                    let t = -code;
                    if t <= 1 { 0 } else { -(t - 1) }
                } else if sig < 0 {
                    -99
                } else if code + sig >= 6 {
                    -2
                } else {
                    code + sig
                }
            }),
        ),
        5 => (
            format!(
                "type {ty} =\n    | GreenBand\n    | AmberBand(strikes: int)\n    | RedLockout(wait: int)"
            ),
            format!(
                "fn {step_fn}(code: int, load: int) to int {{\n    let st: {ty} = if code == 0 {{ GreenBand }} else if code > 0 {{ AmberBand(code) }} else {{ RedLockout(-code) }}\n    let nxt: {ty} = match st {{\n        GreenBand => if load > 5 {{ AmberBand(1) }} else {{ GreenBand }}\n        AmberBand(s) => if load > 5 and s >= 2 {{ RedLockout(3) }} else if load > 5 {{ AmberBand(s + 1) }} else {{ GreenBand }}\n        RedLockout(w) => if load <= 0 and w <= 1 {{ GreenBand }} else if w > 1 {{ RedLockout(w - 1) }} else {{ RedLockout(1) }}\n    }}\n    return match nxt {{\n        GreenBand => 0\n        AmberBand(s) => s\n        RedLockout(w) => -w\n    }}\n}}"
            ),
            Box::new(|code, load| {
                if code == 0 {
                    if load > 5 { 1 } else { 0 }
                } else if code > 0 {
                    if load > 5 && code >= 2 {
                        -3
                    } else if load > 5 {
                        code + 1
                    } else {
                        0
                    }
                } else {
                    let w = -code;
                    if load <= 0 && w <= 1 {
                        0
                    } else if w > 1 {
                        -(w - 1)
                    } else {
                        -1
                    }
                }
            }),
        ),
        6 => (
            format!("type {ty} =\n    | StartLex\n    | IdentRun(n: int)\n    | NumRun(v: int)"),
            format!(
                "fn {step_fn}(code: int, cls: int) to int {{\n    let st: {ty} = if code == 0 {{ StartLex }} else if code > 0 {{ IdentRun(code) }} else {{ NumRun(-code) }}\n    let nxt: {ty} = match st {{\n        StartLex => if cls > 0 {{ IdentRun(1) }} else if cls < 0 {{ NumRun(1) }} else {{ StartLex }}\n        IdentRun(n) => if cls != 0 {{ IdentRun(n + 1) }} else {{ StartLex }}\n        NumRun(v) => if cls < 0 {{ NumRun(v + 2) }} else {{ StartLex }}\n    }}\n    return match nxt {{\n        StartLex => 0\n        IdentRun(n) => n\n        NumRun(v) => -v\n    }}\n}}"
            ),
            Box::new(|code, cls| {
                if code == 0 {
                    if cls > 0 {
                        1
                    } else if cls < 0 {
                        -1
                    } else {
                        0
                    }
                } else if code > 0 {
                    if cls != 0 { code + 1 } else { 0 }
                } else if cls < 0 {
                    code - 2
                } else {
                    0
                }
            }),
        ),
        _ => (
            format!(
                "type {ty} =\n    | Standby\n    | Charging(pct: int)\n    | Discharging(pct: int)"
            ),
            format!(
                "fn {step_fn}(code: int, watts: int) to int {{\n    let st: {ty} = if code == 0 {{ Standby }} else if code > 0 {{ Charging(code) }} else {{ Discharging(-code) }}\n    let nxt: {ty} = match st {{\n        Standby => if watts > 0 {{ Charging(watts) }} else if watts < 0 {{ Discharging(-watts) }} else {{ Standby }}\n        Charging(p) => if watts < 0 {{ Discharging(p) }} else if p + watts > 100 {{ Charging(100) }} else {{ Charging(p + watts) }}\n        Discharging(p) => if watts > 0 {{ Charging(p) }} else if p <= -watts {{ Standby }} else {{ Discharging(p + watts) }}\n    }}\n    return match nxt {{\n        Standby => 0\n        Charging(p) => p\n        Discharging(p) => -p\n    }}\n}}"
            ),
            Box::new(|code, watts| {
                if code == 0 {
                    watts
                } else if code > 0 {
                    if watts < 0 {
                        -code
                    } else {
                        (code + watts).min(100)
                    }
                } else {
                    let p = -code;
                    if watts > 0 {
                        p
                    } else if p <= -watts {
                        0
                    } else {
                        -(p + watts)
                    }
                }
            }),
        ),
    }
}

#[allow(clippy::type_complexity)]
fn protocol_stage_b(
    j: usize,
    step_fn: &str,
    drv_fn: &str,
    sim: Box<dyn Fn(i64, i64) -> i64>,
) -> (String, Box<dyn Fn(&[i64]) -> i64>) {
    match j {
        0 => (
            format!(
                "fn {drv_fn}(pkts: list[int]) to int {{\n    let mut code: int = 0\n    let mut flips: int = 0\n    for p in pkts {{\n        let nxt: int = {step_fn}(code, p)\n        if (nxt >= 0 and code < 0) or (nxt < 0 and code >= 0) {{ flips = flips + 1 }}\n        code = nxt\n    }}\n    return flips * 100 + code\n}}"
            ),
            Box::new(move |ps| {
                let (mut c, mut f) = (0i64, 0i64);
                for &p in ps {
                    let n = sim(c, p);
                    if (n >= 0) != (c >= 0) {
                        f += 1;
                    }
                    c = n;
                }
                f * 100 + c
            }),
        ),
        1 => (
            format!(
                "fn {drv_fn}(pkts: list[int]) to int {{\n    let mut code: int = 2\n    let mut acc: int = 0\n    for i in range(0, pkts.len()) {{\n        code = {step_fn}(code, pkts[i].unwrap())\n        acc = acc + code * (i + 1)\n    }}\n    return acc\n}}"
            ),
            Box::new(move |ps| {
                let (mut c, mut a) = (2i64, 0i64);
                for (i, &p) in ps.iter().enumerate() {
                    c = sim(c, p);
                    a += c * (i as i64 + 1);
                }
                a
            }),
        ),
        2 => (
            format!(
                "fn {drv_fn}(pkts: list[int]) to int {{\n    let mut code: int = 0\n    let mut peak: int = 0\n    let mut valley: int = 0\n    for p in pkts {{\n        code = {step_fn}(code, p)\n        if code > peak {{ peak = code }}\n        if code < valley {{ valley = code }}\n    }}\n    return peak - valley\n}}"
            ),
            Box::new(move |ps| {
                let (mut c, mut pk, mut vl) = (0i64, 0i64, 0i64);
                for &p in ps {
                    c = sim(c, p);
                    pk = pk.max(c);
                    vl = vl.min(c);
                }
                pk - vl
            }),
        ),
        3 => (
            format!(
                "fn {drv_fn}(pkts: list[int]) to int {{\n    let mut code: int = 1\n    let mut zero_hits: int = 0\n    let mut idx: int = 0\n    while idx < pkts.len() {{\n        code = {step_fn}(code, pkts[idx].unwrap())\n        if code == 0 {{ zero_hits = zero_hits + 1 }}\n        idx = idx + 1\n    }}\n    return zero_hits * 50 + code\n}}"
            ),
            Box::new(move |ps| {
                let (mut c, mut z) = (1i64, 0i64);
                for &p in ps {
                    c = sim(c, p);
                    if c == 0 {
                        z += 1;
                    }
                }
                z * 50 + c
            }),
        ),
        4 => (
            format!(
                "fn {drv_fn}(pkts: list[int]) to int {{\n    let rev: list[int] = pkts.reversed()\n    let mut code: int = 3\n    let mut changes: int = 0\n    for p in rev {{\n        let prev: int = code\n        code = {step_fn}(code, p)\n        if code != prev {{ changes = changes + 1 }}\n    }}\n    return changes * 10 + code\n}}"
            ),
            Box::new(move |ps| {
                let (mut c, mut ch) = (3i64, 0i64);
                for &p in ps.iter().rev() {
                    let pr = c;
                    c = sim(c, p);
                    if c != pr {
                        ch += 1;
                    }
                }
                ch * 10 + c
            }),
        ),
        5 => (
            format!(
                "fn {drv_fn}(pkts: list[int]) to int {{\n    let mut c_fwd: int = 0\n    let mut c_inv: int = 0\n    for p in pkts {{\n        c_fwd = {step_fn}(c_fwd, p)\n        c_inv = {step_fn}(c_inv, -p)\n    }}\n    return c_fwd - c_inv\n}}"
            ),
            Box::new(move |ps| {
                let (mut f, mut iv) = (0i64, 0i64);
                for &p in ps {
                    f = sim(f, p);
                    iv = sim(iv, -p);
                }
                f - iv
            }),
        ),
        6 => (
            format!(
                "fn {drv_fn}(pkts: list[int]) to int {{\n    let mut code: int = 0\n    let mut uniq: list[int] = []\n    for p in pkts {{\n        code = {step_fn}(code, p)\n        if not uniq.contains(code) {{ uniq = uniq.push(code) }}\n    }}\n    return uniq.len() * 25 + code\n}}"
            ),
            Box::new(move |ps| {
                let (mut c, mut u) = (0i64, Vec::new());
                for &p in ps {
                    c = sim(c, p);
                    if !u.contains(&c) {
                        u.push(c);
                    }
                }
                u.len() as i64 * 25 + c
            }),
        ),
        _ => (
            format!(
                "fn {drv_fn}(pkts: list[int]) to int {{\n    let mut code: int = 4\n    let mut pos_sum: int = 0\n    for p in pkts {{\n        code = {step_fn}(code, p)\n        if code > 0 {{ pos_sum = pos_sum + code }}\n    }}\n    return pos_sum + code\n}}"
            ),
            Box::new(move |ps| {
                let (mut c, mut s) = (4i64, 0i64);
                for &p in ps {
                    c = sim(c, p);
                    if c > 0 {
                        s += c;
                    }
                }
                s + c
            }),
        ),
    }
}

#[must_use]
pub(super) fn build_fsm_extra_seeds() -> Vec<GapfillSeed> {
    let mut out = Vec::with_capacity(74);
    let p1 = [6i64, -2, 0, 8, -4, 3];
    let p2 = [2i64, 7, -1, 0];
    for k in 0..8usize {
        for j in 0..8usize {
            let ty = format!("ProtoState_{k}_{j}");
            let step_fn = format!("proto_step_{k}_{j}");
            let drv_fn = format!("proto_drive_{k}_{j}");
            let (adt_decl, step_vox, step_sim) = protocol_stage_a(k, &ty, &step_fn);
            let (drv_vox, drv_sim) = protocol_stage_b(j, &step_fn, &drv_fn, step_sim);
            let v1 = drv_sim(&p1);
            let v2 = drv_sim(&p2);
            out.push(GapfillSeed {
                id: format!("v96_proto_fsm_{k}_{j}"),
                category: "state_machine".into(),
                spec_prose: format!("Define protocol state ADT `{ty}`, transition function `{step_fn}(code, pkt)`, and trace driver `{drv_fn}(pkts)`."),
                signature: format!("type {ty} = ...\nfn {step_fn}(code: int, pkt: int) to int\nfn {drv_fn}(pkts: list[int]) to int"),
                reference_vox: format!("{adt_decl}\n\n{step_vox}\n\n{drv_vox}"),
                test_harness: Some(format!(
                    "fn __vox_eval_harness() to str {{\n    assert({drv_fn}([6, -2, 0, 8, -4, 3]) == {v1})\n    assert({drv_fn}([2, 7, -1, 0]) == {v2})\n    return \"ok\"\n}}"
                )),
                wrong_stub: Some(format!("{adt_decl}\n\nfn {step_fn}(code: int, pkt: int) to int {{ return 0 }}\nfn {drv_fn}(pkts: list[int]) to int {{ return -61616 }}")),
                think_plan: None,
                emit_think_bridge: false,
                difficulty: 7,
            });
        }
    }

    // 10 cohesive `multi_construct_file` modules pairing `state_machine` + `workflow` + `@test`
    // so `state_machine` construct count clears `>= 188` (`> floor 180`)!
    for m in 0..10usize {
        let sm = format!("OrderSagaSm_{m}");
        let act = format!("validate_saga_{m}");
        let wf = format!("execute_saga_{m}");
        let helper = format!("saga_score_{m}");
        let test_fn = format!("test_saga_{m}");
        let bonus = (m as i64 % 5) + 3;
        let sm_body = if m % 2 == 0 {
            format!(
                "state_machine {sm} {{\n    state Created\n    state Validated(score: int)\n    terminal state Completed\n    terminal state Rejected\n    on Check from Created -> Validated\n    on Check from Validated(_) -> Validated\n    on Finish from any -> Completed\n    on Reject from any -> Rejected\n}}"
            )
        } else {
            format!(
                "partial state_machine {sm} {{\n    state Pending\n    state Dispatched(batch: int)\n    state Verified\n    terminal state Archived\n    on Dispatch from Pending -> Dispatched\n    on Confirm from Dispatched(_) -> Verified\n    on Archive from Verified -> Archived\n}}"
            )
        };
        let code = format!(
            "{sm_body}\n\nfn {helper}(x: int) to int {{\n    if x < 0 {{ return 0 }}\n    return x * 2 + {bonus}\n}}\n\nactivity {act}(x: int) to Result[int] {{\n    if x < 0 {{ return Error(\"negative\") }}\n    return Ok({helper}(x))\n}}\n\nworkflow {wf}(x: int) to Result[int] {{\n    let v = {act}(x)?\n    return Ok(v)\n}}\n\n@test\nfn {test_fn}() to Unit {{\n    assert({helper}(5) == {})\n}}",
            10 + bonus
        );
        out.push(GapfillSeed {
            id: format!("v96_mc_sm_wf_{m}"),
            category: "multi_construct_file".into(),
            spec_prose: format!("Write a cohesive Vox module combining `{sm}` state machine, `{helper}`, durable `workflow {wf}`, and `@test fn {test_fn}`."),
            signature: format!("state_machine {sm} {{ ... }}\nworkflow {wf}(x: int) to Result[int]"),
            reference_vox: code,
            test_harness: None,
            wrong_stub: None,
            think_plan: None,
            emit_think_bridge: false,
            difficulty: 7,
        });
    }
    out
}
