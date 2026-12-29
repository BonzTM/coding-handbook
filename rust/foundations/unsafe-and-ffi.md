# Unsafe And FFI

When `unsafe` is allowed, how to contain it, and how to prove it.

## Default Approach

Application code contains no `unsafe`. Every template sets `unsafe_code = "forbid"`, which no inner attribute can override. The references hold to it.

`unsafe` does not turn off the compiler's checks. It lets you do five extra things and makes you responsible for rules the compiler cannot verify. A mistake is undefined behavior, which can corrupt memory far from its cause.

### When It Is Justified

| Reason | First try |
|---|---|
| calling a C library or the operating system | a maintained safe wrapper crate |
| a new data structure that safe Rust cannot express | an existing crate; an index-based design |
| a measured bottleneck | a better algorithm, iterators that avoid bounds checks, `chunks_exact` |

These are never reasons: silencing the borrow checker, forcing `Send` onto a type, or extending a lifetime with `transmute`.

Any `unsafe` needs a decision record. For a performance reason, attach the benchmark.

### Contain It In One Crate

1. Create a separate crate that does nothing else.
2. Give that crate its own `[lints]` table with `unsafe_code = "allow"`. The gate denies warnings, so `warn` would reject the crate. Keep `forbid` everywhere else.
3. Expose a safe API that no caller can misuse, whatever arguments it passes.
4. Set these lints to `warn` in it: `unsafe_op_in_unsafe_fn`, `clippy::undocumented_unsafe_blocks`, `clippy::multiple_unsafe_ops_per_block`.
5. Assign an owner in `CODEOWNERS`.

### Write The Reasoning Down

- Every `unsafe` block has a `// SAFETY:` comment. It names each requirement of the operation and why it holds here.
- Every `unsafe fn` has a `# Safety` section that lists what the caller must guarantee.
- Keep each block to one operation. A large block hides which one a comment covers.

```rust
// SAFETY: `ptr` came from `Box::into_raw` in `new`, and `Drop` runs once, so
// this is the only call that frees it.
drop(unsafe { Box::from_raw(self.ptr) });
```

A function is unsound if any safe call can cause undefined behavior, even an unlikely one. Unsound code is a defect at the highest severity.

### FFI

- Generate bindings with `bindgen`, or with `cbindgen` in the other direction. Do not write declarations by hand.
- Put raw bindings in a `*-sys` crate and the safe wrapper in another.
- Write `unsafe extern "C"` blocks, as the 2024 edition requires, and `#[unsafe(no_mangle)]` on exports.
- Never let a panic cross into C. Since Rust 1.81 a panic that leaves an `extern "C"` function aborts the process. Catch it at the boundary and return an error code.
- Document who frees each allocation. Free memory with the allocator that created it.
- Check every pointer for null and every length for overflow before you build a slice.
- Use `#[repr(C)]` on every shared type.
- A C dependency affects the build, the container image, and the security review. Record it as a dependency decision.

### Proof

Safe tests do not find undefined behavior. Run at least the first of these:

| Tool | Finds |
|---|---|
| [Miri](https://github.com/rust-lang/miri): `cargo +nightly miri test` | invalid memory access, aliasing violations, data races. It cannot call C. |
| AddressSanitizer: `-Zsanitizer=address` on nightly | memory errors in mixed Rust and C code |
| [`loom`](https://docs.rs/loom) | wrong orderings in lock-free code, by trying the possible interleavings |
| `cargo-fuzz` | inputs that reach a bad state. It runs with AddressSanitizer by default. |

Run Miri in CI for every crate that contains `unsafe`. It needs nightly, so give it its own job.

## Common Mistakes And Forbidden Patterns

- `unsafe impl Send` or `Sync` without a written argument.
- `get_unchecked` without a benchmark.
- `static mut`. Use an atomic, a `Mutex`, or `LazyLock`.
- `mem::transmute` where a cast, `from_ne_bytes`, or `bytemuck` works.
- `mem::zeroed` or `MaybeUninit::assume_init` for a type with invalid bit patterns.
- `#[allow(unsafe_code)]` in an application crate. `forbid` rejects it.
- A `SAFETY` comment that says "this is safe".

## Verification And Proof

- `make lint` proves that crates with `forbid` contain no `unsafe`.
- Miri passes for each crate that does.
- A reviewer who did not write the code can check each `SAFETY` comment against the documentation of the operation.
- A dependency that uses `unsafe` heavily gets a closer look before adoption. See [../decisions/framework-selection.md](../decisions/framework-selection.md).

## Where To Go Next

- The reference for these rules: [The Rustonomicon](https://doc.rust-lang.org/nomicon/)
- Security review: [../operations/security.md](../operations/security.md)
- Performance work: [../quality/performance.md](../quality/performance.md)
