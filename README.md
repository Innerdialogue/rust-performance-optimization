# rust-performance-optimization

[![CI](https://github.com/Innerdialogue/rust-performance-optimization/actions/workflows/ci.yml/badge.svg)](https://github.com/Innerdialogue/rust-performance-optimization/actions/workflows/ci.yml)

A portable AI agent skill (`SKILL.md`) for optimising **Rust and Cargo code measure-first in `--release` builds**. It locks the observable behaviour with correctness tests, records a baseline, names the one bottleneck the measurement shows, changes only that bottleneck, and keeps the change only when the identical contract tests still pass and the measured work drops. It separates deterministic work metrics (allocations, reallocations, comparisons, bytes copied) from noisy wall-clock timing, and leaves a deterministic budget test so the win cannot silently regress.

## When to use this skill

Use this skill when Rust performance is in question and measurement can guide the change, including:

- **Reported slowness:** a benchmark, profile, production trace, or user report shows Rust code is slow or allocating heavily.
- **Performance budgets:** a latency, throughput, memory, or allocation budget exists and must be met or defended.
- **Suspected regressions:** a change may have made the code slower.
- **Hot-path review comments:** review comments point at `.clone()`, `format!`, repeated allocation, or nested linear scans in a hot path.

It is not for speculative optimization when no measurement shows a problem, for code that is not yet correct (make it correct with tests first, then optimize), or for readability refactors that should not claim a speed-up (use `rust-code-simplification`).

## What's inside

| Path | Purpose |
| --- | --- |
| [`SKILL.md`](SKILL.md) | Core agent workflow: lock the correctness contract, measure in `--release`, identify the bottleneck, fix one bottleneck at a time, verify, decide to keep or revert, guard against regression, plus anti-patterns, stop rules, and the verification checklist |
| [`references/measurement.md`](references/measurement.md) | Why to measure optimized code, establishing a baseline before editing, deterministic work metrics, careful use of wall-clock timing, and choosing a metric |
| [`references/bottleneck-patterns.md`](references/bottleneck-patterns.md) | High-leverage Rust bottleneck patterns: `format!` in hot loops, avoidable `.clone()`, scratch-buffer reuse, repeated reallocations, quadratic lookups, and patterns usually not worth it |
| [`references/verification-and-stop-rules.md`](references/verification-and-stop-rules.md) | Behaviour preservation, proving the reduction, Cargo gates after the final edit, regression guards, keep-or-revert decisions, anti-patterns, stop rules, and the report format |
| [`fixtures/verify.sh`](fixtures/verify.sh) | Verification runner for the three before/after fixture pairs, including test parity, `--release` budget gates, expected-fail checks, Clippy, and rustfmt checks |
| [`fixtures/README.md`](fixtures/README.md) | Individual fixture crates, the scenario each pair models, and the measured work counts |
| [`.github/workflows/ci.yml`](.github/workflows/ci.yml) | Read-only CI (`contents: read`) validating `SKILL.md` frontmatter and running `fixtures/verify.sh` |

## Quick install

Clone or copy this repository as `rust-performance-optimization` into your coding agent's skills directory (keeping `SKILL.md`, `references/`, and `fixtures/` together):

```sh
# Generic / shared agents directory
git clone https://github.com/Innerdialogue/rust-performance-optimization.git .agents/skills/rust-performance-optimization

# Claude Code
git clone https://github.com/Innerdialogue/rust-performance-optimization.git .claude/skills/rust-performance-optimization

# Cursor
git clone https://github.com/Innerdialogue/rust-performance-optimization.git .cursor/skills/rust-performance-optimization
```

Or point your agent directly at [`SKILL.md`](SKILL.md) and describe the Rust code whose performance is in question.

## Repository layout

```
rust-performance-optimization/
├── SKILL.md                                # the skill instructions
├── references/
│   ├── bottleneck-patterns.md
│   ├── measurement.md
│   └── verification-and-stop-rules.md
├── fixtures/                               # before/after Cargo fixture crate pairs
│   ├── README.md
│   ├── verify.sh
│   ├── a-format-realloc/                   # before/ and after/
│   ├── b-clone-scratch/                    # before/ and after/
│   └── c-quadratic-lookup/                 # before/ and after/
├── .github/
│   └── workflows/
│       └── ci.yml                          # read-only CI: metadata check + fixtures/verify.sh
├── README.md
├── AGENTS.md
├── llms.txt
├── LICENSE
└── .gitignore
```

## Prerequisites

- Read and write access to the Rust files being optimized, or pasted code for static-only guidance.
- A Rust toolchain with `cargo`, needed to run the correctness tests, the `--release` budget gates, and the fixture crates.
- A POSIX shell (`sh`) to run the fixture verification script.

Optional tools:

- `cargo-clippy` (`clippy`), for lint checks (`cargo clippy --all-targets -- -D warnings`).
- `rustfmt` (`cargo fmt`), for formatting checks (`cargo fmt --all --check`).

The fixtures were tested with `rustc 1.85.1` / `cargo 1.85.1` and `rustc 1.100.1` / `cargo 1.100.1`. All fixture crates use edition 2021 and have zero external dependencies.

## Running the fixture tests

From the repository root:

```sh
sh fixtures/verify.sh
```

The script gives each crate its own target directory inside a private `mktemp -d` root, so an inherited or shared `CARGO_TARGET_DIR` is never used, modified, or cleaned, and it removes that temporary root afterwards. It builds offline (`CARGO_NET_OFFLINE=true`) and allows zero compiler warnings on the checks that are expected to pass.

Each fixture is a before/after pair of zero-dependency crates (edition 2021) with distinct `[package]` names. The two crates in a pair share the same `[lib]` name and byte-for-byte identical `tests/correctness.rs` and budget tests, which the script checks with `cmp`, so only the implementation differs. No fixture reads the clock: the budget gates count deterministic work, so they give the same result on every run and on shared CI runners. All budget gates run with `cargo test --release`, each as a single test target (`--test alloc_budget` or `--test work_budget`). An expected failure counts only if the command exits with status 101 and the output contains every expected assertion string.

- **A, `a-format-realloc`:** `render_log(entries)` renders access-log entries as `ts,level,message` lines. `before` builds a temporary `String` with `format!` for every entry and appends it to an output `String` that grows from empty; `after` reserves capacity once with `String::with_capacity` and writes each line directly with `writeln!`. The shared correctness tests (4) must pass on both. The shared allocation budget test uses a counting `#[global_allocator]` and renders 1000 lines: `before` must fail (exit 101) with `allocation budget exceeded` (3011 heap allocations, budget 32), and `after` must pass (1 allocation).
- **B, `b-clone-scratch`:** `failing_paths(requests)` returns the paths of requests with a `5xx` status, skipping `OPTIONS`, with the same public `Vec<String>` signature in both crates. `before` clones `method` and `path` for every request; `after` borrows the fields for inspection and clones `path` only for reported failures. The shared correctness tests (5) must pass on both. The allocation budget test covers 1000 requests: `before` must fail (exit 101) with `allocation budget exceeded` (2007 heap allocations, budget 256), and `after` must pass (207 allocations and reallocations).
- **C, `c-quadratic-lookup`:** `missing_skus(requested, stocked)` returns requested SKUs that are not stocked, keeping request order and reporting repeats once. `before` uses linear `contains` scans inside the loop; `after` sorts and dedups a copy of `stocked` once, uses `binary_search` for membership, and uses a `BTreeSet` for the duplicate check (a sorted approach instead of `HashSet`, because random hash seeding can make comparison counts vary between runs). The shared correctness tests (6) must pass on both. The comparison budget test uses a counting `Sku` key type for 2000 requested and 2000 stocked SKUs: `before` must fail (exit 101) with `comparison budget exceeded` (4,220,778 key comparisons, budget 150,000), and `after` must pass (58,904 comparisons).

When `cargo clippy` is installed, the script runs `cargo clippy --all-targets -- -D warnings` on all six crates. When `cargo fmt` is installed, it runs `cargo fmt --all --check` on all six crates. If either tool is missing, the script prints `SKIP` for those checks.

Running `cargo` in the fixtures generates `Cargo.lock` files. `verify.sh` records any lockfiles that already existed, removes only newly created ones, and restores any pre-existing one that Cargo rewrote, byte-for-byte, when it exits or is interrupted. `**/Cargo.lock` is also listed in `.gitignore`.

Individual fixtures are described in [`fixtures/README.md`](fixtures/README.md).

## Continuous integration

[`.github/workflows/ci.yml`](.github/workflows/ci.yml) runs on pushes and pull requests to `main` with read-only repository permissions (`contents: read`). It checks that `SKILL.md` has valid frontmatter with non-empty `name` and `description` fields, prints the Rust toolchain, Clippy, and rustfmt versions, runs `sh fixtures/verify.sh`, and confirms that no `Cargo.lock` or `target/` directory is left behind. Because `verify.sh` runs the Clippy and `cargo fmt` checks itself whenever those tools are installed, they are covered by that same run on runners that have Clippy and rustfmt.

## Tested Hosts

Cross-host assistant testing: **Not yet tested**.

| Host | Status |
| --- | --- |
| Claude Code | Not yet tested |
| Cursor | Not yet tested |
| Codex | Not yet tested |
| Other `SKILL.md`-compatible agents | Not yet tested |

The fixtures were verified locally with `rustc 1.85.1` / `cargo 1.85.1` and `rustc 1.100.1` / `cargo 1.100.1` (the 1.100.1 run included Clippy and rustfmt checks). No assistant-level evaluation or A/B benchmark of the skill has been run.

## Attribution

Inspired by [`skills/performance-optimization/SKILL.md`](https://github.com/addyosmani/agent-skills/blob/main/skills/performance-optimization/SKILL.md) in [addyosmani/agent-skills](https://github.com/addyosmani/agent-skills) (MIT licence, `Copyright (c) 2025 Addy Osmani`). The measure-identify-fix-verify-guard workflow, the rule that correctness gates the metric, changing one thing per measurement, beating noise rather than the mean, reverting neutral changes, logging reverted attempts, and guarding wins with budgets come from that skill. The Rust-specific workflow (`--release` measurement, deterministic allocation and comparison counters, Rust bottleneck patterns, Cargo gates), the reference documents, and the fixtures were written for this repository.

## Licence

[MIT](LICENSE). Copyright (c) 2026 innerdialogue.
