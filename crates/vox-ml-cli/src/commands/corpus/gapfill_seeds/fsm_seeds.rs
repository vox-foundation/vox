//! Orthogonal Stream-B-distinct `state_machine` keyword declaration + companion evaluator seeds
//! (`10 x 9 = 90` singletons), plus delegation to `fsm_trace_seeds` (`11 x 12 = 132` ADT-FSM singletons).

#[path = "fsm_trace_seeds.rs"]
mod fsm_trace_seeds;

use super::super::GapfillSeed;

fn build_sm_keyword_decl(sm_top: usize, sm_name: &str) -> String {
    match sm_top {
        0 => format!(
            "state_machine {sm_name} {{\n    state Idle\n    state Active\n    terminal state Done\n    on Start from Idle -> Active\n    on Start from Active -> Active\n    on Finish from any -> Done\n}}"
        ),
        1 => format!(
            "state_machine {sm_name} {{\n    state Queued\n    state Running(attempt: int)\n    state Backoff(ms: int)\n    terminal state Succeeded\n    terminal state Failed\n    on Step from Queued -> Running\n    on Step from Running(_) -> Backoff\n    on Step from Backoff(_) -> Running\n    on Complete from any -> Succeeded\n    on Abort from any -> Failed\n}}"
        ),
        2 => format!(
            "partial state_machine {sm_name} {{\n    state Draft\n    state Review(approvals: int)\n    state Approved\n    terminal state Published\n    on Submit from Draft -> Review\n    on Approve from Review(_) -> Approved\n    on Publish from Approved -> Published\n}}"
        ),
        3 => format!(
            "state_machine {sm_name} {{\n    state Closed\n    state HalfOpen\n    state Open\n    terminal state Retired\n    on Trip from Closed -> Open\n    on Trip from HalfOpen -> Open\n    on Trip from Open -> Open\n    on Probe from any -> HalfOpen\n    on Retire from any -> Retired\n}}"
        ),
        4 => format!(
            "partial state_machine {sm_name} {{\n    state Unauthenticated\n    state MfaChallenge(tries: int)\n    state SessionReady(role: str)\n    state LockedOut\n    terminal state Terminated\n    on LoginOk from Unauthenticated -> MfaChallenge\n    on MfaOk from MfaChallenge(_) -> SessionReady\n    on MfaFail from MfaChallenge(_) -> LockedOut\n    on Close from SessionReady(_) -> Terminated\n}}"
        ),
        5 => format!(
            "state_machine {sm_name} {{\n    state Init\n    state Voting\n    terminal state Committed\n    terminal state Aborted\n    on Propose from Init -> Voting\n    on Propose from Voting -> Voting\n    on Commit from any -> Committed\n    on Rollback from any -> Aborted\n}}"
        ),
        6 => format!(
            "partial state_machine {sm_name} {{\n    state Cold\n    state Warming(pct: int, ready: bool)\n    state Hot\n    terminal state Drained\n    on Heat from Cold -> Warming\n    on Promote from Warming(_, _) -> Hot\n    on Drain from Hot -> Drained\n}}"
        ),
        7 => format!(
            "state_machine {sm_name} {{\n    state Disconnected\n    state Handshake(nonce: str)\n    terminal state ClosedClean\n    on Connect from Disconnected -> Handshake\n    on Connect from Handshake(_) -> Handshake\n    on Disconnect from any -> ClosedClean\n}}"
        ),
        8 => format!(
            "partial state_machine {sm_name} {{\n    state Pending\n    state Authorized(cents: int)\n    state Captured(cents: int)\n    terminal state Settled\n    terminal state Voided\n    on Auth from Pending -> Authorized\n    on Capture from Authorized(_) -> Captured\n    on Settle from Captured(_) -> Settled\n    on Void from Pending -> Voided\n}}"
        ),
        _ => format!(
            "state_machine {sm_name} {{\n    state Green\n    state Yellow\n    state Red\n    terminal state Offline\n    on Cycle from Green -> Yellow\n    on Cycle from Yellow -> Red\n    on Cycle from Red -> Green\n    on Shutdown from any -> Offline\n}}"
        ),
    }
}

