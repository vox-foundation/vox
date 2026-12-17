//! Milestone v9.9 expanded curated Rust 2024 task bank (`328` net-new tasks -> `568` total with v9.8 bank).

mod collections_graph;
mod fsm_algorithms;
mod ownership_numeric;
mod parsing_bits;
mod rust2024_hard;

use super::bank::CuratedRustTask;

/// Return all 328 net-new standalone Rust 2024 tasks added in Milestone v9.9.
pub fn v99_rust_2024_tasks() -> Vec<CuratedRustTask> {
    let mut all = Vec::with_capacity(340);
    all.extend(ownership_numeric::tasks());
    all.extend(collections_graph::tasks());
    all.extend(parsing_bits::tasks());
    all.extend(fsm_algorithms::tasks());
    all.extend(rust2024_hard::tasks());
    all
}
