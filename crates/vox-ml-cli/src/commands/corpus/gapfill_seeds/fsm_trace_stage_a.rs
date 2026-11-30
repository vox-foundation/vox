//! Stage-A ADT finite-state transition trace generators (`11` Stream-B-distinct topologies).

#[allow(clippy::type_complexity)]
pub(super) fn build_fsm_trace_stage_a(
    f_kind: usize,
    st_ty: &str,
    tr_fn: &str,
) -> (String, String, Box<dyn Fn(&[&str]) -> Vec<i64>>) {
    match f_kind {
        0 => (
            format!("type {st_ty} =\n    | Closed\n    | Open(fails: int)\n    | HalfOpen"),
            format!(
                "fn {tr_fn}(evs: list[str]) to list[int] {{\n    let mut cur: {st_ty} = Closed\n    let mut log: list[int] = []\n    for ev in evs {{\n        cur = match cur {{\n            Closed => if ev == \"fail\" {{ Open(1) }} else {{ Closed }}\n            Open(n) => if ev == \"probe\" {{ HalfOpen }} else if ev == \"fail\" {{ Open(n + 1) }} else {{ Open(n) }}\n            HalfOpen => if ev == \"ok\" {{ Closed }} else {{ Open(3) }}\n        }}\n        let code: int = match cur {{\n            Closed => 10\n            HalfOpen => 20\n            Open(n) => 100 + n\n        }}\n        log = log.push(code)\n    }}\n    return log\n}}"
            ),
            Box::new(|evs| {
                let (mut s, mut out) = (0i64, Vec::new());
                for &e in evs {
                    s = if s == 0 {
                        if e == "fail" { 1 } else { 0 }
                    } else if s > 0 {
                        if e == "probe" {
                            -1
                        } else if e == "fail" {
                            s + 1
                        } else {
                            s
                        }
                    } else if e == "ok" {
                        0
                    } else {
                        3
                    };
                    out.push(if s == 0 {
                        10
                    } else if s == -1 {
                        20
                    } else {
                        100 + s
                    });
                }
                out
            }),
        ),
        1 => (
            format!("type {st_ty} =\n    | Idle\n    | Credit(cents: int)\n    | VendOk"),
            format!(
                "fn {tr_fn}(evs: list[str]) to list[int] {{\n    let mut cur: {st_ty} = Idle\n    let mut log: list[int] = []\n    for ev in evs {{\n        cur = match cur {{\n            Idle => if ev == \"q\" {{ Credit(25) }} else if ev == \"d\" {{ Credit(10) }} else {{ Idle }}\n            Credit(c) => if ev == \"q\" {{ Credit(c + 25) }} else if ev == \"buy\" and c >= 35 {{ VendOk }} else if ev == \"cancel\" {{ Idle }} else {{ Credit(c) }}\n            VendOk => if ev == \"reset\" {{ Idle }} else {{ VendOk }}\n        }}\n        let code: int = match cur {{\n            Idle => 0\n            Credit(c) => c\n            VendOk => 200\n        }}\n        log = log.push(code)\n    }}\n    return log\n}}"
            ),
            Box::new(|evs| {
                let (mut st, mut out) = ((0i64, 0i64), Vec::new());
                for &e in evs {
                    st = match st.0 {
                        0 => {
                            if e == "q" {
                                (1, 25)
                            } else if e == "d" {
                                (1, 10)
                            } else {
                                (0, 0)
                            }
                        }
                        1 => {
                            if e == "q" {
                                (1, st.1 + 25)
                            } else if e == "buy" && st.1 >= 35 {
                                (2, 0)
                            } else if e == "cancel" {
                                (0, 0)
                            } else {
                                st
                            }
                        }
                        _ => {
                            if e == "reset" {
                                (0, 0)
                            } else {
                                (2, 0)
                            }
                        }
                    };
                    out.push(match st.0 {
                        0 => 0,
                        1 => st.1,
                        _ => 200,
                    });
                }
                out
            }),
        ),
        2 => (
            format!(
                "type {st_ty} =\n    | Unlocked\n    | Warn(bad: int, escalated: bool)\n    | Locked"
            ),
            format!(
                "fn {tr_fn}(evs: list[str]) to list[int] {{\n    let mut cur: {st_ty} = Unlocked\n    let mut log: list[int] = []\n    for ev in evs {{\n        cur = match cur {{\n            Unlocked => if ev == \"bad\" {{ Warn(1, false) }} else {{ Unlocked }}\n            Warn(b, esc) => if ev == \"ok\" {{ Unlocked }} else if ev == \"bad\" and esc {{ Locked }} else if ev == \"bad\" {{ Warn(b + 1, true) }} else {{ Warn(b, esc) }}\n            Locked => if ev == \"admin\" {{ Unlocked }} else {{ Locked }}\n        }}\n        let code: int = match cur {{\n            Unlocked => 1\n            Warn(b, _) => 10 + b\n            Locked => 99\n        }}\n        log = log.push(code)\n    }}\n    return log\n}}"
            ),
            Box::new(|evs| {
                let (mut st, mut out) = ((0i64, 0i64, false), Vec::new());
                for &e in evs {
                    st = match st.0 {
                        0 => {
                            if e == "bad" {
                                (1, 1, false)
                            } else {
                                (0, 0, false)
                            }
                        }
                        1 => {
                            if e == "ok" {
                                (0, 0, false)
                            } else if e == "bad" && st.2 {
                                (2, 0, false)
                            } else if e == "bad" {
                                (1, st.1 + 1, true)
                            } else {
                                st
                            }
                        }
                        _ => {
                            if e == "admin" {
                                (0, 0, false)
                            } else {
                                (2, 0, false)
                            }
                        }
                    };
                    out.push(match st.0 {
                        0 => 1,
                        1 => 10 + st.1,
                        _ => 99,
                    });
                }
                out
            }),
        ),
        3 => (
            format!(
                "type {st_ty} =\n    | Follower\n    | Candidate(votes: int, term: int)\n    | Leader(term: int)"
            ),
            format!(
                "fn {tr_fn}(evs: list[str]) to list[int] {{\n    let mut cur: {st_ty} = Follower\n    let mut log: list[int] = []\n    for ev in evs {{\n        cur = match cur {{\n            Follower => if ev == \"timeout\" {{ Candidate(1, 1) }} else {{ Follower }}\n            Candidate(v, t) => if ev == \"vote\" and v >= 2 {{ Leader(t) }} else if ev == \"vote\" {{ Candidate(v + 1, t) }} else if ev == \"stepdown\" {{ Follower }} else {{ Candidate(v, t) }}\n            Leader(t) => if ev == \"stepdown\" {{ Follower }} else {{ Leader(t + 1) }}\n        }}\n        let code: int = match cur {{\n            Follower => 0\n            Candidate(v, t) => 50 + v + t\n            Leader(t) => 500 + t\n        }}\n        log = log.push(code)\n    }}\n    return log\n}}"
            ),
            Box::new(|evs| {
                let (mut st, mut out) = ((0i64, 0i64, 0i64), Vec::new());
                for &e in evs {
                    st = match st.0 {
                        0 => {
                            if e == "timeout" {
                                (1, 1, 1)
                            } else {
                                (0, 0, 0)
                            }
                        }
                        1 => {
                            if e == "vote" && st.1 >= 2 {
                                (2, 0, st.2)
                            } else if e == "vote" {
                                (1, st.1 + 1, st.2)
                            } else if e == "stepdown" {
                                (0, 0, 0)
                            } else {
                                st
                            }
                        }
                        _ => {
                            if e == "stepdown" {
                                (0, 0, 0)
                            } else {
                                (2, 0, st.2 + 1)
                            }
                        }
                    };
                    out.push(match st.0 {
                        0 => 0,
                        1 => 50 + st.1 + st.2,
                        _ => 500 + st.2,
                    });
                }
                out
            }),
        ),
        4 => (
            format!("type {st_ty} =\n    | Stopped\n    | Buffering\n    | Playing\n    | Paused"),
            format!(
                "fn {tr_fn}(evs: list[str]) to list[int] {{\n    let mut cur: {st_ty} = Stopped\n    let mut log: list[int] = []\n    for ev in evs {{\n        cur = match cur {{\n            Stopped => if ev == \"load\" {{ Buffering }} else {{ Stopped }}\n            Buffering => if ev == \"ready\" {{ Playing }} else if ev == \"stop\" {{ Stopped }} else {{ Buffering }}\n            Playing => if ev == \"pause\" {{ Paused }} else if ev == \"stop\" {{ Stopped }} else {{ Playing }}\n            Paused => if ev == \"play\" {{ Playing }} else if ev == \"stop\" {{ Stopped }} else {{ Paused }}\n        }}\n        let code: int = match cur {{\n            Stopped => 0\n            Buffering => 10\n            Playing => 20\n            Paused => 30\n        }}\n        log = log.push(code)\n    }}\n    return log\n}}"
            ),
            Box::new(|evs| {
                let (mut st, mut out) = (0i64, Vec::new());
                for &e in evs {
                    st = match st {
                        0 => {
                            if e == "load" {
                                1
                            } else {
                                0
                            }
                        }
                        1 => {
                            if e == "ready" {
                                2
                            } else if e == "stop" {
                                0
                            } else {
                                1
                            }
                        }
                        2 => {
                            if e == "pause" {
                                3
                            } else if e == "stop" {
                                0
                            } else {
                                2
                            }
                        }
                        _ => {
                            if e == "play" {
                                2
                            } else if e == "stop" {
                                0
                            } else {
                                3
                            }
                        }
                    };
                    out.push(st * 10);
                }
                out
            }),
        ),
        5 => (
            format!(
                "type {st_ty} =\n    | Outside\n    | Quoted(len: int)\n    | Escaping(len: int)"
            ),
            format!(
                "fn {tr_fn}(evs: list[str]) to list[int] {{\n    let mut cur: {st_ty} = Outside\n    let mut log: list[int] = []\n    for ch in evs {{\n        cur = match cur {{\n            Outside => if ch == \"q\" {{ Quoted(0) }} else {{ Outside }}\n            Quoted(n) => if ch == \"b\" {{ Escaping(n) }} else if ch == \"q\" {{ Outside }} else {{ Quoted(n + 1) }}\n            Escaping(n) => Quoted(n + 1)\n        }}\n        let code: int = match cur {{\n            Outside => 1\n            Quoted(n) => 20 + n\n            Escaping(n) => 80 + n\n        }}\n        log = log.push(code)\n    }}\n    return log\n}}"
            ),
            Box::new(|evs| {
                let (mut st, mut out) = ((0i64, 0i64), Vec::new());
                for &e in evs {
                    st = match st.0 {
                        0 => {
                            if e == "q" {
                                (1, 0)
                            } else {
                                (0, 0)
                            }
                        }
                        1 => {
                            if e == "b" {
                                (2, st.1)
                            } else if e == "q" {
                                (0, 0)
                            } else {
                                (1, st.1 + 1)
                            }
                        }
                        _ => (1, st.1 + 1),
                    };
                    out.push(match st.0 {
                        0 => 1,
                        1 => 20 + st.1,
                        _ => 80 + st.1,
                    });
                }
                out
            }),
        ),
        6 => (
            format!("type {st_ty} =\n    | ColdCache\n    | WarmKey(key: str)"),
            format!(
                "fn {tr_fn}(evs: list[str]) to list[int] {{\n    let mut cur: {st_ty} = ColdCache\n    let mut log: list[int] = []\n    for ev in evs {{\n        cur = match cur {{\n            ColdCache => if ev == \"cancel\" {{ ColdCache }} else {{ WarmKey(ev) }}\n            WarmKey(k) => if ev == \"cancel\" {{ ColdCache }} else if ev == k {{ WarmKey(k) }} else {{ WarmKey(ev) }}\n        }}\n        let code: int = match cur {{\n            ColdCache => 0\n            WarmKey(k) => k.len() + 10\n        }}\n        log = log.push(code)\n    }}\n    return log\n}}"
            ),
            Box::new(|evs| {
                let mut out = Vec::with_capacity(evs.len());
                for &e in evs {
                    let k = if e == "cancel" { None } else { Some(e) };
                    out.push(k.map_or(0, |s| s.len() as i64 + 10));
                }
                out
            }),
        ),
        7 => (
            format!(
                "type {st_ty} =\n    | EmptySlot\n    | Filling(items: list[str])\n    | Sealed(total: int)"
            ),
            format!(
                "fn {tr_fn}(evs: list[str]) to list[int] {{\n    let mut cur: {st_ty} = EmptySlot\n    let mut log: list[int] = []\n    for ev in evs {{\n        cur = match cur {{\n            EmptySlot => Filling([ev])\n            Filling(xs) => if ev == \"stop\" {{ Sealed(xs.len()) }} else if xs.len() >= 4 {{ Sealed(xs.len()) }} else {{ Filling(xs.push(ev)) }}\n            Sealed(n) => if ev == \"reset\" {{ EmptySlot }} else {{ Sealed(n) }}\n        }}\n        let code: int = match cur {{\n            EmptySlot => 0\n            Filling(xs) => xs.len()\n            Sealed(n) => 50 + n\n        }}\n        log = log.push(code)\n    }}\n    return log\n}}"
            ),
            Box::new(|evs| {
                let (mut st, mut out) = ((0i64, 0i64), Vec::new());
                for &e in evs {
                    st = match st.0 {
                        0 => (1, 1),
                        1 => {
                            if e == "stop" || st.1 >= 4 {
                                (2, st.1)
                            } else {
                                (1, st.1 + 1)
                            }
                        }
                        _ => {
                            if e == "reset" {
                                (0, 0)
                            } else {
                                st
                            }
                        }
                    };
                    out.push(match st.0 {
                        0 => 0,
                        1 => st.1,
                        _ => 50 + st.1,
                    });
                }
                out
            }),
        ),
        8 => (
            format!(
                "type {st_ty} =\n    | Disarmed\n    | Armed\n    | Triggered\n    | Silenced\n    | Faulted"
            ),
            format!(
                "fn {tr_fn}(evs: list[str]) to list[int] {{\n    let mut cur: {st_ty} = Disarmed\n    let mut log: list[int] = []\n    for ev in evs {{\n        cur = match cur {{\n            Disarmed => if ev == \"ok\" {{ Armed }} else {{ Disarmed }}\n            Armed => if ev == \"fail\" {{ Triggered }} else if ev == \"cancel\" {{ Disarmed }} else {{ Armed }}\n            Triggered => if ev == \"probe\" {{ Silenced }} else if ev == \"bad\" {{ Faulted }} else {{ Triggered }}\n            Silenced => if ev == \"reset\" {{ Disarmed }} else {{ Silenced }}\n            Faulted => Faulted\n        }}\n        let code: int = match cur {{\n            Disarmed => 1\n            Armed => 2\n            Triggered => 3\n            Silenced => 4\n            Faulted => 9\n        }}\n        log = log.push(code)\n    }}\n    return log\n}}"
            ),
            Box::new(|evs| {
                let (mut s, mut out) = (1i64, Vec::new());
                for &e in evs {
                    s = match s {
                        1 => {
                            if e == "ok" {
                                2
                            } else {
                                1
                            }
                        }
                        2 => {
                            if e == "fail" {
                                3
                            } else if e == "cancel" {
                                1
                            } else {
                                2
                            }
                        }
                        3 => {
                            if e == "probe" {
                                4
                            } else if e == "bad" {
                                9
                            } else {
                                3
                            }
                        }
                        4 => {
                            if e == "reset" {
                                1
                            } else {
                                4
                            }
                        }
                        _ => 9,
                    };
                    out.push(s);
                }
                out
            }),
        ),
        9 => (
            format!(
                "type {st_ty} =\n    | StageA\n    | StageB(bonus: int, active: bool)\n    | StageC"
            ),
            format!(
                "fn {tr_fn}(evs: list[str]) to list[int] {{\n    let mut cur: {st_ty} = StageA\n    let mut log: list[int] = []\n    for ev in evs {{\n        cur = match cur {{\n            StageA => if ev == \"q\" {{ StageB(5, true) }} else if ev == \"d\" {{ StageB(0, false) }} else {{ StageA }}\n            StageB(b, act) => if ev == \"buy\" {{ StageC }} else if act {{ StageB(b + 1, true) }} else {{ StageB(1, true) }}\n            StageC => if ev == \"reset\" {{ StageA }} else {{ StageC }}\n        }}\n        let code: int = match cur {{\n            StageA => 0\n            StageB(b, act) => if act {{ 10 + b }} else {{ 10 }}\n            StageC => 77\n        }}\n        log = log.push(code)\n    }}\n    return log\n}}"
            ),
            Box::new(|evs| {
                let (mut st, mut opt, mut out) = (0i64, None::<i64>, Vec::new());
                for &e in evs {
                    match st {
                        0 => {
                            if e == "q" {
                                st = 1;
                                opt = Some(5);
                            } else if e == "d" {
                                st = 1;
                                opt = None;
                            }
                        }
                        1 => {
                            if e == "buy" {
                                st = 2;
                            } else {
                                opt = Some(opt.map_or(1, |v| v + 1));
                            }
                        }
                        _ => {
                            if e == "reset" {
                                st = 0;
                                opt = None;
                            }
                        }
                    }
                    out.push(match st {
                        0 => 0,
                        1 => 10 + opt.unwrap_or(0),
                        _ => 77,
                    });
                }
                out
            }),
        ),
        _ => (
            format!("type {st_ty} =\n    | WindowOpen(rem: int)\n    | Throttling(wait: int)"),
            format!(
                "fn {tr_fn}(evs: list[str]) to list[int] {{\n    let mut cur: {st_ty} = WindowOpen(2)\n    let mut log: list[int] = []\n    for ev in evs {{\n        cur = match cur {{\n            WindowOpen(r) => if ev == \"ok\" {{ WindowOpen(r + 1) }} else if r <= 1 {{ Throttling(2) }} else {{ WindowOpen(r - 1) }}\n            Throttling(w) => if w <= 1 {{ WindowOpen(2) }} else {{ Throttling(w - 1) }}\n        }}\n        let code: int = match cur {{\n            WindowOpen(r) => r\n            Throttling(w) => -w\n        }}\n        log = log.push(code)\n    }}\n    return log\n}}"
            ),
            Box::new(|evs| {
                let (mut open, mut val, mut out) = (true, 2i64, Vec::new());
                for &e in evs {
                    if open {
                        if e == "ok" {
                            val += 1;
                        } else if val <= 1 {
                            open = false;
                            val = 2;
                        } else {
                            val -= 1;
                        }
                    } else if val <= 1 {
                        open = true;
                        val = 2;
                    } else {
                        val -= 1;
                    }
                    out.push(if open { val } else { -val });
                }
                out
            }),
        ),
    }
}