fn build_sm_companion_fn(
    fn_var: usize,
    idx: usize,
    fn_name: &str,
) -> (String, String, &'static str, &'static str) {
    match fn_var {
        0 => (
            format!(
                "type Phase_{idx} =\n    | PhIdle\n    | PhRun(ticks: int)\n    | PhHalted\n\nfn {fn_name}(events: list[int]) to int {{\n    let mut ph: Phase_{idx} = PhIdle\n    for ev in events {{\n        ph = match ph {{\n            PhIdle => if ev > 0 {{ PhRun(1) }} else {{ PhIdle }}\n            PhRun(t) => if ev < 0 {{ PhHalted }} else {{ PhRun(t + ev) }}\n            PhHalted => PhHalted\n        }}\n    }}\n    return match ph {{\n        PhIdle => 0\n        PhRun(t) => t\n        PhHalted => -1\n    }}\n}}"
            ),
            format!(
                "fn __vox_eval_harness() to str {{\n    assert({fn_name}([2, 4, 3]) == 8)\n    assert({fn_name}([2, -1, 5]) == -1)\n    assert({fn_name}([]) == 0)\n    return \"ok\"\n}}"
            ),
            "int",
            "-999",
        ),
        1 => (
            format!(
                "fn {fn_name}(events: list[int]) to str {{\n    let mut retries: int = 0\n    for ev in events {{\n        if ev == 0 {{\n            retries = retries + 1\n        }} else if ev > 0 and retries < 3 {{\n            return \"ready\"\n        }}\n    }}\n    if retries >= 3 {{ return \"locked\" }}\n    return \"idle\"\n}}"
            ),
            format!(
                "fn __vox_eval_harness() to str {{\n    assert({fn_name}([0, 5]) == \"ready\")\n    assert({fn_name}([0, 0, 0, 5]) == \"locked\")\n    assert({fn_name}([]) == \"idle\")\n    return \"ok\"\n}}"
            ),
            "str",
            "\"__wrong__\"",
        ),
        2 => (
            format!(
                "type Gate_{idx} =\n    | OpenGate(score: int)\n    | Tripped(code: int)\n\nfn {fn_name}(events: list[int]) to int {{\n    let mut g: Gate_{idx} = OpenGate(0)\n    for ev in events {{\n        g = match g {{\n            OpenGate(s) => if ev < 0 {{ Tripped(-ev) }} else {{ OpenGate(s + ev + 2) }}\n            Tripped(c) => if ev == 99 {{ OpenGate(0) }} else {{ Tripped(c) }}\n        }}\n    }}\n    return match g {{\n        OpenGate(s) => s\n        Tripped(c) => -c\n    }}\n}}"
            ),
            format!(
                "fn __vox_eval_harness() to str {{\n    assert({fn_name}([2, 3]) == 9)\n    assert({fn_name}([2, -7, 4]) == -7)\n    assert({fn_name}([2, -7, 99, 1]) == 3)\n    return \"ok\"\n}}"
            ),
            "int",
            "-888",
        ),
        3 => (
            format!(
                "fn {fn_name}(events: list[int]) to Result[int] {{\n    let mut armed: bool = false\n    let mut count: int = 0\n    for ev in events {{\n        if ev == 1 {{ armed = true }} else if ev == 2 and armed {{ count = count + 3 }} else if ev < 0 {{ return Error(\"fault\") }}\n    }}\n    return Ok(count)\n}}"
            ),
            format!(
                "fn __vox_eval_harness() to str {{\n    assert({fn_name}([1, 2, 2]).unwrap() == 6)\n    assert({fn_name}([1, -1]).is_err())\n    return \"ok\"\n}}"
            ),
            "Result[int]",
            "Error(\"__wrong__\")",
        ),
        4 => (
            format!(
                "type Lease_{idx} =\n    | Unheld\n    | Held(owner: int, ttl: int)\n\nfn {fn_name}(events: list[int]) to int {{\n    let mut ls: Lease_{idx} = Unheld\n    for ev in events {{\n        ls = match ls {{\n            Unheld => if ev > 0 {{ Held(ev, 3) }} else {{ Unheld }}\n            Held(ow, ttl) => if ev == 0 {{\n                if ttl <= 1 {{ Unheld }} else {{ Held(ow, ttl - 1) }}\n            }} else {{\n                Held(ow, ttl + 1)\n            }}\n        }}\n    }}\n    return match ls {{\n        Unheld => 0\n        Held(ow, ttl) => ow * 10 + ttl\n    }}\n}}"
            ),
            format!(
                "fn __vox_eval_harness() to str {{\n    assert({fn_name}([4, 0, 0]) == 41)\n    assert({fn_name}([4, 0, 0, 0]) == 0)\n    return \"ok\"\n}}"
            ),
            "int",
            "-777",
        ),
        5 => (
            format!(
                "type Quota_{idx} =\n    | Within(rem: int)\n    | Exhausted(over: int)\n\nfn {fn_name}(events: list[int]) to int {{\n    let mut q: Quota_{idx} = Within(10)\n    let mut i: int = 0\n    while i < events.len() {{\n        let cost: int = events[i].unwrap()\n        q = match q {{\n            Within(r) => if cost <= r {{ Within(r - cost) }} else {{ Exhausted(cost - r) }}\n            Exhausted(ov) => Exhausted(ov + cost)\n        }}\n        i = i + 1\n    }}\n    return match q {{\n        Within(r) => r\n        Exhausted(ov) => -ov\n    }}\n}}"
            ),
            format!(
                "fn __vox_eval_harness() to str {{\n    assert({fn_name}([3, 4]) == 3)\n    assert({fn_name}([6, 7, 2]) == -5)\n    return \"ok\"\n}}"
            ),
            "int",
            "-666",
        ),
        6 => (
            format!(
                "fn {fn_name}(events: list[int]) to Result[bool] {{\n    let mut state_code: int = 0\n    for ev in events {{\n        if state_code == 0 and ev == 1 {{ state_code = 1 }} else if state_code == 1 and ev > 1 {{ state_code = state_code + ev }} else if ev < 0 {{ return Error(\"aborted\") }}\n    }}\n    return Ok(state_code >= 5)\n}}"
            ),
            format!(
                "fn __vox_eval_harness() to str {{\n    assert({fn_name}([1, 4, 5]).unwrap())\n    assert({fn_name}([1, -2]).is_err())\n    return \"ok\"\n}}"
            ),
            "Result[bool]",
            "Error(\"__wrong__\")",
        ),
        7 => (
            format!(
                "type SyncNode_{idx} =\n    | Lagging(behind: int)\n    | Synced\n    | SplitBrain\n\nfn {fn_name}(events: list[int]) to int {{\n    let mut nd: SyncNode_{idx} = Lagging(4)\n    for ev in events {{\n        nd = match nd {{\n            Lagging(b) => if ev < 0 {{ SplitBrain }} else if b <= ev {{ Synced }} else {{ Lagging(b - ev) }}\n            Synced => if ev < 0 {{ SplitBrain }} else if ev == 0 {{ Lagging(1) }} else {{ Synced }}\n            SplitBrain => SplitBrain\n        }}\n    }}\n    return match nd {{\n        Lagging(b) => b\n        Synced => 100\n        SplitBrain => -50\n    }}\n}}"
            ),
            format!(
                "fn __vox_eval_harness() to str {{\n    assert({fn_name}([2, 2]) == 100)\n    assert({fn_name}([2, 2, 0]) == 1)\n    assert({fn_name}([1, -1]) == -50)\n    return \"ok\"\n}}"
            ),
            "int",
            "-555",
        ),
        _ => (
            format!(
                "type Valve_{idx} =\n    | Shut\n    | Throttled(pct: int)\n    | WideOpen\n\nfn {fn_name}(events: list[int]) to int {{\n    let mut v: Valve_{idx} = Shut\n    let mut transitions: int = 0\n    for ev in events {{\n        let nxt: Valve_{idx} = match v {{\n            Shut => if ev > 0 {{ Throttled(ev) }} else {{ Shut }}\n            Throttled(p) => if p + ev >= 10 {{ WideOpen }} else if ev < 0 {{ Shut }} else {{ Throttled(p + ev) }}\n            WideOpen => if ev < 0 {{ Shut }} else {{ WideOpen }}\n        }}\n        v = nxt\n        transitions = transitions + 1\n    }}\n    let base: int = match v {{\n        Shut => 0\n        Throttled(p) => p\n        WideOpen => 10\n    }}\n    return base * 10 + transitions\n}}"
            ),
            format!(
                "fn __vox_eval_harness() to str {{\n    assert({fn_name}([4, 7]) == 102)\n    assert({fn_name}([4, -1]) == 2)\n    return \"ok\"\n}}"
            ),
            "int",
            "-444",
        ),
    }
}

