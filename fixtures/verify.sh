#!/bin/sh
# Verifies the rust-performance-optimization fixtures. POSIX sh + cargo only; offline.
# Exit 0 if every expected-pass and expected-fail check matches expectations, 1 otherwise.
# - Uses a private mktemp -d root as CARGO_TARGET_DIR for every cargo invocation,
#   so neither a caller's shared CARGO_TARGET_DIR nor the repo receives build output.
# - Records and snapshots pre-existing Cargo.lock files anywhere under fixtures/;
#   on exit/interrupt/termination removes ONLY newly generated Cargo.lock files
#   and restores any pre-existing one that Cargo rewrote, byte-for-byte.
# - Verifies that each before/after pair shares byte-for-byte identical
#   correctness and budget tests (and [lib] name), so only the implementation differs.
# - Budget gates run in --release and count deterministic work (heap allocations
#   via a counting #[global_allocator], or key comparisons via a counting key
#   type). No wall-clock timing is measured anywhere.
# - Each budget gate runs ONE test target (cargo test --release --test alloc_budget
#   or --test work_budget) so Cargo cannot short-circuit before the result is reported.
# - An expected failure counts only if the command exits with the exact expected
#   status (101) AND its output contains every expected assertion string.
CRATE_DIRS="
a-format-realloc/before
a-format-realloc/after
b-clone-scratch/before
b-clone-scratch/after
c-quadratic-lookup/before
c-quadratic-lookup/after
"

set -eu
cd "$(dirname "$0")" || exit 1
fails=0

tmp_root=$(mktemp -d "${TMPDIR:-/tmp}/rpo-verify.XXXXXX") || exit 1
preexisting_locks="$tmp_root/preexisting_locks"
: > "$preexisting_locks"
mkdir -p "$tmp_root/locks"

snapshot_name() {
  printf '%s' "$1" | tr '/: ' '___'
}

find . -name Cargo.lock -type f | sed 's#^\./##' | sort > "$tmp_root/found_locks"
while IFS= read -r lock; do
  [ -n "$lock" ] || continue
  printf '%s\n' "$lock" >> "$preexisting_locks"
  cp "$lock" "$tmp_root/locks/$(snapshot_name "$lock").lock"
done < "$tmp_root/found_locks"

cleanup() {
  while IFS= read -r lock; do
    [ -n "$lock" ] || continue
    saved="$tmp_root/locks/$(snapshot_name "$lock").lock"
    if [ -f "$saved" ] && ! cmp -s "$saved" "$lock"; then
      cp "$saved" "$lock"
    fi
  done < "$preexisting_locks"
  find . -name Cargo.lock -type f | sed 's#^\./##' > "$tmp_root/now_locks" 2>/dev/null || true
  while IFS= read -r lock; do
    [ -n "$lock" ] || continue
    if ! grep -qxF "$lock" "$preexisting_locks" 2>/dev/null; then
      rm -f "$lock"
    fi
  done < "$tmp_root/now_locks"
  find . -name target -type d -prune -exec rm -rf {} + 2>/dev/null || true
  rm -rf "$tmp_root"
}

trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

export CARGO_NET_OFFLINE=true

has_clippy=0
if cargo clippy --version >/dev/null 2>&1; then
  has_clippy=1
fi
has_fmt=0
if cargo fmt --version >/dev/null 2>&1; then
  has_fmt=1
fi

target_for() {
  printf '%s/%s' "$tmp_root" "$(printf '%s' "$1" | tr '/: ' '___')"
}

check_bad() { # message
  echo "BAD   $1"
  fails=$((fails + 1))
}

