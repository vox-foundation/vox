//! Milestone v9.9 Rust 2024 bank part 4: finite state machines, combinatorics, dynamic programming & algorithms (66 tasks).

use crate::corpus::rust_v98_exec::bank::CuratedRustTask;

macro_rules! task {
    ($id:expr, $fam:expr, $prompt:expr, $sig:expr, $code:expr, $tests:expr) => {
        CuratedRustTask {
            id: $id,
            family: $fam,
            prompt: $prompt,
            signature: $sig,
            impl_code: $code,
            test_code: $tests,
        }
    };
}

pub fn tasks() -> Vec<CuratedRustTask> {
    let mut v = Vec::with_capacity(70);
    v.extend_from_slice(STATE_MACHINES);
    v.extend_from_slice(DP_AND_COMBINATORICS);
    v
}

const STATE_MACHINES: &[CuratedRustTask] = &[
    task!(
        "rv99_199_circuit_breaker_fsm",
        "state_machine",
        "Define `CircuitState { Closed(u32), Open(u64), HalfOpen }` and `CircuitEvent { Ok, Err, Tick(u64) }` (with `#[derive(Debug, Clone, Copy, PartialEq, Eq)]`) and `pub fn step_circuit(state: CircuitState, ev: CircuitEvent, fail_thresh: u32, open_ttl: u64) -> CircuitState`. Rules: `Closed(k)+Ok->Closed(0)`, `Closed(k)+Err->if k+1>=fail_thresh { Open(open_ttl) } else { Closed(k+1) }`, `Open(r)+Tick(dt)->if dt>=r { HalfOpen } else { Open(r-dt) }`, `HalfOpen+Ok->Closed(0)`, `HalfOpen+Err->Open(open_ttl)`; all else keep state.",
        "pub fn step_circuit(state: CircuitState, ev: CircuitEvent, fail_thresh: u32, open_ttl: u64) -> CircuitState",
        r#"#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircuitState {
    Closed(u32),
    Open(u64),
    HalfOpen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircuitEvent {
    Ok,
    Err,
    Tick(u64),
}

pub fn step_circuit(state: CircuitState, ev: CircuitEvent, fail_thresh: u32, open_ttl: u64) -> CircuitState {
    match (state, ev) {
        (CircuitState::Closed(_), CircuitEvent::Ok) => CircuitState::Closed(0),
        (CircuitState::Closed(k), CircuitEvent::Err) => {
            if k + 1 >= fail_thresh.max(1) {
                CircuitState::Open(open_ttl)
            } else {
                CircuitState::Closed(k + 1)
            }
        }
        (CircuitState::Open(rem), CircuitEvent::Tick(dt)) => {
            if dt >= rem { CircuitState::HalfOpen } else { CircuitState::Open(rem - dt) }
        }
        (CircuitState::HalfOpen, CircuitEvent::Ok) => CircuitState::Closed(0),
        (CircuitState::HalfOpen, CircuitEvent::Err) => CircuitState::Open(open_ttl),
        _ => state,
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let s = step_circuit(CircuitState::Closed(1), CircuitEvent::Err, 2, 10); assert_eq!(s, CircuitState::Open(10)); let s = step_circuit(s, CircuitEvent::Tick(10), 2, 10); assert_eq!(s, CircuitState::HalfOpen); assert_eq!(step_circuit(s, CircuitEvent::Ok, 2, 10), CircuitState::Closed(0)); } }"#
    ),
    task!(
        "rv99_200_traffic_light_cycle",
        "state_machine",
        "Define `Signal { Green, Yellow, Red }` and `pub fn advance_signal(cur: Signal, steps: usize) -> Signal` cycling `Green -> Yellow -> Red -> Green`.",
        "pub fn advance_signal(cur: Signal, steps: usize) -> Signal",
        r#"#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    Green,
    Yellow,
    Red,
}

pub fn advance_signal(cur: Signal, steps: usize) -> Signal {
    let idx = match cur {
        Signal::Green => 0,
        Signal::Yellow => 1,
        Signal::Red => 2,
    };
    match (idx + (steps % 3)) % 3 {
        0 => Signal::Green,
        1 => Signal::Yellow,
        _ => Signal::Red,
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(advance_signal(Signal::Green, 4), Signal::Yellow); } }"#
    ),
    task!(
        "rv99_201_elevator_requests_sim",
        "state_machine",
        "Given starting `floor` and target `requests`, move sequentially from request to request summing total traveled distance `abs_diff`.",
        "pub fn total_elevator_distance(start: i64, requests: &[i64]) -> u64",
        r#"pub fn total_elevator_distance(start: i64, requests: &[i64]) -> u64 {
    let mut cur = start;
    let mut total = 0u64;
    for &next in requests {
        total = total.saturating_add(cur.abs_diff(next));
        cur = next;
    }
    total
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(total_elevator_distance(0, &[5, 2, 8]), 5 + 3 + 6); } }"#
    ),
    task!(
        "rv99_202_robot_grid_walks",
        "state_machine",
        "Define `Dir { N, E, S, W }` and `Cmd { Forward(i64), Left, Right }`, simulate starting at `(0, 0, Dir::N)` and return final `(x, y)` (`E` = `+x`, `N` = `+y`).",
        "pub fn simulate_rover(cmds: &[Cmd]) -> (i64, i64)",
        r#"#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir { N, E, S, W }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmd { Forward(i64), Left, Right }

pub fn simulate_rover(cmds: &[Cmd]) -> (i64, i64) {
    let (mut x, mut y) = (0i64, 0i64);
    let mut d = Dir::N;
    for &c in cmds {
        match c {
            Cmd::Left => d = match d { Dir::N => Dir::W, Dir::W => Dir::S, Dir::S => Dir::E, Dir::E => Dir::N },
            Cmd::Right => d = match d { Dir::N => Dir::E, Dir::E => Dir::S, Dir::S => Dir::W, Dir::W => Dir::N },
            Cmd::Forward(k) => match d {
                Dir::N => y += k,
                Dir::S => y -= k,
                Dir::E => x += k,
                Dir::W => x -= k,
            },
        }
    }
    (x, y)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(simulate_rover(&[Cmd::Forward(2), Cmd::Right, Cmd::Forward(3)]), (3, 2)); } }"#
    ),
    task!(
        "rv99_203_vending_change_greedy",
        "state_machine",
        "Compute greedy coin counts over denominations `[25, 10, 5, 1]` cents to make `cents: u32`, returning `(quarters, dimes, nickels, pennies)`.",
        "pub fn make_us_change(mut cents: u32) -> (u32, u32, u32, u32)",
        r#"pub fn make_us_change(mut cents: u32) -> (u32, u32, u32, u32) {
    let q = cents / 25; cents %= 25;
    let d = cents / 10; cents %= 10;
    let n = cents / 5; cents %= 5;
    (q, d, n, cents)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(make_us_change(68), (2, 1, 1, 3)); } }"#
    ),
    task!(
        "rv99_204_stack_undo_redo_editor",
        "state_machine",
        "Define `EditOp { Append(&'static str), Undo, Redo }` (Wait: use owned `Append(String)` so arbitrary Strings work!) and `pub fn run_undo_editor(ops: &[EditOp]) -> String` where `Append(s)` appends `s` to buffer and clears redo stack.",
        "pub fn run_undo_editor(ops: &[EditOp]) -> String",
        r#"#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditOp {
    Append(String),
    Undo,
    Redo,
}

