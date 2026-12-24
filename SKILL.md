---
name: rust-performance-optimization
description: Optimize Rust and Cargo code measure-first in --release builds. Use when Rust code is reported slow, when a performance budget or regression is in question, when a hot path shows avoidable .clone() calls, String/Vec reallocations, format! in loops, or quadratic Vec::contains lookups, or when asked to make Rust faster. Establishes a baseline and correctness contract before editing, separates deterministic work metrics (allocations, reallocations, comparisons, bytes copied) from noisy wall-clock timing, changes one bottleneck at a time, and keeps a change only when identical contract tests pass and the measured work drops.
---

# Rust Performance Optimization

## Overview

Measure before optimizing, and measure in `--release`. A Rust performance change is a hypothesis until two things are shown: the observable behaviour is unchanged, and the measured work went down. Profile first, find the real bottleneck, fix only that, measure again the same way, and keep the change only if both gates pass.

**Core principle:** correctness gates the metric. An "optimization" that wins by changing results, weakening a test, or trading away a contract is a regression, not a win.

## When to Use

- A benchmark, profile, production trace, or user report shows Rust code is slow or allocating heavily.
- A latency, throughput, memory, or allocation budget exists and must be met or defended.
- You suspect a change introduced a performance regression.
- Review comments point at `.clone()`, `format!`, repeated allocation, or nested linear scans in a hot path.

**When NOT to use:**

- No measurement shows a problem. Speculative optimization adds complexity and risk for nothing.
- The code is not yet correct. Make it correct with tests first, then optimize.
- The request is really a readability refactor. Use a simplification workflow and do not claim a speed-up.

## Workflow

```text
1. CONTRACT  -> lock observable behaviour with correctness tests (add characterization tests if missing)
2. MEASURE   -> baseline in --release: deterministic work counters first, timing only with care
3. IDENTIFY  -> name the one bottleneck the measurement shows
4. FIX       -> change only that bottleneck, keep the public contract
5. VERIFY    -> same correctness tests unchanged + same metric re-measured in --release + Cargo gates
6. DECIDE    -> keep if behaviour is identical and work dropped; otherwise revert
7. GUARD     -> leave a deterministic budget test so the win cannot silently regress
```

### 1. Lock the correctness contract

Before editing, make sure tests pin down what callers observe: return values, ordering, duplicates, error behaviour, and edge cases (empty input, Unicode, boundary values). If none exist, write characterization tests against the current behaviour. These tests must be byte-for-byte unchanged between the baseline and the optimized version.

### 2. Measure in `--release`

- `cargo test` and `cargo build` without `--release` compile unoptimized code. Debug timings and sometimes debug allocation patterns do not represent production. Use `cargo test --release`, `cargo build --release`, or `cargo bench`.
- Record the exact command, toolchain, profile, input size, and result. Re-measure the result with the same command and inputs.
- Prefer **deterministic work metrics** over wall-clock time:
  - heap allocations and reallocations, counted with a custom `#[global_allocator]` in an integration test;
  - comparisons, counted by a wrapper key type with custom `PartialEq`/`Ord`;
  - bytes copied, elements visited, buffer capacities (`String::capacity`, `Vec::capacity`).
  These numbers are identical on every run and machine, so they make stable CI gates.
- Treat **wall-clock timing** as noisy. Shared CI runners vary, so never assert `Instant::now()` durations in a test that runs in CI. If timing matters, benchmark locally or on dedicated hardware, repeat runs, and compare against run-to-run variance.
- Optional tools, only when installed: `criterion` (statistical benchmarking), `cargo bench` (built-in harness, nightly), `dhat` / `dhat-rs` (heap profiling), `flamegraph` / `cargo flamegraph` (CPU profiles), `perf`. Use `std::hint::black_box` to keep the optimizer from removing measured work.

Details: [references/measurement.md](references/measurement.md).

### 3. Identify the bottleneck

Let the measurement choose the target. Common high-leverage Rust patterns:

| Pattern | Signature | Typical fix |
|---|---|---|
| Hot-loop `format!` and output reallocation | one temporary `String` per iteration; output `String` grows from empty | `String::with_capacity`, write directly with `writeln!`/`write!` (`std::fmt::Write`) or `push_str` |
| Avoidable `.clone()` | owned copies made only to read or compare, then dropped | borrow `&str`/`&[T]`, compare in place, clone only what is returned or stored; `Cow<'_, str>` when ownership is sometimes needed |
| Per-iteration scratch allocation | new `String`/`Vec` built inside a loop for temporary work | hoist one scratch buffer and `clear()` it each iteration |
| Repeated reallocation | `Vec::new()`/`String::new()`/`HashMap::new()` grown in a loop with a known size | `with_capacity`, `reserve`, `extend` from a sized iterator |
| Quadratic lookup | `Vec::contains`, `iter().any(...)`, or `iter().find(...)` inside a loop | `HashSet`/`HashMap`, or sort once and `binary_search`; merge sorted inputs |