# run_gate DIR LABEL EXPECT(pass|fail) [EXPECTED_TEXT...] -- COMMAND...
run_gate() {
  dir=$1
  label=$2
  expect=$3
  shift 3
  texts=""
  while [ "$#" -gt 0 ] && [ "$1" != "--" ]; do
    texts="$texts
$1"
    shift
  done
  shift
  crate_target=$(target_for "$dir")
  set +e
  out=$(cd "$dir" && CARGO_TARGET_DIR="$crate_target" "$@" 2>&1)
  code=$?
  set -e

  ok=1
  if [ "$expect" = "pass" ]; then
    [ "$code" -eq 0 ] || ok=0
  else
    [ "$code" -eq 101 ] || ok=0
  fi
  missing=""
  old_ifs=$IFS
  IFS='
'
  for t in $texts; do
    if ! printf '%s\n' "$out" | grep -qF -- "$t"; then
      ok=0
      missing="$missing [$t]"
    fi
  done
  IFS=$old_ifs

  if [ "$ok" -eq 1 ]; then
    if [ "$expect" = "pass" ]; then
      echo "OK    $label (expected pass, exit $code)"
    else
      echo "OK    $label (expected fail, exit $code, assertion matched)"
    fi
  else
    echo "BAD   $label (unexpected result: exit $code, expected $expect)${missing:+; missing text:$missing}"
    printf '%s\n' "$out" | sed 's/^/      /'
    fails=$((fails + 1))
  fi

  if [ "$expect" = "pass" ] && printf '%s\n' "$out" | grep -q '^warning'; then
    echo "WARN  $label produced warnings"
    fails=$((fails + 1))
  fi
}

check_parity() {
  if [ -f "$1" ] && [ -f "$2" ] && cmp -s "$1" "$2"; then
    echo "OK    $3 (identical files)"
  else
    check_bad "$3 (files differ or missing: $1 vs $2)"
  fi
}

check_differ() {
  if [ -f "$1" ] && [ -f "$2" ] && ! cmp -s "$1" "$2"; then
    echo "OK    $3 (implementations differ)"
  else
    check_bad "$3 (implementations identical or missing: $1 vs $2)"
  fi
}

lib_name() {
  sed -n '/^\[lib\]/,/^\[/s/^name = "\(.*\)"/\1/p' "$1/Cargo.toml"
}

check_lib_name() { # before_dir after_dir label
  a=$(lib_name "$1")
  b=$(lib_name "$2")
  if [ -n "$a" ] && [ "$a" = "$b" ]; then
    echo "OK    $3 (shared [lib] name $a)"
  else
    check_bad "$3 ([lib] names differ or missing: '$a' vs '$b')"
  fi
}

echo "== Toolchain"
rustc --version
cargo --version