#[must_use]
pub(super) fn build_fsm_seeds() -> Vec<GapfillSeed> {
    let mut out = Vec::with_capacity(235);
    for sm_top in 0..10usize {
        for fn_var in 0..9usize {
            let idx = sm_top * 9 + fn_var;
            let sm_name = format!("LifecycleSm_{sm_top}_{fn_var}");
            let fn_name = format!("sm_guard_{sm_top}_{fn_var}");
            let sm_decl = build_sm_keyword_decl(sm_top, &sm_name);
            let (fn_vox, h_vox, ret_ty, wrong_ret) = build_sm_companion_fn(fn_var, idx, &fn_name);
            let think_only = (sm_top + fn_var * 2) % 5 == 0;
            out.push(GapfillSeed {
                id: format!("v96_sm_kw_{sm_top}_{fn_var}"),
                category: "state_machine".into(),
                spec_prose: format!("Declare Vox `{sm_name}` state machine and transition evaluator `{fn_name}(events)`."),
                signature: format!("state_machine {sm_name} {{ ... }}\nfn {fn_name}(events: list[int]) to {ret_ty}"),
                reference_vox: format!("{sm_decl}\n\n{fn_vox}"),
                test_harness: Some(h_vox),
                wrong_stub: Some(format!("{sm_decl}\n\nfn {fn_name}(events: list[int]) to {ret_ty} {{ return {wrong_ret} }}")),
                think_plan: think_only.then(|| format!("1. Declare `{sm_name}` ensuring all non-terminal `(state, event)` transitions are well-formed.\n2. Implement `{fn_name}` over `events` matching boundary transitions.")),
                emit_think_bridge: think_only,
                difficulty: 6,
            });
        }
    }
    out.extend(fsm_trace_seeds::build_fsm_trace_seeds());
    out
}
