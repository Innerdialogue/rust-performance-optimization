# Verification, Regression Discipline, and Stop Rules

## Behaviour preservation

- Correctness tests must be identical before and after. Compare them with `cmp` or `git diff` on the test files.
- Cover observable details that optimizations often break: output order, duplicates, stability, empty inputs, Unicode, and boundary values.
- If an optimization needs a public API change (for example returning `Vec<&str>` instead of `Vec<String>`), stop and ask. Do not change the contract silently.

## Proving the reduction

Report deterministic numbers side by side:

| Fixture | Metric | Before | After | Budget |
|---|---|---|---|---|
| A: `format!` in loop | allocations + reallocations (1000 lines) | 3011 | 1 | 32 |
| B: avoidable `.clone()` | allocations + reallocations (1000 requests) | 2007 | 207 | 256 |
| C: quadratic lookup | key comparisons (2000 x 2000 SKUs) | 4,220,778 | 58,904 | 150,000 |

A reduction counts only when:

1. The same metric, command, profile, and inputs are used before and after.
2. The drop is large relative to any nondeterminism in the metric (deterministic counters have none).
3. Correctness tests pass unchanged.

## Cargo gates after the final edit

```sh
cargo test --release
cargo check --all-targets
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
cargo clippy --all-targets -- -D warnings   # optional, when installed
cargo fmt --check                          # optional, when installed
```

Also run `cargo test` (debug) if the project does, because some tests behave differently with debug overflow checks.

Run each budget test as its own target, for example `cargo test --release --test alloc_budget`, so results are reported per gate.

## Regression guards

- Keep the budget test in the suite after the optimization lands.
- Set the budget with margin: above the optimized count, far below the baseline.
- Write explicit assertion messages that include the measured count and the budget, so a failure explains itself.
- Do not use `Instant::now()` thresholds in CI tests.

## Keep or revert

| Observation | Decision |
|---|---|
| Same behaviour, deterministic work clearly lower | Keep and record numbers |
| Same behaviour, work unchanged | Revert |
| Work lower, behaviour changed | Revert |
| Work lower, but code becomes much harder to maintain for a tiny gain | Revert or choose a simpler fix |

## Anti-patterns

- Optimizing without a baseline.
- Measuring debug builds.
- Bundling several optimizations into one measurement.
- Adding `unsafe` speculatively.
- Weakening, ignoring, or deleting tests.
- Asserting wall-clock durations in CI.
- Claiming a speed-up from allocation counts alone when the user cares about latency that was never measured. Say which metric improved.

## Stop rules

Stop optimizing and report when:

- The agreed budget or target is met.
- The remaining bottleneck is outside the changeable code (I/O, network, database, dependency internals).
- The next improvement needs `unsafe`, an API change, or a behaviour change that has not been approved.
- Measurements are too noisy to show a real improvement and no deterministic metric applies.
- Further changes would trade significant readability for a gain under about 1%.

## Report format

```text
Bottleneck: <what measurement showed>
Change: <one-sentence description>
Correctness: <commands and results; tests unchanged: yes/no>
Metric: <name> before <value> -> after <value> (command, --release)
Cargo gates: cargo test --release <Passed|Failed|Not run>; cargo check --all-targets <...>; rustdoc <...>; clippy <...>; fmt <...>
Decision: kept | reverted, because <reason>
```