echo "== Fixture parity and distinct package names"
for pair in a-format-realloc:A b-clone-scratch:B c-quadratic-lookup:C; do
  p=${pair%%:*}
  l=${pair##*:}
  check_parity "$p/before/tests/correctness.rs" "$p/after/tests/correctness.rs" \
    "$l shared tests/correctness.rs"
  check_differ "$p/before/src/lib.rs" "$p/after/src/lib.rs" "$l before/after src/lib.rs"
  check_lib_name "$p/before" "$p/after" "$l [lib] name"
done
check_parity a-format-realloc/before/tests/alloc_budget.rs \
  a-format-realloc/after/tests/alloc_budget.rs "A shared tests/alloc_budget.rs"
check_parity b-clone-scratch/before/tests/alloc_budget.rs \
  b-clone-scratch/after/tests/alloc_budget.rs "B shared tests/alloc_budget.rs"
check_parity c-quadratic-lookup/before/tests/work_budget.rs \
  c-quadratic-lookup/after/tests/work_budget.rs "C shared tests/work_budget.rs"

pkg_names=""
for dir in $CRATE_DIRS; do
  pkg_names="$pkg_names
$(sed -n 's/^name = "\(.*\)"/\1/p' "$dir/Cargo.toml" | head -n 1)"
done
total=$(printf '%s\n' "$pkg_names" | sed '/^$/d' | wc -l | tr -d ' ')
uniq_total=$(printf '%s\n' "$pkg_names" | sed '/^$/d' | sort -u | wc -l | tr -d ' ')
if [ "$total" -eq 6 ] && [ "$uniq_total" -eq 6 ]; then
  echo "OK    6 fixture crates have distinct [package] names"
else
  check_bad "package names: $total found, $uniq_total distinct (expected 6 and 6)"
fi

echo "== A: hot-loop format! and String reallocation (log rendering)"
run_gate a-format-realloc/before "A before: cargo test --release --test correctness" pass \
  'test result: ok. 4 passed; 0 failed' \
  -- cargo test --release --test correctness
run_gate a-format-realloc/before "A before: cargo test --release --test alloc_budget" fail \
  'allocation budget exceeded: render_log performed' \
  'budget is 32' \
  'test result: FAILED. 0 passed; 1 failed' \
  -- cargo test --release --test alloc_budget
run_gate a-format-realloc/after "A after: cargo test --release --test correctness" pass \
  'test result: ok. 4 passed; 0 failed' \
  -- cargo test --release --test correctness
run_gate a-format-realloc/after "A after: cargo test --release --test alloc_budget" pass \
  'test result: ok. 1 passed; 0 failed' \
  -- cargo test --release --test alloc_budget
run_gate a-format-realloc/after "A after: cargo test --release (all targets)" pass -- cargo test --release
run_gate a-format-realloc/after "A after: cargo check --all-targets" pass -- cargo check --all-targets
run_gate a-format-realloc/after "A after: RUSTDOCFLAGS=-D warnings cargo doc --no-deps" pass -- \
  env RUSTDOCFLAGS="-D warnings" cargo doc --no-deps

echo "== B: avoidable .clone() in a filter loop (failing request paths)"
run_gate b-clone-scratch/before "B before: cargo test --release --test correctness" pass \
  'test result: ok. 5 passed; 0 failed' \
  -- cargo test --release --test correctness
run_gate b-clone-scratch/before "B before: cargo test --release --test alloc_budget" fail \
  'allocation budget exceeded: failing_paths performed' \
  'budget is 256' \
  'test result: FAILED. 0 passed; 1 failed' \
  -- cargo test --release --test alloc_budget
run_gate b-clone-scratch/after "B after: cargo test --release --test correctness" pass \
  'test result: ok. 5 passed; 0 failed' \
  -- cargo test --release --test correctness
run_gate b-clone-scratch/after "B after: cargo test --release --test alloc_budget" pass \
  'test result: ok. 1 passed; 0 failed' \
  -- cargo test --release --test alloc_budget
run_gate b-clone-scratch/after "B after: cargo test --release (all targets)" pass -- cargo test --release
run_gate b-clone-scratch/after "B after: cargo check --all-targets" pass -- cargo check --all-targets
run_gate b-clone-scratch/after "B after: RUSTDOCFLAGS=-D warnings cargo doc --no-deps" pass -- \
  env RUSTDOCFLAGS="-D warnings" cargo doc --no-deps

echo "== C: quadratic lookup O(N*M) -> O((N+M) log M) (missing SKUs)"
run_gate c-quadratic-lookup/before "C before: cargo test --release --test correctness" pass \
  'test result: ok. 6 passed; 0 failed' \
  -- cargo test --release --test correctness
run_gate c-quadratic-lookup/before "C before: cargo test --release --test work_budget" fail \
  'comparison budget exceeded: missing_skus performed' \
  'budget is 150000' \
  'test result: FAILED. 0 passed; 1 failed' \
  -- cargo test --release --test work_budget
run_gate c-quadratic-lookup/after "C after: cargo test --release --test correctness" pass \
  'test result: ok. 6 passed; 0 failed' \
  -- cargo test --release --test correctness
run_gate c-quadratic-lookup/after "C after: cargo test --release --test work_budget" pass \
  'test result: ok. 1 passed; 0 failed' \
  -- cargo test --release --test work_budget
run_gate c-quadratic-lookup/after "C after: cargo test --release (all targets)" pass -- cargo test --release
run_gate c-quadratic-lookup/after "C after: cargo check --all-targets" pass -- cargo check --all-targets
run_gate c-quadratic-lookup/after "C after: RUSTDOCFLAGS=-D warnings cargo doc --no-deps" pass -- \
  env RUSTDOCFLAGS="-D warnings" cargo doc --no-deps

echo "== Optional tools"
for dir in $CRATE_DIRS; do
  if [ "$has_clippy" -eq 1 ]; then
    run_gate "$dir" "$dir clippy --all-targets -- -D warnings" pass -- \
      cargo clippy --all-targets -- -D warnings
  else
    echo "SKIP  $dir clippy (cargo clippy not installed)"
  fi
  if [ "$has_fmt" -eq 1 ]; then
    set +e
    out=$(cd "$dir" && cargo fmt --all --check 2>&1)
    code=$?
    set -e
    if [ "$code" -eq 0 ]; then
      echo "OK    $dir fmt --check (expected pass, exit 0)"
    else
      echo "BAD   $dir fmt --check (unexpected exit $code)"
      printf '%s\n' "$out" | sed 's/^/      /'
      fails=$((fails + 1))
    fi
  else
    echo "SKIP  $dir fmt (cargo fmt not installed)"
  fi
done

echo
if [ "$fails" -eq 0 ]; then
  echo "All fixture checks matched expectations."
  exit 0
fi
echo "$fails fixture check(s) did not match expectations."
exit 1
