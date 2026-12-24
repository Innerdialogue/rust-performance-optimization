//! Finds requested SKUs that are not in stock.

use std::sync::atomic::{AtomicUsize, Ordering};

static COMPARISONS: AtomicUsize = AtomicUsize::new(0);

/// Resets the deterministic comparison counter to zero.
pub fn reset_comparisons() {
    COMPARISONS.store(0, Ordering::Relaxed);
}

/// Returns how many `Sku` comparisons happened since the last reset.
pub fn comparisons() -> usize {
    COMPARISONS.load(Ordering::Relaxed)
}

/// A stock-keeping-unit key that counts every equality and ordering comparison.
///
/// The counter makes the amount of lookup work measurable without timing.
#[derive(Debug, Clone, Copy)]
pub struct Sku(pub u32);

impl PartialEq for Sku {
    fn eq(&self, other: &Self) -> bool {
        COMPARISONS.fetch_add(1, Ordering::Relaxed);
        self.0 == other.0
    }
}

impl Eq for Sku {}

impl PartialOrd for Sku {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Sku {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        COMPARISONS.fetch_add(1, Ordering::Relaxed);
        self.0.cmp(&other.0)
    }
}

use std::collections::BTreeSet;

/// Returns the SKUs that appear in `requested` but not in `stocked`.
///
/// The result keeps the order of `requested`, and a SKU requested several
/// times is reported at most once.
pub fn missing_skus(requested: &[Sku], stocked: &[Sku]) -> Vec<Sku> {
    // Sort a copy of `stocked` once, then answer each membership test with a
    // binary search. A `BTreeSet` makes the duplicate check logarithmic too.
    let mut sorted_stock = stocked.to_vec();
    sorted_stock.sort_unstable();
    sorted_stock.dedup();
    let mut reported = BTreeSet::new();
    let mut missing = Vec::new();
    for sku in requested {
        if sorted_stock.binary_search(sku).is_err() && reported.insert(*sku) {
            missing.push(*sku);
        }
    }
    missing
}