Details and worked examples: [references/bottleneck-patterns.md](references/bottleneck-patterns.md).

### 4. Fix one bottleneck at a time

- Change one thing per measurement so the improvement can be attributed.
- Keep the public signature and observable behaviour unless an API change is explicitly approved. Returning borrows instead of owned values can be a good optimization, but it changes the API.
- Prefer safe, idiomatic standard-library changes over clever low-level code.

### 5. Verify

Run after the final edit:

```sh
cargo test --release
cargo check --all-targets
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
cargo clippy --all-targets -- -D warnings   # optional, when installed
cargo fmt --check                          # optional, when installed
```

Then re-run the same deterministic metric (for example `cargo test --release --test alloc_budget`) and compare it with the baseline.

### 6. Decide: keep or revert

| Result | Action |
|---|---|
| Correctness tests unchanged and green, deterministic work clearly reduced | Keep; record before/after numbers |
| Work unchanged or within noise | Revert; a neutral change is not a win |
| Work reduced but any correctness test changed or failed | Revert; behaviour changed |
| Timing improved but deterministic work did not, and variance is large | Treat as unproven; measure again or revert |

Log reverted attempts briefly so the same dead idea is not retried.

### 7. Guard against regression

Add a deterministic budget test that fails if the work grows back (allocation count, comparison count, capacity). Keep budgets generous enough to tolerate standard-library growth-strategy differences, but far below the unoptimized baseline.

## Anti-patterns and Stop Rules

- **No speculative `unsafe`.** Do not replace bounds checks, use raw pointers, or add `unsafe` for speed without profiling proof that the safe code is the bottleneck, and never without documenting and testing the safety invariants.
- **No micro-optimizations that hurt readability for a gain under about 1%**, or for code that is not on a hot path.
- **No flaky wall-clock assertions in CI tests.** Use deterministic counters.
- **No optimizing debug builds** and reporting those numbers.
- **No changing or deleting tests** to make an optimization look correct.
- **Stop when the target budget is met.** Further tuning past the requirement is speculative.
- **Stop and report** when the bottleneck is outside the code you may change (I/O, database, network, dependency internals) or when a fix would require an API or behaviour change.

Details: [references/verification-and-stop-rules.md](references/verification-and-stop-rules.md).

## Fixtures

`fixtures/` contains three before/after pairs with shared, byte-for-byte identical correctness and budget tests: hot-loop `format!` plus `String` reallocation, avoidable `.clone()` in a filter loop, and a quadratic lookup replaced by sorting plus binary search. Budget gates are deterministic and run in `--release`: `before` fails the budget with an explicit message and `after` passes it, while correctness passes on both. Run `sh fixtures/verify.sh`; see [fixtures/README.md](fixtures/README.md).

## Verification Checklist

- [ ] Correctness contract tests exist and are unchanged between baseline and result
- [ ] Baseline measured in `--release` with the command and inputs recorded
- [ ] Bottleneck identified by measurement, not guessed
- [ ] One bottleneck changed at a time
- [ ] Deterministic work metric re-measured the same way and clearly reduced
- [ ] `cargo test --release` passes
- [ ] `cargo check --all-targets` passes without warnings
- [ ] `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps` passes
- [ ] `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass when installed
- [ ] No new `unsafe`, no timing assertions in CI tests, no unrelated changes
- [ ] Before/after numbers reported, including reverted attempts

## Attribution

Inspired by `skills/performance-optimization/SKILL.md` in [addyosmani/agent-skills](https://github.com/addyosmani/agent-skills) (MIT License, `Copyright (c) 2025 Addy Osmani`): the measure-identify-fix-verify-guard workflow, the rule that correctness gates the metric, changing one thing per measurement, beating noise rather than the mean, reverting neutral changes, logging reverted attempts, and guarding wins with budgets. The Rust-specific workflow (`--release` measurement, deterministic allocation and comparison counters, Rust bottleneck patterns, Cargo gates) and the fixtures here are original.
