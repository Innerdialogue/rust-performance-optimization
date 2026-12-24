//! Deterministic work budget gate.
//!
//! `Sku` counts every equality and ordering comparison, so the amount of
//! lookup work is an exact, repeatable number on every run and machine. This
//! gate never depends on wall-clock timing.

use std::hint::black_box;

use perf_c_missing_skus::{comparisons, missing_skus, reset_comparisons, Sku};

const STOCKED: u32 = 2000;
const REQUESTED: u32 = 2000;
/// Well above `O((N + M) log M)` work and far below the quadratic baseline.
const BUDGET: usize = 150_000;

#[test]
fn missing_skus_stays_within_comparison_budget() {
    let stocked: Vec<Sku> = (0..STOCKED).map(|i| Sku(i * 2)).collect();
    let requested: Vec<Sku> = (0..REQUESTED).map(|i| Sku(i * 3)).collect();

    reset_comparisons();
    let out = black_box(missing_skus(black_box(&requested), black_box(&stocked)));
    let work = comparisons();

    let expected = requested
        .iter()
        .filter(|s| s.0 % 2 != 0 || s.0 >= STOCKED * 2)
        .count();
    assert_eq!(out.len(), expected, "output must contain every missing SKU");
    assert!(
        work <= BUDGET,
        "comparison budget exceeded: missing_skus performed {work} key comparisons for {REQUESTED} requested and {STOCKED} stocked SKUs; budget is {BUDGET}"
    );
}
