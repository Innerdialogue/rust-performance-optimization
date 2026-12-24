# Measurement in Rust: --release, Baselines, and Deterministic Metrics

## Always measure optimized code

| Command | Profile | Use for performance measurement? |
|---|---|---|
| `cargo build` / `cargo test` / `cargo check` | dev (unoptimized) | No. Debug code keeps overflow checks, skips inlining, and is often many times slower. |
| `cargo test --release` | release (optimized) | Yes, for correctness and deterministic budget tests. |
| `cargo build --release` | release | Yes, to produce a binary for profiling. |
| `cargo bench` | bench (inherits release) | Yes, for built-in benchmarks (nightly) or `criterion` (stable). |

Debug builds are still useful for correctness, but never quote debug timings or debug allocation behaviour as the performance baseline.

## Establish a baseline before editing

1. Confirm correctness tests exist and pass: `cargo test --release`.
2. Pick representative inputs: realistic sizes, realistic distributions (for example, how often lookups hit or miss).
3. Record: command, `rustc --version`, profile, input size, and the metric value.
4. Save the baseline output next to your notes so the after-measurement can be compared exactly.

## Deterministic work metrics (preferred for gates)

Deterministic metrics count work instead of time. They give the same number on every run, machine, and CI runner.

### Counting allocations with a global allocator

Put a counting allocator in an integration test (`tests/alloc_budget.rs`). It wraps `std::alloc::System` and increments atomics:

```rust
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static REALLOCS: AtomicUsize = AtomicUsize::new(0);

struct CountingAllocator;

// SAFETY: every method forwards to `System` unchanged and only updates counters.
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
```

Rules for reliable counts:

- Keep **one test per budget test binary**, or run with `--test-threads=1`. The counters are process-wide, and parallel tests would pollute them.
- Build the inputs **before** resetting the counters, so input construction is not counted.
- Wrap inputs and outputs in `std::hint::black_box` so the optimizer cannot remove the measured work.
- Count allocations and reallocations separately if you want to distinguish "many small temporaries" from "buffer growth".
- Use a budget, not an exact expected count. Growth strategies are stable in practice but a budget leaves room; set it far below the unoptimized baseline and comfortably above the optimized result.

### Counting comparisons or operations

Wrap the key type and count inside `PartialEq::eq` and `Ord::cmp`:

```rust
impl PartialEq for Sku {
    fn eq(&self, other: &Self) -> bool {
        COMPARISONS.fetch_add(1, Ordering::Relaxed);
        self.0 == other.0
    }
}
```

Then `Vec::contains`, `binary_search`, `sort`, and `BTreeSet` operations on `Sku` all report their work.

Caution with `HashMap`/`HashSet`: the default hasher is randomly seeded per process, so collision patterns, and therefore equality-comparison counts, can vary between runs. Budgets on hash-table comparison counts can be flaky. Prefer counting with sorted structures and binary search when exact determinism matters, or use a budget with a very wide margin and check it across repeated runs.

### Other deterministic signals

- `String::capacity()` / `Vec::capacity()` after a call, to show pre-sizing worked.
- Bytes copied, if the code can count them explicitly.
- Number of calls to an expensive function, via a counter injected for tests.

## Wall-clock timing (use with care)

Timing is what users feel, but it is noisy:

- Shared CI runners have variable CPU, neighbours, and frequency scaling.
- Cold caches, first-run effects, and background load skew results.
- Small inputs finish too fast to time reliably.

If you time:

- Use `--release`, warm up, repeat, and report median and spread.
- Compare the delta with run-to-run variance; a gain inside the noise is not a gain.
- Use `std::hint::black_box` on inputs and outputs.
- Never write `assert!(start.elapsed() < limit)` in a test that runs in CI.

Optional tools, only when installed: `criterion` (statistics, comparisons, plots), `cargo bench`, `dhat` (heap allocations and lifetimes), `flamegraph`/`cargo flamegraph` or `perf` (CPU hot spots).

## Choosing a metric

| Bottleneck | Deterministic metric |
|---|---|
| `format!` or temporaries in loops | allocation count |
| `.clone()` of `String`/`Vec` | allocation count, bytes copied |
| Repeated growth of `Vec`/`String`/`HashMap` | reallocation count, final capacity |
| Linear scans inside loops | comparison count |
| Serialization or parsing | bytes processed, allocations |