pub fn run_undo_editor(ops: &[EditOp]) -> String {
    let mut history: Vec<String> = vec![String::new()];
    let mut redo: Vec<String> = Vec::new();
    for op in ops {
        match op {
            EditOp::Append(s) => {
                let mut next = history.last().cloned().unwrap_or_default();
                next.push_str(s);
                history.push(next);
                redo.clear();
            }
            EditOp::Undo => {
                if history.len() > 1 {
                    if let Some(popped) = history.pop() {
                        redo.push(popped);
                    }
                }
            }
            EditOp::Redo => {
                if let Some(restored) = redo.pop() {
                    history.push(restored);
                }
            }
        }
    }
    history.pop().unwrap_or_default()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let ops = [EditOp::Append("a".into()), EditOp::Append("b".into()), EditOp::Undo, EditOp::Redo, EditOp::Undo, EditOp::Append("c".into()), EditOp::Redo]; assert_eq!(run_undo_editor(&ops), "ac"); } }"#
    ),
    task!(
        "rv99_205_rate_limiter_leaky_bucket",
        "state_machine",
        "Simulate a leaky bucket (`capacity`, `drain_per_sec`) starting empty (`level = 0`, `last_ts = 0`): for each `(ts, amount)` in `events`, drain `(ts.saturating_sub(last_ts)) * drain_per_sec` first (advance `last_ts = last_ts.max(ts)`), then accept (`true`, `level += amount`) iff `level + amount <= capacity`.",
        "pub fn simulate_leaky_bucket(capacity: u64, drain_per_sec: u64, events: &[(u64, u64)]) -> Vec<bool>",
        r#"pub fn simulate_leaky_bucket(capacity: u64, drain_per_sec: u64, events: &[(u64, u64)]) -> Vec<bool> {
    let mut level = 0u64;
    let mut last_ts = 0u64;
    let mut out = Vec::with_capacity(events.len());
    for &(ts, amount) in events {
        if ts > last_ts {
            let drained = (ts - last_ts).saturating_mul(drain_per_sec);
            level = level.saturating_sub(drained);
            last_ts = ts;
        }
        if level.checked_add(amount).is_some_and(|n| n <= capacity) {
            level += amount;
            out.push(true);
        } else {
            out.push(false);
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(simulate_leaky_bucket(10, 3, &[(0, 8), (0, 3), (2, 7)]), vec![true, false, true]); } }"#
    ),
    task!(
        "rv99_206_order_status_transitions",
        "state_machine",
        "Define `OrderStatus { Created, Paid, Shipped, Delivered, Cancelled }` and `OrderEvt { Pay, Ship, Deliver, Cancel }` and `pub fn apply_order_events(events: &[OrderEvt]) -> Result<OrderStatus, usize>` (`Created+Pay->Paid`, `Paid+Ship->Shipped`, `Shipped+Deliver->Delivered`, `(Created|Paid)+Cancel->Cancelled`, returning `Err(idx)` on first invalid event).",
        "pub fn apply_order_events(events: &[OrderEvt]) -> Result<OrderStatus, usize>",
        r#"#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderStatus { Created, Paid, Shipped, Delivered, Cancelled }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderEvt { Pay, Ship, Deliver, Cancel }

pub fn apply_order_events(events: &[OrderEvt]) -> Result<OrderStatus, usize> {
    let mut st = OrderStatus::Created;
    for (idx, &ev) in events.iter().enumerate() {
        st = match (st, ev) {
            (OrderStatus::Created, OrderEvt::Pay) => OrderStatus::Paid,
            (OrderStatus::Paid, OrderEvt::Ship) => OrderStatus::Shipped,
            (OrderStatus::Shipped, OrderEvt::Deliver) => OrderStatus::Delivered,
            (OrderStatus::Created | OrderStatus::Paid, OrderEvt::Cancel) => OrderStatus::Cancelled,
            _ => return Err(idx),
        };
    }
    Ok(st)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(apply_order_events(&[OrderEvt::Pay, OrderEvt::Ship, OrderEvt::Deliver]), Ok(OrderStatus::Delivered)); assert_eq!(apply_order_events(&[OrderEvt::Ship]), Err(0)); } }"#
    ),
    task!(
        "rv99_207_fixed_window_quota",
        "state_machine",
        "Count how many timestamps `(ts, cost)` pass fixed-window rate limit `(limit, window_sec)` where window index is `ts / window_sec` (monotonically advancing window resets usage; `vec![false; ...]` if `window_sec == 0`).",
        "pub fn simulate_fixed_window_quota(limit: u64, window_sec: u64, reqs: &[(u64, u64)]) -> Vec<bool>",
        r#"pub fn simulate_fixed_window_quota(limit: u64, window_sec: u64, reqs: &[(u64, u64)]) -> Vec<bool> {
    if window_sec == 0 {
        return vec![false; reqs.len()];
    }
    let mut cur_win: Option<u64> = None;
    let mut used = 0u64;
    let mut out = Vec::with_capacity(reqs.len());
    for &(ts, cost) in reqs {
        let win = ts / window_sec;
        if cur_win != Some(win) {
            cur_win = Some(win);
            used = 0;
        }
        if used.checked_add(cost).is_some_and(|u| u <= limit) {
            used += cost;
            out.push(true);
        } else {
            out.push(false);
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(simulate_fixed_window_quota(5, 10, &[(1, 3), (9, 3), (10, 5)]), vec![true, false, true]); } }"#
    ),
    task!(
        "rv99_208_lease_lock_table",
        "state_machine",
        "Define `LockCmd { Acquire(u32, u64, u64), Release(u32, u64) }` (`(resource, owner, expires_at)` / `(resource, owner)`). Return a `bool` per command: `Acquire` succeeds at time `expires_at > now`? Simplify: use explicit `(now, cmd)` slice `(u64, LockCmd)` where `Acquire(res, owner, ttl)` succeeds iff `res` is unowned or expired (`exp <= now`) or already owned by `owner` (updating expiry to `now + ttl`); `Release(res, owner)` succeeds iff currently active and owned by `owner`.",
        "pub fn run_lease_locks(cmds: &[(u64, LockCmd)]) -> Vec<bool>",
        r#"use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockCmd {
    Acquire(u32, u64, u64),
    Release(u32, u64),
}

pub fn run_lease_locks(cmds: &[(u64, LockCmd)]) -> Vec<bool> {
    let mut locks: HashMap<u32, (u64, u64)> = HashMap::new();
    let mut out = Vec::with_capacity(cmds.len());
    for &(now, cmd) in cmds {
        match cmd {
            LockCmd::Acquire(res, owner, ttl) => {
                let can = match locks.get(&res) {
                    None => true,
                    Some(&(cur_owner, exp)) => exp <= now || cur_owner == owner,
                };
                if can && ttl > 0 {
                    locks.insert(res, (owner, now.saturating_add(ttl)));
                    out.push(true);
                } else {
                    out.push(false);
                }
            }
            LockCmd::Release(res, owner) => {
                let ok = locks.get(&res).is_some_and(|&(o, exp)| o == owner && exp > now);
                if ok {
                    locks.remove(&res);
                }
                out.push(ok);
            }
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let c = [(0, LockCmd::Acquire(1, 10, 5)), (3, LockCmd::Acquire(1, 20, 5)), (5, LockCmd::Acquire(1, 20, 5)), (6, LockCmd::Release(1, 20))]; assert_eq!(run_lease_locks(&c), vec![true, false, true, true]); } }"#
    ),
    task!(
        "rv99_209_min_heap_scheduler_ticks",
        "state_machine",
        "Simulate `n` CPU ticks (`0..ticks`) given ready tasks `(ready_at, duration)` processed single-core non-preemptively in order of arrival (FIFO tie-break earlier `ready_at` then index): return completion times aligned with `tasks`.",
        "pub fn fifo_completion_times(tasks: &[(u64, u64)]) -> Vec<u64>",
        r#"pub fn fifo_completion_times(tasks: &[(u64, u64)]) -> Vec<u64> {
    let mut indexed: Vec<(u64, usize, u64)> = tasks.iter().enumerate().map(|(i, &(r, d))| (r, i, d)).collect();
    indexed.sort_unstable();
    let mut out = vec![0u64; tasks.len()];
    let mut cur_t = 0u64;
    for (ready, idx, dur) in indexed {
        cur_t = cur_t.max(ready).saturating_add(dur);
        out[idx] = cur_t;
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(fifo_completion_times(&[(5, 3), (1, 2), (2, 1)]), vec![8, 3, 4]); } }"#
    ),
    task!(
        "rv99_210_semaphore_balance_check",
        "state_machine",
        "Given `max_permits` and signed permit deltas (`+k` release / `-k` acquire? No: pass `ops: &[i64]` where `+k` acquires `k` permits and `-k` releases `k` permits starting at `0` in use), return `true` iff permits in use always stays in `0..=max_permits`.",
        "pub fn validate_permit_trace(max_permits: i64, ops: &[i64]) -> bool",
        r#"pub fn validate_permit_trace(max_permits: i64, ops: &[i64]) -> bool {
    if max_permits < 0 {
        return false;
    }
    let mut in_use = 0i64;
    for &d in ops {
        let Some(next) = in_use.checked_add(d) else { return false; };
        if next < 0 || next > max_permits {
            return false;
        }
        in_use = next;
    }
    true
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!(validate_permit_trace(3, &[2, 1, -3, 1])); assert!(!validate_permit_trace(3, &[4])); assert!(!validate_permit_trace(3, &[-1])); } }"#
    ),
    task!(
        "rv99_211_hsm_door_pin_lock",
        "state_machine",
        "Track `(locked, failed_attempts)` for a keypad (`secret_pin`, `max_failures`, initial `locked=true`, `failed_attempts=0`): wrong pin increments `failed_attempts`; once `failed_attempts >= max_failures`, further guesses stay `locked=true` even with right pin; valid pin before lockout unlocks (`false`). Return `Vec<bool>` of final `locked` state per attempt.",
        "pub fn simulate_pin_keypad(secret: &str, max_failures: usize, attempts: &[&str]) -> Vec<bool>",
        r#"pub fn simulate_pin_keypad(secret: &str, max_failures: usize, attempts: &[&str]) -> Vec<bool> {
    let mut locked = true;
    let mut fails = 0usize;
    let mut out = Vec::with_capacity(attempts.len());
    for &pin in attempts {
        if fails < max_failures {
            if pin == secret {
                locked = false;
                fails = 0;
            } else {
                locked = true;
                fails += 1;
            }
        }
        out.push(locked);
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(simulate_pin_keypad("1234", 2, &["0000", "1234", "9999", "9999", "1234"]), vec![true, false, true, true, true]); } }"#
    ),
    task!(
        "rv99_212_batch_flush_buffer",
        "state_machine",
        "Simulate batching incoming `&[i32]` items: accumulate until `batch.len() == cap`, emitting a flushed batch; flush any non-empty remainder at the end (`vec![]` if `cap == 0`).",
        "pub fn collect_fixed_batches(items: &[i32], cap: usize) -> Vec<Vec<i32>>",
        r#"pub fn collect_fixed_batches(items: &[i32], cap: usize) -> Vec<Vec<i32>> {
    if cap == 0 {
        return Vec::new();
    }
    items.chunks(cap).map(|c| c.to_vec()).collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(collect_fixed_batches(&[1, 2, 3, 4, 5], 2), vec![vec![1, 2], vec![3, 4], vec![5]]); assert!(collect_fixed_batches(&[1], 0).is_empty()); } }"#
    ),
    task!(
        "rv99_213_tcp_like_seq_reorder",
        "state_machine",
        "Simulate in-order byte delivery given `(seq, chunk)` packets starting at `next_seq = 0`: buffer out-of-order packets (`seq > next_seq`), ignore duplicates/already-delivered (`seq < next_seq`), and return concatenated contiguous bytes delivered starting from `0`.",
        "pub fn reassemble_in_order(packets: &[(usize, &[u8])]) -> Vec<u8>",
        r#"use std::collections::BTreeMap;

pub fn reassemble_in_order(packets: &[(usize, &[u8])]) -> Vec<u8> {
    let mut buf: BTreeMap<usize, &[u8]> = BTreeMap::new();
    for &(seq, data) in packets {
        if !data.is_empty() {
            buf.entry(seq).or_insert(data);
        }
    }
    let mut out = Vec::new();
    let mut next_seq = 0usize;
    while let Some((&seq, &data)) = buf.first_key_value() {
        if seq > next_seq {
            break;
        }
        buf.pop_first();
        let end = seq + data.len();
        if end > next_seq {
            let skip = next_seq - seq;
            out.extend_from_slice(&data[skip..]);
            next_seq = end;
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(reassemble_in_order(&[(2, b"cd"), (0, b"ab"), (10, b"z")]), b"abcd"); } }"#
    ),
    task!(
        "rv99_214_bank_ledger_transfer",
        "state_machine",
        "Execute `(from_id, to_id, amount)` transfers on starting `balances` slice (`Vec<u64>`), skipping any transfer where indices are out of range, `from == to`, or `balances[from] < amount`; return final balances.",
        "pub fn execute_transfers(initial: &[u64], txs: &[(usize, usize, u64)]) -> Vec<u64>",
        r#"pub fn execute_transfers(initial: &[u64], txs: &[(usize, usize, u64)]) -> Vec<u64> {
    let mut bal = initial.to_vec();
    for &(from, to, amt) in txs {
        if from < bal.len() && to < bal.len() && from != to && bal[from] >= amt {
            if let Some(new_to) = bal[to].checked_add(amt) {
                bal[from] -= amt;
                bal[to] = new_to;
            }
        }
    }
    bal
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(execute_transfers(&[100, 20], &[(0, 1, 30), (1, 0, 100), (9, 0, 5)]), vec![70, 50]); } }"#
    ),
];

