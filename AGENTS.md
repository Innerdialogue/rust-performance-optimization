# rust-performance-optimization: agent instructions

## Purpose

This repository packages the `rust-performance-optimization` agent skill: it optimises Rust and Cargo code measure-first in `--release` builds, locking the correctness contract, recording a baseline, fixing one measured bottleneck at a time, and keeping a change only when the identical contract tests pass and the measured work drops.

## Repository layout

```
rust-performance-optimization/
├── SKILL.md                  # the skill instructions (YAML frontmatter + workflow)
├── README.md                 # usage, install, prerequisites, fixture commands, attribution
├── AGENTS.md                 # this file
├── llms.txt                  # machine-readable index of the skill and reference files
├── references/               # supporting guides loaded by SKILL.md
│   ├── measurement.md
│   ├── bottleneck-patterns.md
│   └── verification-and-stop-rules.md
├── fixtures/                 # before/after Cargo fixture crate pairs
│   ├── README.md             # what each fixture models
│   ├── verify.sh             # verification runner
│   ├── a-format-realloc/           # before/ and after/
│   ├── b-clone-scratch/            # before/ and after/
│   └── c-quadratic-lookup/         # before/ and after/
├── .github/workflows/ci.yml  # read-only CI: SKILL.md frontmatter check + fixtures/verify.sh
├── LICENSE                   # MIT licence
└── .gitignore
```

## Verifying changes

```sh
sh fixtures/verify.sh
```

The script gives every Cargo invocation its own isolated temporary `CARGO_TARGET_DIR` inside a private `mktemp -d` root, so an inherited or shared `CARGO_TARGET_DIR` is never used, and removes that temporary directory afterwards. Cargo may generate `Cargo.lock` files; the script removes only the lockfiles newly created by the run and leaves pre-existing ones alone. Do not commit `target/` or `Cargo.lock`. Some fixtures are designed to fail, and the script passes only when those expected failures happen exactly as designed (see [`fixtures/README.md`](fixtures/README.md)).

## Rules for agents editing this repository

- Keep the `SKILL.md` YAML frontmatter valid: `name` must stay `rust-performance-optimization` (matching the folder and repository), and `description` must stay non-empty and trigger-focused (when an agent should use the skill).
- Preserve expected-fail versus expected-pass fixture semantics:
  - The shared `tests/correctness.rs` must pass on both `before/` and `after/` of every pair.
  - Each `before/` crate must fail its `--release` budget test (exit 101) with the expected budget message: A and B `--test alloc_budget`, C `--test work_budget`. Each `after/` crate must pass the same budget test.
  - Each pair's `tests/correctness.rs` and budget test must stay byte-for-byte identical, and budget gates must stay deterministic (no wall-clock timing).
- Do not weaken `fixtures/verify.sh` checks to make a run pass; fix the cause instead.
- Keep CI read-only: [`.github/workflows/ci.yml`](.github/workflows/ci.yml) must keep `permissions: contents: read`, with no deploy steps or secrets.
- Preserve the licence and attribution notices in `LICENSE`, `SKILL.md`, and the README Attribution section.
- Use `Innerdialogue` / `innerdialogue` only for the owner or author; never add personal names, emails, or private URLs.
