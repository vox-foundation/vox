//! Milestone v9.9 expanded curated Rust 2024 task bank (`264` net-new tasks -> `504` total with v9.8 bank).

mod collections_graph;
mod fsm_algorithms;
mod ownership_numeric;
mod parsing_bits;

use super::bank::CuratedRustTask;

/// Return all 264 net-new standalone Rust 2024 tasks added in Milestone v9.9.
pub fn v99_rust_2024_tasks() -> Vec<CuratedRustTask> {
    let mut all = Vec::with_capacity(280);
    all.extend(ownership_numeric::tasks());
    all.extend(collections_graph::tasks());
    all.extend(parsing_bits::tasks());
    all.extend(fsm_algorithms::tasks());
    all
}