const DP_AND_COMBINATORICS: &[CuratedRustTask] = &[
    task!(
        "rv99_215_climbing_stairs_k_ways",
        "dynamic_programming",
        "Count ways modulo `1_000_000_007` to reach step `n` taking steps of size `1..=k` (`0` ways if `k == 0 && n > 0`, `1` way if `n == 0`).",
        "pub fn count_stair_ways_mod(n: usize, k: usize) -> u64",
        r#"pub fn count_stair_ways_mod(n: usize, k: usize) -> u64 {
    const MOD: u64 = 1_000_000_007;
    if n == 0 {
        return 1;
    }
    if k == 0 {
        return 0;
    }
    let mut dp = vec![0u64; n + 1];
    dp[0] = 1;
    let mut win = 1u64;
    for i in 1..=n {
        dp[i] = win;
        win = (win + dp[i]) % MOD;
        if i >= k {
            win = (win + MOD - dp[i - k]) % MOD;
        }
    }
    dp[n]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_stair_ways_mod(4, 2), 5); assert_eq!(count_stair_ways_mod(3, 3), 4); assert_eq!(count_stair_ways_mod(3, 0), 0); } }"#
    ),
    task!(
        "rv99_216_edit_distance_weighted_ops",
        "dynamic_programming",
        "Compute minimum byte-level cost to transform `a` into `b` given `(insert_cost, delete_cost, replace_cost)` (all `u64`).",
        "pub fn weighted_edit_cost(a: &[u8], b: &[u8], ins: u64, del: u64, rep: u64) -> u64",
        r#"pub fn weighted_edit_cost(a: &[u8], b: &[u8], ins: u64, del: u64, rep: u64) -> u64 {
    let mut prev: Vec<u64> = (0..=b.len()).map(|j| (j as u64) * ins).collect();
    let mut curr = vec![0u64; b.len() + 1];
    for (i, &ca) in a.iter().enumerate() {
        curr[0] = ((i + 1) as u64) * del;
        for (j, &cb) in b.iter().enumerate() {
            let sub = if ca == cb { prev[j] } else { prev[j] + rep };
            curr[j + 1] = (prev[j + 1] + del).min(curr[j] + ins).min(sub);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b.len()]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(weighted_edit_cost(b"ab", b"ac", 1, 1, 5), 2); assert_eq!(weighted_edit_cost(b"ab", b"ac", 2, 2, 1), 1); } }"#
    ),
    task!(
        "rv99_217_unique_grid_paths_obstacles",
        "dynamic_programming",
        "Count distinct down/right paths from `(0, 0)` to `(rows-1, cols-1)` in a grid where `1` marks an obstacle and `0` is passable, modulo `1_000_000_007` (`0` if empty or blocked).",
        "pub fn grid_paths_with_blocks(grid: &[Vec<u8>]) -> u64",
        r#"pub fn grid_paths_with_blocks(grid: &[Vec<u8>]) -> u64 {
    const MOD: u64 = 1_000_000_007;
    if grid.is_empty() || grid[0].is_empty() {
        return 0;
    }
    let cols = grid[0].len();
    if grid.iter().any(|r| r.len() != cols) || grid[0][0] != 0 {
        return 0;
    }
    let mut dp = vec![0u64; cols];
    dp[0] = 1;
    for row in grid {
        for c in 0..cols {
            if row[c] != 0 {
                dp[c] = 0;
            } else if c > 0 {
                dp[c] = (dp[c] + dp[c - 1]) % MOD;
            }
        }
    }
    dp[cols - 1]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(grid_paths_with_blocks(&[vec![0, 0, 0], vec![0, 1, 0], vec![0, 0, 0]]), 2); } }"#
    ),
    task!(
        "rv99_218_house_robber_circular",
        "dynamic_programming",
        "Maximum non-adjacent sum in a circular slice `nums` (index `0` and `nums.len()-1` cannot both be chosen when `len >= 2`).",
        "pub fn max_circular_non_adjacent(nums: &[u64]) -> u64",
        r#"pub fn max_circular_non_adjacent(nums: &[u64]) -> u64 {
    let linear = |s: &[u64]| -> u64 {
        let (mut prev2, mut prev1) = (0u64, 0u64);
        for &v in s {
            let next = prev1.max(prev2 + v);
            prev2 = prev1;
            prev1 = next;
        }
        prev1
    };
    match nums.len() {
        0 => 0,
        1 => nums[0],
        n => linear(&nums[..n - 1]).max(linear(&nums[1..])),
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(max_circular_non_adjacent(&[2, 3, 2]), 3); assert_eq!(max_circular_non_adjacent(&[1, 2, 3, 1]), 4); assert_eq!(max_circular_non_adjacent(&[9]), 9); } }"#
    ),
    task!(
        "rv99_219_longest_common_subarray_len",
        "dynamic_programming",
        "Return the length of the longest contiguous subarray appearing in both `a` and `b`.",
        "pub fn longest_common_contiguous_len(a: &[i32], b: &[i32]) -> usize",
        r#"pub fn longest_common_contiguous_len(a: &[i32], b: &[i32]) -> usize {
    let mut dp = vec![0usize; b.len() + 1];
    let mut best = 0usize;
    for &x in a {
        for j in (0..b.len()).rev() {
            if x == b[j] {
                dp[j + 1] = dp[j] + 1;
                best = best.max(dp[j + 1]);
            } else {
                dp[j + 1] = 0;
            }
        }
    }
    best
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(longest_common_contiguous_len(&[1, 2, 3, 2, 1], &[3, 2, 1, 4, 7]), 3); } }"#
    ),
    task!(
        "rv99_220_max_stock_profit_k_one",
        "dynamic_programming",
        "Compute maximum profit from at most TWO buy-sell transactions on `prices` (cannot hold two positions simultaneously).",
        "pub fn max_profit_two_trades(prices: &[i64]) -> i64",
        r#"pub fn max_profit_two_trades(prices: &[i64]) -> i64 {
    let (mut buy1, mut sell1) = (i64::MIN / 4, 0i64);
    let (mut buy2, mut sell2) = (i64::MIN / 4, 0i64);
    for &p in prices {
        buy1 = buy1.max(-p);
        sell1 = sell1.max(buy1 + p);
        buy2 = buy2.max(sell1 - p);
        sell2 = sell2.max(buy2 + p);
    }
    sell2
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(max_profit_two_trades(&[3, 3, 5, 0, 0, 3, 1, 4]), 6); assert_eq!(max_profit_two_trades(&[7, 6, 4, 3]), 0); } }"#
    ),
    task!(
        "rv99_221_count_subsets_exact_sum",
        "dynamic_programming",
        "Count subsets of `nums` (all positive) summing to `target`, modulo `1_000_000_007` (`1` for `target == 0` when all positive).",
        "pub fn count_subset_sum_mod(nums: &[usize], target: usize) -> u64",
        r#"pub fn count_subset_sum_mod(nums: &[usize], target: usize) -> u64 {
    const MOD: u64 = 1_000_000_007;
    let mut dp = vec![0u64; target + 1];
    dp[0] = 1;
    for &x in nums {
        if x > target {
            continue;
        }
        for s in (x..=target).rev() {
            dp[s] = (dp[s] + dp[s - x]) % MOD;
        }
    }
    dp[target]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_subset_sum_mod(&[1, 2, 3, 3], 6), 3); } }"#
    ),
    task!(
        "rv99_222_longest_palindromic_subseq",
        "dynamic_programming",
        "Return the length of the longest palindromic subsequence (`char`-level, non-contiguous allowed) in `s`.",
        "pub fn longest_palindrome_subseq(s: &str) -> usize",
        r#"pub fn longest_palindrome_subseq(s: &str) -> usize {
    let cs: Vec<char> = s.chars().collect();
    let n = cs.len();
    if n == 0 {
        return 0;
    }
    let mut dp = vec![0usize; n];
    for i in (0..n).rev() {
        dp[i] = 1;
        let mut prev_diag = 0usize;
        for j in (i + 1)..n {
            let saved = dp[j];
            if cs[i] == cs[j] {
                dp[j] = prev_diag + 2;
            } else {
                dp[j] = dp[j].max(dp[j - 1]);
            }
            prev_diag = saved;
        }
    }
    dp[n - 1]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(longest_palindrome_subseq("bbbab"), 4); assert_eq!(longest_palindrome_subseq(""), 0); } }"#
    ),
    task!(
        "rv99_223_pascals_row_checked",
        "combinatorics_num",
        "Return row `row` (`0`-indexed) of Pascal's triangle using checked `u64` arithmetic, or `None` if any binomial coefficient overflows `u64`.",
        "pub fn pascal_row_checked(row: usize) -> Option<Vec<u64>>",
        r#"pub fn pascal_row_checked(row: usize) -> Option<Vec<u64>> {
    let mut cur = vec![1u64; row + 1];
    for r in 2..=row {
        for j in (1..r).rev() {
            cur[j] = cur[j].checked_add(cur[j - 1])?;
        }
    }
    Some(cur)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(pascal_row_checked(4), Some(vec![1, 4, 6, 4, 1])); assert_eq!(pascal_row_checked(0), Some(vec![1])); } }"#
    ),
    task!(
        "rv99_224_catalan_number_mod",
        "combinatorics_num",
        "Compute the `n`-th Catalan number modulo `1_000_000_007` (`C_0 = 1, C_1 = 1, C_2 = 2, C_3 = 5, ...`).",
        "pub fn catalan_mod(n: usize) -> u64",
        r#"pub fn catalan_mod(n: usize) -> u64 {
    const MOD: u64 = 1_000_000_007;
    let mut dp = vec![0u64; n + 1];
    dp[0] = 1;
    for k in 1..=n {
        let mut acc = 0u64;
        for i in 0..k {
            acc = (acc + dp[i] * dp[k - 1 - i]) % MOD;
        }
        dp[k] = acc;
    }
    dp[n]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(catalan_mod(4), 14); assert_eq!(catalan_mod(0), 1); } }"#
    ),
    task!(
        "rv99_225_derangements_mod",
        "combinatorics_num",
        "Count derangements `!n` (permutations with no fixed points) modulo `1_000_000_007` (`!0 = 1, !1 = 0, !2 = 1, !3 = 2`).",
        "pub fn derangements_mod(n: usize) -> u64",
        r#"pub fn derangements_mod(n: usize) -> u64 {
    const MOD: u64 = 1_000_000_007;
    if n == 0 { return 1; }
    if n == 1 { return 0; }
    let (mut d0, mut d1) = (1u64, 0u64);
    for i in 2..=n {
        let next = ((i as u64 - 1) * ((d0 + d1) % MOD)) % MOD;
        d0 = d1;
        d1 = next;
    }
    d1
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(derangements_mod(4), 9); assert_eq!(derangements_mod(1), 0); } }"#
    ),
    task!(
        "rv99_226_partition_equal_subset",
        "dynamic_programming",
        "Return `true` iff non-negative integers `nums` can be partitioned into two subsets with equal sum.",
        "pub fn can_partition_equal_halves(nums: &[usize]) -> bool",
        r#"pub fn can_partition_equal_halves(nums: &[usize]) -> bool {
    let Some(total) = nums.iter().try_fold(0usize, |a, &x| a.checked_add(x)) else {
        return false;
    };
    if total % 2 != 0 {
        return false;
    }
    let target = total / 2;
    let mut dp = vec![false; target + 1];
    dp[0] = true;
    for &x in nums {
        if x > target { continue; }
        for s in (x..=target).rev() {
            if dp[s - x] {
                dp[s] = true;
            }
        }
    }
    dp[target]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!(can_partition_equal_halves(&[1, 5, 11, 5])); assert!(!can_partition_equal_halves(&[1, 2, 3, 5])); } }"#
    ),
    task!(
        "rv99_227_min_jump_game",
        "dynamic_programming",
        "Given `jumps[i]` = max jump length from `i`, return `Some(min_jumps)` to reach index `jumps.len() - 1` from `0`, or `None` if unreachable (`Some(0)` if `len <= 1`).",
        "pub fn min_jumps_to_end(jumps: &[usize]) -> Option<usize>",
        r#"pub fn min_jumps_to_end(jumps: &[usize]) -> Option<usize> {
    if jumps.len() <= 1 {
        return Some(0);
    }
    let (mut steps, mut cur_end, mut farthest) = (0usize, 0usize, 0usize);
    for i in 0..(jumps.len() - 1) {
        farthest = farthest.max(i.saturating_add(jumps[i]));
        if i == cur_end {
            if farthest <= i {
                return None;
            }
            steps += 1;
            cur_end = farthest;
            if cur_end >= jumps.len() - 1 {
                return Some(steps);
            }
        }
    }
    (cur_end >= jumps.len() - 1).then_some(steps)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(min_jumps_to_end(&[2, 3, 1, 1, 4]), Some(2)); assert_eq!(min_jumps_to_end(&[3, 2, 1, 0, 4]), None); } }"#
    ),
    task!(
        "rv99_228_max_rectangle_binary_matrix",
        "dynamic_programming",
        "Find the area of the largest all-`1`s axis-aligned rectangle in a binary matrix `grid` (`0` if empty).",
        "pub fn max_ones_rectangle(grid: &[Vec<u8>]) -> usize",
        r#"pub fn max_ones_rectangle(grid: &[Vec<u8>]) -> usize {
    if grid.is_empty() || grid[0].is_empty() {
        return 0;
    }
    let cols = grid[0].len();
    let mut h = vec![0usize; cols];
    let mut best = 0usize;
    for row in grid {
        if row.len() != cols { return 0; }
        for (c, &v) in row.iter().enumerate() {
            h[c] = if v == 1 { h[c] + 1 } else { 0 };
        }
        let mut st: Vec<usize> = Vec::new();
        for i in 0..=cols {
            let cur_h = if i == cols { 0 } else { h[i] };
            while let Some(&top) = st.last() {
                if h[top] <= cur_h { break; }
                st.pop();
                let width = match st.last() {
                    Some(&prev) => i - prev - 1,
                    None => i,
                };
                best = best.max(h[top] * width);
            }
            st.push(i);
        }
    }
    best
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let g = vec![vec![1, 0, 1, 0, 0], vec![1, 0, 1, 1, 1], vec![1, 1, 1, 1, 1], vec![1, 0, 0, 1, 0]]; assert_eq!(max_ones_rectangle(&g), 6); } }"#
    ),
    task!(
        "rv99_229_k_combinations_lex",
        "combinatorics_num",
        "Generate all `k`-element combinations of `0..n` in lexicographical order (`vec![vec![]]` when `k == 0`).",
        "pub fn combinations_range(n: usize, k: usize) -> Vec<Vec<usize>>",
        r#"pub fn combinations_range(n: usize, k: usize) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    let mut cur = Vec::with_capacity(k);
    fn dfs(start: usize, n: usize, k: usize, cur: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if cur.len() == k {
            out.push(cur.clone());
            return;
        }
        let need = k - cur.len();
        if n < start + need { return; }
        for i in start..=(n - need) {
            cur.push(i);
            dfs(i + 1, n, k, cur, out);
            cur.pop();
        }
    }
    dfs(0, n, k, &mut cur, &mut out);
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(combinations_range(4, 2), vec![vec![0, 1], vec![0, 2], vec![0, 3], vec![1, 2], vec![1, 3], vec![2, 3]]); } }"#
    ),
    task!(
        "rv99_230_next_greater_circular",
        "dynamic_programming",
        "For each index in circular array `nums`, find the next strictly greater element moving clockwise around the circle (`None` if none exists).",
        "pub fn next_greater_circular(nums: &[i32]) -> Vec<Option<i32>>",
        r#"pub fn next_greater_circular(nums: &[i32]) -> Vec<Option<i32>> {
    let n = nums.len();
    let mut out = vec![None; n];
    let mut st: Vec<usize> = Vec::new();
    for i in 0..(2 * n) {
        let idx = i % n;
        while let Some(&top) = st.last() {
            if nums[top] < nums[idx] {
                out[top] = Some(nums[idx]);
                st.pop();
            } else {
                break;
            }
        }
        if i < n {
            st.push(idx);
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(next_greater_circular(&[1, 2, 1]), vec![Some(2), None, Some(2)]); } }"#
    ),
    task!(
        "rv99_231_longest_mountain_len",
        "dynamic_programming",
        "Return the length of the longest mountain subarray (`len >= 3`, strictly increasing to a peak then strictly decreasing), or `0` if none exists.",
        "pub fn longest_mountain(nums: &[i32]) -> usize",
        r#"pub fn longest_mountain(nums: &[i32]) -> usize {
    let n = nums.len();
    if n < 3 {
        return 0;
    }
    let (mut up, mut down) = (vec![0usize; n], vec![0usize; n]);
    for i in 1..n {
        if nums[i] > nums[i - 1] {
            up[i] = up[i - 1] + 1;
        }
    }
    for i in (0..(n - 1)).rev() {
        if nums[i] > nums[i + 1] {
            down[i] = down[i + 1] + 1;
        }
    }
    (0..n)
        .filter(|&i| up[i] > 0 && down[i] > 0)
        .map(|i| up[i] + down[i] + 1)
        .max()
        .unwrap_or(0)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(longest_mountain(&[2, 1, 4, 7, 3, 2, 5]), 5); assert_eq!(longest_mountain(&[2, 2, 2]), 0); } }"#
    ),
    task!(
        "rv99_232_trap_rain_water",
        "dynamic_programming",
        "Compute total trapped rainwater units over non-negative bar heights `&[u64]`.",
        "pub fn trapped_water_units(heights: &[u64]) -> u64",
        r#"pub fn trapped_water_units(heights: &[u64]) -> u64 {
    if heights.len() < 3 {
        return 0;
    }
    let (mut l, mut r) = (0usize, heights.len() - 1);
    let (mut l_max, mut r_max, mut water) = (0u64, 0u64, 0u64);
    while l < r {
        if heights[l] <= heights[r] {
            l_max = l_max.max(heights[l]);
            water += l_max - heights[l];
            l += 1;
        } else {
            r_max = r_max.max(heights[r]);
            water += r_max - heights[r];
            r -= 1;
        }
    }
    water
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(trapped_water_units(&[0, 1, 0, 2, 1, 0, 1, 3, 2, 1, 2, 1]), 6); } }"#
    ),
    task!(
        "rv99_233_max_product_subarray",
        "dynamic_programming",
        "Return `Some(max_product)` of a non-empty contiguous subarray in `nums` (`None` if `nums` is empty).",
        "pub fn max_contiguous_product(nums: &[i64]) -> Option<i64>",
        r#"pub fn max_contiguous_product(nums: &[i64]) -> Option<i64> {
    let &first = nums.first()?;
    let (mut max_here, mut min_here, mut best) = (first, first, first);
    for &x in &nums[1..] {
        let candidates = [x, max_here * x, min_here * x];
        max_here = *candidates.iter().max().unwrap();
        min_here = *candidates.iter().min().unwrap();
        best = best.max(max_here);
    }
    Some(best)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(max_contiguous_product(&[2, 3, -2, 4, -1]), Some(48)); assert_eq!(max_contiguous_product(&[]), None); } }"#
    ),
    task!(
        "rv99_234_k_th_row_pascal_parity",
        "combinatorics_num",
        "Return `true` iff binomial coefficient `C(n, k)` is odd (Lucas theorem: `(k & !n) == 0` when `k <= n`).",
        "pub fn binomial_is_odd(n: u64, k: u64) -> bool",
        r#"pub fn binomial_is_odd(n: u64, k: u64) -> bool {
    k <= n && (k & !n) == 0
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!(binomial_is_odd(5, 1)); assert!(!binomial_is_odd(5, 2)); } }"#
    ),
    task!(
        "rv99_235_totient_euler_u64",
        "combinatorics_num",
        "Compute Euler's totient function `phi(n)` for `n >= 1` (`0` for `n == 0`).",
        "pub fn euler_totient(mut n: u64) -> u64",
        r#"pub fn euler_totient(mut n: u64) -> u64 {
    if n == 0 {
        return 0;
    }
    let mut res = n;
    let mut p = 2u64;
    while p <= n / p {
        if n % p == 0 {
            while n % p == 0 {
                n /= p;
            }
            res -= res / p;
        }
        p += 1;
    }
    if n > 1 {
        res -= res / n;
    }
    res
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(euler_totient(1), 1); assert_eq!(euler_totient(9), 6); assert_eq!(euler_totient(12), 4); } }"#
    ),
    task!(
        "rv99_236_matrix_spiral_generate",
        "dynamic_programming",
        "Generate an `n x n` square matrix filled clockwise from outside in with `1..=(n*n)` (`vec![]` if `n == 0`).",
        "pub fn generate_spiral_square(n: usize) -> Vec<Vec<usize>>",
        r#"pub fn generate_spiral_square(n: usize) -> Vec<Vec<usize>> {
    if n == 0 {
        return Vec::new();
    }
    let mut mat = vec![vec![0usize; n]; n];
    let (mut top, mut bot) = (0isize, n as isize - 1);
    let (mut left, mut right) = (0isize, n as isize - 1);
    let mut v = 1usize;
    while top <= bot && left <= right {
        for c in left..=right { mat[top as usize][c as usize] = v; v += 1; }
        top += 1;
        for r in top..=bot { mat[r as usize][right as usize] = v; v += 1; }
        right -= 1;
        if top <= bot {
            for c in (left..=right).rev() { mat[bot as usize][c as usize] = v; v += 1; }
            bot -= 1;
        }
        if left <= right {
            for r in (top..=bot).rev() { mat[r as usize][left as usize] = v; v += 1; }
            left += 1;
        }
    }
    mat
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(generate_spiral_square(3), vec![vec![1, 2, 3], vec![8, 9, 4], vec![7, 6, 5]]); } }"#
    ),
    task!(
        "rv99_237_merge_intervals_min_arrows",
        "intervals",
        "Given closed intervals `(a, b)` (normalizing `a > b`), return the minimum number of vertical points needed so every interval contains at least one point.",
        "pub fn min_points_stab_intervals(intervals: &[(i64, i64)]) -> usize",
        r#"pub fn min_points_stab_intervals(intervals: &[(i64, i64)]) -> usize {
    if intervals.is_empty() {
        return 0;
    }
    let mut norm: Vec<(i64, i64)> = intervals.iter().map(|&(a, b)| if a <= b { (a, b) } else { (b, a) }).collect();
    norm.sort_by_key(|&(_, e)| e);
    let mut count = 1usize;
    let mut cur = norm[0].1;
    for (s, e) in norm.into_iter().skip(1) {
        if s > cur {
            count += 1;
            cur = e;
        }
    }
    count
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(min_points_stab_intervals(&[(1, 3), (2, 5), (6, 8)]), 2); } }"#
    ),
    task!(
        "rv99_238_lis_strict_count_max",
        "dynamic_programming",
        "Return the length of the longest strictly increasing subsequence in `nums` in `O(n log n)` time (`0` if empty).",
        "pub fn lis_patience_len(nums: &[i64]) -> usize",
        r#"pub fn lis_patience_len(nums: &[i64]) -> usize {
    let mut tails: Vec<i64> = Vec::new();
    for &x in nums {
        let pos = tails.partition_point(|&t| t < x);
        if pos == tails.len() {
            tails.push(x);
        } else {
            tails[pos] = x;
        }
    }
    tails.len()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(lis_patience_len(&[10, 9, 2, 5, 3, 7, 101, 18]), 4); } }"#
    ),
    task!(
        "rv99_239_decode_ways_digits",
        "dynamic_programming",
        "Count ways modulo `1_000_000_007` to decode an ASCII digit string using `1 -> A .. 26 -> Z` (`0` if empty or invalid like leading `'0'`).",
        "pub fn count_alpha_decodings(digits: &str) -> u64",
        r#"pub fn count_alpha_decodings(digits: &str) -> u64 {
    const MOD: u64 = 1_000_000_007;
    let b = digits.as_bytes();
    if b.is_empty() || !b.iter().all(|c| c.is_ascii_digit()) {
        return 0;
    }
    let mut prev2 = 1u64;
    let mut prev1 = if b[0] == b'0' { 0u64 } else { 1u64 };
    for i in 1..b.len() {
        let mut cur = 0u64;
        if b[i] != b'0' {
            cur = (cur + prev1) % MOD;
        }
        let two = (b[i - 1] - b'0') * 10 + (b[i] - b'0');
        if (10..=26).contains(&two) {
            cur = (cur + prev2) % MOD;
        }
        prev2 = prev1;
        prev1 = cur;
    }
    prev1
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_alpha_decodings("226"), 3); assert_eq!(count_alpha_decodings("06"), 0); } }"#
    ),
    task!(
        "rv99_240_partition_k_subsets_sum_bounds",
        "dynamic_programming",
        "Compute the minimum possible largest subarray sum when splitting positive `&[u64]` into at most `k` contiguous non-empty subarrays (`None` if `k == 0 || k > nums.len()`).",
        "pub fn split_array_min_max_sum(nums: &[u64], k: usize) -> Option<u64>",
        r#"pub fn split_array_min_max_sum(nums: &[u64], k: usize) -> Option<u64> {
    if k == 0 || nums.is_empty() || k > nums.len() {
        return None;
    }
    let mut lo = *nums.iter().max().unwrap();
    let mut hi: u64 = nums.iter().copied().fold(0u64, |a, x| a.saturating_add(x));
    let can_split = |cap: u64| -> bool {
        let (mut parts, mut cur) = (1usize, 0u64);
        for &x in nums {
            if cur + x > cap {
                parts += 1;
                cur = x;
            } else {
                cur += x;
            }
        }
        parts <= k
    };
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if can_split(mid) {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    Some(lo)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(split_array_min_max_sum(&[7, 2, 5, 10, 8], 2), Some(18)); assert_eq!(split_array_min_max_sum(&[1], 2), None); } }"#
    ),
    task!(
        "rv99_241_fast_pow_mod_u128",
        "combinatorics_num",
        "Compute `(base^exp) % modulus` safely for `u64` inputs without intermediate overflow (`None` if `modulus == 0`).",
        "pub fn safe_mod_exp(base: u64, mut exp: u64, modulus: u64) -> Option<u64>",
        r#"pub fn safe_mod_exp(base: u64, mut exp: u64, modulus: u64) -> Option<u64> {
    if modulus == 0 {
        return None;
    }
    let m = u128::from(modulus);
    let mut b = u128::from(base) % m;
    let mut res = 1u128 % m;
    while exp > 0 {
        if (exp & 1) == 1 {
            res = (res * b) % m;
        }
        b = (b * b) % m;
        exp >>= 1;
    }
    Some(res as u64)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(safe_mod_exp(2, 10, 1000), Some(24)); assert_eq!(safe_mod_exp(5, 0, 1), Some(0)); assert_eq!(safe_mod_exp(2, 3, 0), None); } }"#
    ),
    task!(
        "rv99_242_permutations_count_multiset",
        "combinatorics_num",
        "Compute the multinomial number of distinct permutations of `items` (`T: Ord`) using checked `u64` arithmetic (`None` on overflow).",
        "pub fn count_distinct_permutations<T: Ord>(items: &[T]) -> Option<u64>",
        r#"use std::collections::BTreeMap;

pub fn count_distinct_permutations<T: Ord>(items: &[T]) -> Option<u64> {
    let mut counts: BTreeMap<&T, usize> = BTreeMap::new();
    for x in items {
        *counts.entry(x).or_insert(0) += 1;
    }
    let mut ans = 1u128;
    let mut step = 1u128;
    for &c in counts.values() {
        for j in 1..=c {
            ans = ans.checked_mul(step)? / (j as u128);
            step += 1;
        }
    }
    u64::try_from(ans).ok()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_distinct_permutations(&['a', 'a', 'b']), Some(3)); assert_eq!(count_distinct_permutations::<i32>(&[]), Some(1)); } }"#
    ),
    task!(
        "rv99_243_max_contiguous_sum_k",
        "dynamic_programming",
        "Compute the maximum average of any contiguous subarray of length `k` across `nums` (`None` if `k == 0 || k > nums.len()`).",
        "pub fn max_window_average(nums: &[i64], k: usize) -> Option<f64>",
        r#"pub fn max_window_average(nums: &[i64], k: usize) -> Option<f64> {
    if k == 0 || k > nums.len() {
        return None;
    }
    let mut sum: i128 = nums[..k].iter().map(|&x| i128::from(x)).sum();
    let mut best = sum;
    for i in k..nums.len() {
        sum += i128::from(nums[i]) - i128::from(nums[i - k]);
        if sum > best {
            best = sum;
        }
    }
    Some((best as f64) / (k as f64))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(max_window_average(&[1, 12, -5, -6, 50, 3], 4), Some(12.75)); } }"#
    ),
    task!(
        "rv99_244_coin_ways_unlimited",
        "dynamic_programming",
        "Count combinations (order-independent) of `coins` summing to `amount` modulo `1_000_000_007` (ignoring `0`-value coins).",
        "pub fn count_change_combos_mod(coins: &[usize], amount: usize) -> u64",
        r#"pub fn count_change_combos_mod(coins: &[usize], amount: usize) -> u64 {
    const MOD: u64 = 1_000_000_007;
    let mut dp = vec![0u64; amount + 1];
    dp[0] = 1;
    for &c in coins {
        if c == 0 || c > amount {
            continue;
        }
        for s in c..=amount {
            dp[s] = (dp[s] + dp[s - c]) % MOD;
        }
    }
    dp[amount]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_change_combos_mod(&[1, 2, 5], 5), 4); } }"#
    ),
    task!(
        "rv99_245_binary_search_peak",
        "dynamic_programming",
        "Return an index `i` of any strict local peak in `nums` (`(i == 0 || nums[i] > nums[i-1]) && (i+1 == len || nums[i] > nums[i+1])`, `None` if empty).",
        "pub fn find_peak_index(nums: &[i64]) -> Option<usize>",
        r#"pub fn find_peak_index(nums: &[i64]) -> Option<usize> {
    if nums.is_empty() {
        return None;
    }
    let (mut lo, mut hi) = (0usize, nums.len() - 1);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if nums[mid] < nums[mid + 1] {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    Some(lo)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let a = [1, 2, 3, 1]; assert_eq!(find_peak_index(&a), Some(2)); assert_eq!(find_peak_index(&[]), None); } }"#
    ),
    task!(
        "rv99_246_min_path_triangle_dp",
        "dynamic_programming",
        "Given a triangle `&[Vec<i64>]` (`triangle[r].len() == r + 1`), return the minimum top-to-bottom path sum moving from `(r, c)` to `(r+1, c)` or `(r+1, c+1)` (`None` if empty).",
        "pub fn min_triangle_sum(triangle: &[Vec<i64>]) -> Option<i64>",
        r#"pub fn min_triangle_sum(triangle: &[Vec<i64>]) -> Option<i64> {
    let mut dp = triangle.last()?.clone();
    for row in triangle[..triangle.len() - 1].iter().rev() {
        if dp.len() != row.len() + 1 {
            return None;
        }
        for c in 0..row.len() {
            dp[c] = row[c] + dp[c].min(dp[c + 1]);
        }
        dp.pop();
    }
    dp.into_iter().next()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let t = vec![vec![2], vec![3, 4], vec![6, 5, 7], vec![4, 1, 8, 3]]; assert_eq!(min_triangle_sum(&t), Some(11)); } }"#
    ),
    task!(
        "rv99_247_word_ladder_steps_small",
        "graph_algos",
        "Return shortest word-ladder length (number of words in path including `begin` and `end`, differing by 1 `char` per step) over `word_list` (`None` if `end` missing/unreachable or lengths mismatch).",
        "pub fn shortest_word_ladder(begin: &str, end: &str, words: &[&str]) -> Option<usize>",
        r#"use std::collections::{HashSet, VecDeque};

pub fn shortest_word_ladder(begin: &str, end: &str, words: &[&str]) -> Option<usize> {
    if begin == end {
        return Some(1);
    }
    let b_chars: Vec<char> = begin.chars().collect();
    if b_chars.len() != end.chars().count() || !words.contains(&end) {
        return None;
    }
    let mut dict: HashSet<Vec<char>> = words
        .iter()
        .map(|w| w.chars().collect::<Vec<_>>())
        .filter(|c| c.len() == b_chars.len())
        .collect();
    let end_chars: Vec<char> = end.chars().collect();
    let mut q = VecDeque::new();
    q.push_back((b_chars, 1usize));
    while let Some((cur, steps)) = q.pop_front() {
        let mut next_keep = Vec::with_capacity(dict.len());
        let mut found = None;
        for cand in dict.drain() {
            let diff = cur.iter().zip(cand.iter()).filter(|(a, b)| a != b).count();
            if diff == 1 {
                if cand == end_chars {
                    found = Some(steps + 1);
                    break;
                }
                q.push_back((cand, steps + 1));
            } else {
                next_keep.push(cand);
            }
        }
        if let Some(ans) = found {
            return Some(ans);
        }
        dict.extend(next_keep);
    }
    None
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(shortest_word_ladder("hit", "cog", &["hot", "dot", "dog", "lot", "log", "cog"]), Some(5)); assert_eq!(shortest_word_ladder("hit", "cog", &["hot"]), None); } }"#
    ),
    task!(
        "rv99_248_majority_element_boyer_moore",
        "collections_order",
        "Find an element occurring strictly more than `items.len() / 2` times using `PartialEq`, returning `None` if no strict majority exists.",
        "pub fn boyer_moore_majority<T: PartialEq + Clone>(items: &[T]) -> Option<T>",
        r#"pub fn boyer_moore_majority<T: PartialEq + Clone>(items: &[T]) -> Option<T> {
    let mut cand: Option<&T> = None;
    let mut count = 0usize;
    for x in items {
        if count == 0 {
            cand = Some(x);
            count = 1;
        } else if cand == Some(x) {
            count += 1;
        } else {
            count -= 1;
        }
    }
    cand.filter(|c| items.iter().filter(|x| x == c).count() * 2 > items.len())
        .cloned()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(boyer_moore_majority(&[2, 2, 1, 1, 1, 2, 2]), Some(2)); assert_eq!(boyer_moore_majority(&[1, 2, 3]), None); } }"#
    ),
    task!(
        "rv99_249_matrix_search_sorted",
        "collections_order",
        "Search a matrix where each row is sorted ascending and row `i+1`'s first element > row `i`'s last element (`false` if empty or ragged).",
        "pub fn search_sorted_2d_matrix(mat: &[Vec<i64>], target: i64) -> bool",
        r#"pub fn search_sorted_2d_matrix(mat: &[Vec<i64>], target: i64) -> bool {
    let cols = mat.first().map_or(0, |r| r.len());
    if cols == 0 || mat.iter().any(|r| r.len() != cols) {
        return false;
    }
    let total = mat.len() * cols;
    let (mut lo, mut hi) = (0usize, total);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let v = mat[mid / cols][mid % cols];
        match v.cmp(&target) {
            std::cmp::Ordering::Equal => return true,
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
        }
    }
    false
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let m = vec![vec![1, 3, 5], vec![7, 9, 11]]; assert!(search_sorted_2d_matrix(&m, 9)); assert!(!search_sorted_2d_matrix(&m, 6)); } }"#
    ),
    task!(
        "rv99_250_max_sum_increasing_subseq",
        "dynamic_programming",
        "Compute the maximum sum of any strictly increasing subsequence of positive integers `nums` (`0` if empty).",
        "pub fn max_sum_increasing_subseq(nums: &[u64]) -> u64",
        r#"pub fn max_sum_increasing_subseq(nums: &[u64]) -> u64 {
    let mut dp = nums.to_vec();
    for i in 0..nums.len() {
        for j in 0..i {
            if nums[j] < nums[i] {
                dp[i] = dp[i].max(dp[j] + nums[i]);
            }
        }
    }
    dp.into_iter().max().unwrap_or(0)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(max_sum_increasing_subseq(&[1, 101, 2, 3, 100]), 106); } }"#
    ),
    task!(
        "rv99_251_count_submatrices_sum_k",
        "dynamic_programming",
        "Count contiguous subarrays of `nums` whose sum is strictly divisible by positive `k` (`0` if `k == 0`).",
        "pub fn count_subarrays_div_by_k(nums: &[i64], k: i64) -> usize",
        r#"use std::collections::HashMap;

pub fn count_subarrays_div_by_k(nums: &[i64], k: i64) -> usize {
    if k <= 0 {
        return 0;
    }
    let mut counts = HashMap::from([(0i64, 1usize)]);
    let mut prefix = 0i64;
    let mut ans = 0usize;
    for &x in nums {
        prefix = (prefix + x).rem_euclid(k);
        let entry = counts.entry(prefix).or_insert(0);
        ans += *entry;
        *entry += 1;
    }
    ans
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_subarrays_div_by_k(&[4, 5, 0, -2, -3, 1], 5), 7); } }"#
    ),
    task!(
        "rv99_252_gcd_extended_inv_mod",
        "combinatorics_num",
        "Compute the modular multiplicative inverse of `a` modulo `m` (`Some(x)` in `0..m` with `(a * x) % m == 1`), or `None` if `m <= 1` or `gcd(a, m) != 1`.",
        "pub fn mod_inverse_u64(a: u64, m: u64) -> Option<u64>",
        r#"pub fn mod_inverse_u64(a: u64, m: u64) -> Option<u64> {
    if m <= 1 {
        return None;
    }
    let (mut t, mut new_t) = (0i128, 1i128);
    let (mut r, mut new_r) = (i128::from(m), i128::from(a % m));
    while new_r != 0 {
        let q = r / new_r;
        (t, new_t) = (new_t, t - q * new_t);
        (r, new_r) = (new_r, r - q * new_r);
    }
    if r != 1 {
        return None;
    }
    Some(t.rem_euclid(i128::from(m)) as u64)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(mod_inverse_u64(3, 11), Some(4)); assert_eq!(mod_inverse_u64(6, 12), None); } }"#
    ),
    task!(
        "rv99_253_chinese_remainder_two",
        "combinatorics_num",
        "Solve two congruences `x == r1 (mod m1)` and `x == r2 (mod m2)` (`m1, m2 > 0`) returning `Some((rem, lcm))` if consistent and fitting in `u64`, else `None`.",
        "pub fn crt_pair_u64(r1: u64, m1: u64, r2: u64, m2: u64) -> Option<(u64, u64)>",
        r#"pub fn crt_pair_u64(r1: u64, m1: u64, r2: u64, m2: u64) -> Option<(u64, u64)> {
    if m1 == 0 || m2 == 0 {
        return None;
    }
    let (mut r, mut new_r) = (i128::from(m1), i128::from(m2));
    let (mut s, mut new_s) = (1i128, 0i128);
    while new_r != 0 {
        let q = r / new_r;
        (r, new_r) = (new_r, r - q * new_r);
        (s, new_s) = (new_s, s - q * new_s);
    }
    let g = r;
    let a1 = i128::from(r1 % m1);
    let a2 = i128::from(r2 % m2);
    let diff = a2 - a1;
    if diff % g != 0 {
        return None;
    }
    let lcm = i128::from(m1) / g * i128::from(m2);
    let m2_g = i128::from(m2) / g;
    let k = ((diff / g) * s).rem_euclid(m2_g);
    let x = (a1 + k * i128::from(m1)).rem_euclid(lcm);
    Some((u64::try_from(x).ok()?, u64::try_from(lcm).ok()?))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(crt_pair_u64(2, 3, 3, 5), Some((8, 15))); assert_eq!(crt_pair_u64(0, 2, 1, 4), None); } }"#
    ),
    task!(
        "rv99_254_is_subsequence_slices",
        "ownership_borrowing",
        "Return `true` iff `needle` appears as a non-contiguous subsequence inside `haystack`.",
        "pub fn is_slice_subsequence<T: PartialEq>(needle: &[T], haystack: &[T]) -> bool",
        r#"pub fn is_slice_subsequence<T: PartialEq>(needle: &[T], haystack: &[T]) -> bool {
    let mut i = 0usize;
    for item in haystack {
        if i == needle.len() {
            return true;
        }
        if *item == needle[i] {
            i += 1;
        }
    }
    i == needle.len()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!(is_slice_subsequence(&[1, 3, 5], &[1, 2, 3, 4, 5])); assert!(!is_slice_subsequence(&[3, 1], &[1, 2, 3])); } }"#
    ),
    task!(
        "rv99_255_topological_kahn_unique",
        "graph_algos",
        "Determine whether directed graph `0..n` has a UNIQUE topological ordering (`Some(order)` if unique, `None` if cyclic or multiple valid orders exist).",
        "pub fn unique_topological_order(n: usize, edges: &[(usize, usize)]) -> Option<Vec<usize>>",
        r#"use std::collections::{HashSet, VecDeque};

pub fn unique_topological_order(n: usize, edges: &[(usize, usize)]) -> Option<Vec<usize>> {
    let mut adj = vec![Vec::new(); n];
    let mut indeg = vec![0usize; n];
    let mut seen = HashSet::new();
    for &(u, v) in edges {
        if u < n && v < n && seen.insert((u, v)) {
            adj[u].push(v);
            indeg[v] += 1;
        }
    }
    let mut q = VecDeque::new();
    for (i, &d) in indeg.iter().enumerate() {
        if d == 0 {
            q.push_back(i);
        }
    }
    let mut order = Vec::with_capacity(n);
    while let Some(u) = q.pop_front() {
        if !q.is_empty() {
            return None;
        }
        order.push(u);
        for &v in &adj[u] {
            indeg[v] -= 1;
            if indeg[v] == 0 {
                q.push_back(v);
            }
        }
    }
    (order.len() == n).then_some(order)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(unique_topological_order(3, &[(0, 1), (1, 2)]), Some(vec![0, 1, 2])); assert_eq!(unique_topological_order(3, &[(0, 1)]), None); } }"#
    ),
    task!(
        "rv99_256_max_subarray_kadane_indices",
        "dynamic_programming",
        "Return `Some((sum, start_idx, end_idx))` (inclusive) of the contiguous non-empty subarray with maximum sum (`None` if empty).",
        "pub fn max_subarray_span(nums: &[i64]) -> Option<(i64, usize, usize)>",
        r#"pub fn max_subarray_span(nums: &[i64]) -> Option<(i64, usize, usize)> {
    let &first = nums.first()?;
    let (mut best_sum, mut best_l, mut best_r) = (first, 0usize, 0usize);
    let (mut cur_sum, mut cur_l) = (first, 0usize);
    for (i, &x) in nums.iter().enumerate().skip(1) {
        if cur_sum < 0 {
            cur_sum = x;
            cur_l = i;
        } else {
            cur_sum += x;
        }
        if cur_sum > best_sum {
            best_sum = cur_sum;
            best_l = cur_l;
            best_r = i;
        }
    }
    Some((best_sum, best_l, best_r))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(max_subarray_span(&[-2, 1, -3, 4, -1, 2, 1, -5, 4]), Some((6, 3, 6))); } }"#
    ),
    task!(
        "rv99_257_interval_overlap_pairs",
        "intervals",
        "Return `true` iff any two half-open intervals `[start, end)` (`start < end`) in `intervals` overlap each other.",
        "pub fn any_intervals_overlap(intervals: &[(i64, i64)]) -> bool",
        r#"pub fn any_intervals_overlap(intervals: &[(i64, i64)]) -> bool {
    let mut valid: Vec<(i64, i64)> = intervals.iter().copied().filter(|&(s, e)| s < e).collect();
    valid.sort_unstable();
    valid.windows(2).any(|w| w[1].0 < w[0].1)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!(!any_intervals_overlap(&[(1, 3), (3, 5), (5, 8)])); assert!(any_intervals_overlap(&[(1, 4), (3, 5)])); } }"#
    ),
    task!(
        "rv99_258_rotate_matrix_180_clone",
        "graph_algos",
        "Return a rectangular matrix rotated 180 degrees (`None` if ragged).",
        "pub fn rotate_matrix_180(mat: &[Vec<i32>]) -> Option<Vec<Vec<i32>>>",
        r#"pub fn rotate_matrix_180(mat: &[Vec<i32>]) -> Option<Vec<Vec<i32>>> {
    if mat.is_empty() {
        return Some(Vec::new());
    }
    let cols = mat[0].len();
    if mat.iter().any(|r| r.len() != cols) {
        return None;
    }
    Some(
        mat.iter()
            .rev()
            .map(|r| r.iter().rev().copied().collect())
            .collect(),
    )
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(rotate_matrix_180(&[vec![1, 2], vec![3, 4]]), Some(vec![vec![4, 3], vec![2, 1]])); } }"#
    ),
    task!(
        "rv99_259_sparse_matrix_transpose",
        "collections_order",
        "Transpose sparse `(row, col, val)` entries sorted by `(col, row)`, summing duplicate coordinates.",
        "pub fn transpose_sparse_triples(entries: &[(usize, usize, i64)]) -> Vec<(usize, usize, i64)>",
        r#"use std::collections::BTreeMap;

pub fn transpose_sparse_triples(entries: &[(usize, usize, i64)]) -> Vec<(usize, usize, i64)> {
    let mut map: BTreeMap<(usize, usize), i64> = BTreeMap::new();
    for &(r, c, v) in entries {
        *map.entry((c, r)).or_insert(0) += v;
    }
    map.into_iter()
        .filter(|(_, v)| *v != 0)
        .map(|((r, c), v)| (r, c, v))
        .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(transpose_sparse_triples(&[(0, 2, 5), (0, 2, -5), (1, 0, 3)]), vec![(0, 1, 3)]); } }"#
    ),
    task!(
        "rv99_260_min_cost_stairs_dp",
        "dynamic_programming",
        "Given step entry costs `cost[i]`, starting before index 0 you may step from `-1` to `0` or `1`, then advance `+1` or `+2` each turn until reaching index `>= cost.len()`; return the minimum total cost.",
        "pub fn min_cost_climb_steps(cost: &[u64]) -> u64",
        r#"pub fn min_cost_climb_steps(cost: &[u64]) -> u64 {
    let (mut a, mut b) = (0u64, 0u64);
    for &c in cost {
        let next = c + a.min(b);
        a = b;
        b = next;
    }
    a.min(b)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(min_cost_climb_steps(&[10, 15, 20]), 15); assert_eq!(min_cost_climb_steps(&[1, 100, 1, 1, 1, 100, 1, 1, 100, 1]), 6); } }"#
    ),
    task!(
        "rv99_261_binary_search_first_ge",
        "collections_order",
        "Return the first index in ascending sorted slice `sorted` whose value is `>= target` (`sorted.len()` if all elements are `< target`).",
        "pub fn lower_bound_index<T: Ord>(sorted: &[T], target: &T) -> usize",
        r#"pub fn lower_bound_index<T: Ord>(sorted: &[T], target: &T) -> usize {
    sorted.partition_point(|x| x < target)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(lower_bound_index(&[10, 20, 20, 30], &20), 1); assert_eq!(lower_bound_index(&[10], &25), 1); } }"#
    ),
    task!(
        "rv99_262_matrix_diagonal_sums",
        "graph_algos",
        "Return the sum of primary and secondary diagonals of square matrix `mat` without double-counting the center cell on odd dimensions (`None` if non-square).",
        "pub fn square_diagonals_sum(mat: &[Vec<i64>]) -> Option<i64>",
        r#"pub fn square_diagonals_sum(mat: &[Vec<i64>]) -> Option<i64> {
    let n = mat.len();
    if mat.iter().any(|r| r.len() != n) {
        return None;
    }
    let mut sum = 0i64;
    for i in 0..n {
        sum += mat[i][i];
        let j = n - 1 - i;
        if j != i {
            sum += mat[i][j];
        }
    }
    Some(sum)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(square_diagonals_sum(&[vec![1, 2, 3], vec![4, 5, 6], vec![7, 8, 9]]), Some(25)); } }"#
    ),
    task!(
        "rv99_263_count_islands_8dir",
        "graph_algos",
        "Count 8-directionally connected components of `1`s in a ragged or rectangular binary matrix.",
        "pub fn count_8dir_islands(grid: &[Vec<u8>]) -> usize",
        r#"pub fn count_8dir_islands(grid: &[Vec<u8>]) -> usize {
    let rows = grid.len();
    let mut seen: Vec<Vec<bool>> = grid.iter().map(|r| vec![false; r.len()]).collect();
    let mut islands = 0usize;
    for r in 0..rows {
        for c in 0..grid[r].len() {
            if grid[r][c] == 1 && !seen[r][c] {
                islands += 1;
                seen[r][c] = true;
                let mut stack = vec![(r, c)];
                while let Some((cr, cc)) = stack.pop() {
                    for dr in [-1isize, 0, 1] {
                        for dc in [-1isize, 0, 1] {
                            let nr = cr as isize + dr;
                            let nc = cc as isize + dc;
                            if nr >= 0 && nc >= 0 && (nr as usize) < rows {
                                let (ur, uc) = (nr as usize, nc as usize);
                                if uc < grid[ur].len() && grid[ur][uc] == 1 && !seen[ur][uc] {
                                    seen[ur][uc] = true;
                                    stack.push((ur, uc));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    islands
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let g = vec![vec![1, 0, 0], vec![0, 1, 0], vec![0, 0, 1]]; assert_eq!(count_8dir_islands(&g), 1); } }"#
    ),
    task!(
        "rv99_264_min_operations_make_nondecreasing",
        "dynamic_programming",
        "Compute the minimum total increment sum needed to make `nums` monotonically non-decreasing by only incrementing elements.",
        "pub fn min_increments_nondecreasing(nums: &[i64]) -> u64",
        r#"pub fn min_increments_nondecreasing(nums: &[i64]) -> u64 {
    let Some(&first) = nums.first() else {
        return 0;
    };
    let mut floor = first;
    let mut cost = 0u64;
    for &x in &nums[1..] {
        if x < floor {
            cost += floor.abs_diff(x);
        } else {
            floor = x;
        }
    }
    cost
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(min_increments_nondecreasing(&[3, 2, 5, 1, 7]), 5); } }"#
    ),
];
