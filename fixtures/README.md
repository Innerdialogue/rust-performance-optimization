# Fixtures for rust-performance-optimization

Original, self-contained Cargo crates with zero external dependencies. They build
offline with `rustc 1.85.1` / `cargo 1.85.1` (and are checked on `1.100.1`), use
`edition = "2021"` and `publish = false`, and every crate has a distinct
`[package] name`.

Run: `sh fixtures/verify.sh`

Each pair has a `before/` crate (unoptimized) and an `after/` crate (optimized).
Both share byte-for-byte identical `tests/correctness.rs` and budget tests, and
the same `[lib]` name, so only the implementation differs. `verify.sh` checks
this with `cmp`.

**No timing.** No fixture reads the clock. The budget gates count deterministic
work, so they give the same result on every run and on shared CI runners. All
budget gates run with `cargo test --release`, and each runs as a single test
target (`--test alloc_budget` or `--test work_budget`).

## Pair A — Hot-loop `format!` and `String` reallocation (`a-format-realloc/`)

`render_log(entries)` renders access-log entries as `ts,level,message` lines.

| Crate dir | `[package] name` | `[lib] name` |
|-----------|------------------|---------------|
| `before/` | `perf_a_log_render_before` | `perf_a_log_render` |
| `after/` | `perf_a_log_render_after` | `perf_a_log_render` |

- `before`: builds a temporary `String` with `format!` for every entry and appends
  it to an output `String` that grows from empty.
- `after`: reserves an upper-bound capacity once with `String::with_capacity` and
  writes each line directly with `writeln!`.

Shared `tests/correctness.rs` (4 tests) passes on both.
Shared `tests/alloc_budget.rs` installs a counting `#[global_allocator]` and
renders 1000 lines:

- `before`: `cargo test --release --test alloc_budget` exits 101 with
  `allocation budget exceeded: render_log performed 3011 heap allocations (1001 allocations + 2010 reallocations) for 1000 log lines; budget is 32`.
- `after`: passes (1 allocation, 0 reallocations).

## Pair B — Avoidable `.clone()` in a filter loop (`b-clone-scratch/`)

`failing_paths(requests)` returns the paths of requests with a `5xx` status,
skipping `OPTIONS`. The public signature (`Vec<String>`) is the same in both.

| Crate dir | `[package] name` | `[lib] name` |
|-----------|------------------|---------------|
| `before/` | `perf_b_request_filter_before` | `perf_b_request_filter` |
| `after/` | `perf_b_request_filter_after` | `perf_b_request_filter` |

- `before`: clones `method` and `path` for every request, even ones that are not
  reported.
- `after`: borrows the fields for inspection and clones `path` only for reported
  failures.

Shared `tests/correctness.rs` (5 tests) passes on both.
Shared `tests/alloc_budget.rs` counts allocations for 1000 requests:

- `before`: exits 101 with
  `allocation budget exceeded: failing_paths performed 2007 heap allocations (2001 allocations + 6 reallocations) for 1000 requests; budget is 256`.
- `after`: passes (207 = 201 allocations + 6 reallocations).

## Pair C — Quadratic lookup to `O((N + M) log M)` (`c-quadratic-lookup/`)

`missing_skus(requested, stocked)` returns requested SKUs that are not stocked,
keeping request order and reporting repeats once. `Sku` is a key type that counts
every equality and ordering comparison, exposed through `comparisons()` and
`reset_comparisons()`.

| Crate dir | `[package] name` | `[lib] name` |
|-----------|------------------|---------------|
| `before/` | `perf_c_missing_skus_before` | `perf_c_missing_skus` |
| `after/` | `perf_c_missing_skus_after` | `perf_c_missing_skus` |

- `before`: `stocked.contains(sku)` and `missing.contains(sku)` are linear scans
  inside the loop, so the work is quadratic.
- `after`: sorts and dedups a copy of `stocked` once, answers each membership test
  with `binary_search`, and uses a `BTreeSet` for the duplicate check.

A sorted approach is used instead of `HashSet` because the default hasher is
randomly seeded, which can make hash-table comparison counts vary between runs.

Shared `tests/correctness.rs` (6 tests) passes on both.
Shared `tests/work_budget.rs` counts comparisons for 2000 requested and 2000
stocked SKUs:

- `before`: `cargo test --release --test work_budget` exits 101 with
  `comparison budget exceeded: missing_skus performed 4220778 key comparisons for 2000 requested and 2000 stocked SKUs; budget is 150000`.
- `after`: passes (58,904 comparisons).

The counts above were identical on `rustc 1.85.1` and `1.100.1`. `verify.sh`
matches only stable parts of each message (the message prefix, the budget, and
the test summary), not the measured counts.

## `verify.sh`

- POSIX `sh` (works with `dash`), `set -eu`, `CARGO_NET_OFFLINE=true`.
- Every cargo invocation uses a private `mktemp -d` directory as `CARGO_TARGET_DIR`,
  so neither a caller's shared `CARGO_TARGET_DIR` nor the repo receives build output.
- Records and snapshots every pre-existing `Cargo.lock` under `fixtures/`. A `trap`
  on `EXIT INT TERM` restores any pre-existing lockfile Cargo rewrote (byte-for-byte),
  deletes only newly generated lockfiles, removes any `target/` inside the fixtures,
  and deletes the temporary directory.
- Checks shared test parity with `cmp`, that implementations differ, shared
  `[lib]` names, and distinct `[package]` names.
- Expected passes must exit 0 with no `warning` lines. Expected failures must exit
  exactly 101 and contain every listed assertion string.
- Runs `cargo clippy --all-targets -- -D warnings` and `cargo fmt --all --check`
  on all six crates only when installed; otherwise prints `SKIP`.
