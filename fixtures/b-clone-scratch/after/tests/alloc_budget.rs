//! Deterministic allocation budget gate.
//!
//! A counting global allocator records heap allocations and reallocations while
//! `failing_paths` runs. Counts are exact and repeatable across runs and
//! machines, so this gate never depends on wall-clock timing.

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};

use perf_b_request_filter::Request;

static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static REALLOCS: AtomicUsize = AtomicUsize::new(0);

struct CountingAllocator;

// SAFETY: every method forwards to `System` with the same arguments and only
// updates atomic counters, so the `GlobalAlloc` contract is upheld by `System`.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        REALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(ptr, layout, new_size)
    }
}

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

const REQUESTS: usize = 1000;
/// One owned `String` per reported path plus a few for growing the output `Vec`.
const BUDGET: usize = 256;

#[test]
fn failing_paths_stays_within_allocation_budget() {
    let requests: Vec<Request> = (0..REQUESTS)
        .map(|i| Request {
            method: if i % 10 == 0 { "OPTIONS" } else { "GET" }.to_string(),
            path: format!("/api/v1/resource/{i}"),
            status: if i % 4 == 0 { 503 } else { 200 },
        })
        .collect();
    let expected = requests
        .iter()
        .filter(|r| r.status >= 500 && r.method != "OPTIONS")
        .count();

    ALLOCS.store(0, Ordering::Relaxed);
    REALLOCS.store(0, Ordering::Relaxed);
    let out = black_box(perf_b_request_filter::failing_paths(black_box(&requests)));
    let allocs = ALLOCS.load(Ordering::Relaxed);
    let reallocs = REALLOCS.load(Ordering::Relaxed);
    let total = allocs + reallocs;

    assert_eq!(
        out.len(),
        expected,
        "output must contain every failing path"
    );
    assert!(
        total <= BUDGET,
        "allocation budget exceeded: failing_paths performed {total} heap allocations ({allocs} allocations + {reallocs} reallocations) for {REQUESTS} requests; budget is {BUDGET}"
    );
}
