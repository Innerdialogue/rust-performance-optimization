# High-Leverage Rust Bottleneck Patterns

Apply a pattern only after measurement shows the code is a bottleneck.

## 1. `format!` in hot loops and output reallocation

**Before:** each iteration allocates a temporary `String`, and the output grows from empty.

```rust
pub fn render_log(entries: &[Entry<'_>]) -> String {
    let mut out = String::new();
    for entry in entries {
        let line = format!("{},{},{}\n", entry.ts, entry.level, entry.message);
        out.push_str(&line);
    }
    out
}
```

**After:** pre-size the output once and format straight into it.

```rust
use std::fmt::Write;

pub fn render_log(entries: &[Entry<'_>]) -> String {
    let capacity = entries
        .iter()
        .map(|entry| entry.level.len() + entry.message.len() + 23)
        .sum();
    let mut out = String::with_capacity(capacity);
    for entry in entries {
        let _ = writeln!(out, "{},{},{}", entry.ts, entry.level, entry.message);
    }
    out
}
```

Notes:

- `write!`/`writeln!` into a `String` cannot fail; ignoring the `fmt::Result` is idiomatic.
- Prefer `writeln!` over `write!` with a trailing `\n` (Clippy `write_with_newline`).
- If the exact size is hard to compute, a reasonable upper bound still avoids growth; over-reserving a little is usually fine.
- Fixture A shows this: 3011 allocations + reallocations before, a single allocation after, for 1000 lines.

## 2. Avoidable `.clone()` and owned churn

**Before:** clones are made only to inspect fields, including for items that are discarded.

```rust
for request in requests {
    let method = request.method.clone();
    let path = request.path.clone();
    if request.status >= 500 && method != "OPTIONS" {
        failures.push(path);
    }
}
```

**After:** borrow for inspection; allocate only what is returned.

```rust
requests
    .iter()
    .filter(|request| request.status >= 500 && request.method != "OPTIONS")
    .map(|request| request.path.clone())
    .collect()
```

Options, from cheapest to most invasive:

- Borrow: take `&str`/`&[T]` instead of `String`/`Vec<T>` in internal helpers.
- Compare in place: `eq_ignore_ascii_case`, `starts_with`, iterators over `chars` instead of building a normalized copy.
- `Cow<'_, str>`: borrow when no change is needed, allocate only when transformation is required.
- Return borrowed data (`Vec<&str>`) when the API allows it. This changes the public signature, so it needs approval and updated callers.
- Clone only when ownership is actually needed, for example when storing or returning an owned value.

Fixture B shows this: 2007 allocations + reallocations before, 207 after, for 1000 requests.

## 3. Scratch-buffer reuse

When a loop needs temporary storage, allocate it once and reuse it:

```rust
let mut scratch = String::new();
for record in records {
    scratch.clear(); // keeps the allocated capacity
    normalize_into(record, &mut scratch);
    if accept(&scratch) {
        kept.push(record.id);
    }
}
```

`clear()` resets the length but keeps capacity, so after the first few iterations the buffer stops growing.

## 4. Repeated `Vec` / `String` / `HashMap` reallocations

- Use `Vec::with_capacity(n)`, `String::with_capacity(n)`, or `HashMap::with_capacity(n)` when the size is known or can be bounded.
- Use `reserve(additional)` before a batch of pushes.
- Prefer `collect()` or `extend()` from iterators with a known size hint; they can pre-allocate.
- Growing from empty doubles capacity repeatedly, copying existing elements each time.

Measure with reallocation counts or final `capacity()`.

## 5. Quadratic lookups

**Before:** `O(N * M)` because each request scans `stocked` linearly, and the duplicate check scans the results so far.

```rust
for sku in requested {
    if !stocked.contains(sku) && !missing.contains(sku) {
        missing.push(*sku);
    }
}
```

**After:** sort once, then binary search; use an ordered set for the duplicate check.

```rust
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
```

Alternatives:

- `HashSet`/`HashMap` for expected `O(1)` lookups. Good in production; be careful when counting comparisons in tests because the default hasher is randomly seeded.
- Sorting both inputs and merging when output order can follow sorted order.
- Keep output ordering semantics identical: the example preserves request order.

Fixture C shows this: 4,220,778 key comparisons before, 58,904 after, for 2000 requested and 2000 stocked SKUs.

## Patterns that are usually not worth it

- Replacing iterators with manual indexing for speed without evidence.
- `unsafe` to skip bounds checks without profiling proof.
- Interning, custom allocators, or SIMD before simpler allocation and algorithm fixes are exhausted.
- Micro-tuning code that runs rarely or outside the hot path.
