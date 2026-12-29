# Performance

How to measure, profile, and improve Rust programs without guessing.

## Default Approach

Write clear code, set a target, and measure. Rust starts fast enough for most services. Database round trips and payload sizes dominate request time long before allocation does.

WARNING: Never judge speed from a debug build. It can be many times slower than a release build.

### Order Of Work

1. Write the target down: a latency percentile at a request rate, or a time for an input size.
2. Measure a release build under a realistic load.
3. Profile to find where the time goes.
4. Change one thing.
5. Measure again under the same conditions. Keep the change only if the gain is larger than the noise.

### Benchmarks

Use `criterion` for functions. It runs many samples and reports whether a difference is significant.

- Put benchmarks in `benches/` with `harness = false`.
- Wrap inputs and results in `std::hint::black_box`, so the compiler cannot remove the work.
- Run them on demand. They are too noisy for a shared CI runner to gate on.
- Benchmark realistic sizes. A cache-friendly toy input hides the real cost.

For a whole service, use a load generator against a release build with a real database. See [../operations/resilience.md](../operations/resilience.md#verification-and-proof).

### Profiling

| Question | Tool |
|---|---|
| Where does CPU time go? | `samply record ./target/release/app`, or `perf` with a flame graph |
| Who allocates? | `dhat`, or `heaptrack` |
| Why is a task slow or stuck? | `tokio-console`, in a development build |
| Which query is slow? | `EXPLAIN (ANALYZE, BUFFERS)` and SQLx's slow statement warning |
| Why is the build slow? | `cargo build --timings` |

A profile needs symbols. Set `CARGO_PROFILE_RELEASE_STRIP=none` and `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` for the profiling build.

### Common Causes

Look for these before anything exotic:

- one query per item instead of one query for all of them
- blocking work on an async thread; see [../foundations/async-and-cancellation.md](../foundations/async-and-cancellation.md#do-not-block-the-runtime)
- a pool that is too small, which shows as time spent waiting for a connection
- a lock held for too long
- unbuffered I/O; wrap files in `BufReader` and `BufWriter`
- `format!` or `clone` inside a hot loop
- `collect()` followed by one more pass over the result

### Techniques That Usually Pay

- Reuse a buffer: `buffer.clear()` keeps its capacity.
- Give `Vec` and `String` a capacity when you know the size.
- Return `impl Iterator` to avoid temporary collections.
- Use `Bytes` to share a payload between tasks without copying it.
- Borrow while parsing: `&str` fields with `#[serde(borrow)]`. Do this only in a proven hot path.
- Box a large, rare enum variant. Clippy's `large_enum_variant` finds them.

### Allocator

The system allocator is the default. Microsoft's guidelines recommend [`mimalloc` for applications](https://microsoft.github.io/rust-guidelines/guidelines/) and report gains of up to 25% in benchmarks. Try it when a profile shows allocation cost, and always when you build for musl. It adds C code to the build, so record the decision with your own numbers.

### Compiler Settings

| Setting | Use it when |
|---|---|
| `lto = "thin"` | always; the template sets it |
| `codegen-units = 1`, `lto = "fat"` | a benchmark shows a gain that is worth a slower build |
| `target-cpu=x86-64-v3` | you control every machine that runs the binary |
| profile-guided optimization | you have a representative load and a stable hot path |
| `panic = "abort"` | never in a server; it removes per-request isolation |

### Memory

A Rust service has no garbage collector to tune. Its memory use follows live data and allocator behavior.

- Bound every cache, channel, and buffer. Unbounded growth is the usual "leak".
- Set the container limit from a soak test with headroom.
- `Arc` cycles and forgotten tasks also leak. Count open tasks in a metric if you suspect them.

## Common Mistakes And Forbidden Patterns

- An optimization with no measurement attached.
- `unsafe` to save a bounds check the optimizer already removed.
- `#[inline(always)]` across the code base.
- One benchmark run before and one after.
- `Rc`, `Cow`, or lifetimes added to a cold path "for speed".
- A faster hasher on a map whose keys come from users.

## Verification And Proof

- The pull request states the target, the method, and both results with their spread.
- The benchmark is committed when the target matters later.
- Behavior tests still pass.

## Where To Go Next

- Techniques in depth: [The Rust Performance Book](https://nnethercote.github.io/perf-book/)
- Capacity and limits: [../operations/deployment.md](../operations/deployment.md)
