# Ownership And API Design

Rules for borrowing, cloning, and sharing that keep Rust signatures simple and correct.

## Default Approach

Let ownership describe responsibility. A function that takes a value by move finishes with it. A function that borrows leaves it to the caller.

### Function Signatures

| The function | Take | Return |
|---|---|---|
| reads the value | `&T`, `&str`, `&[T]`, `&Path` | |
| stores or consumes the value | `T`, `String`, `Vec<T>` | |
| changes the caller's value | `&mut T` | |
| produces a new value | | `T`, not a reference with a clever lifetime |
| looks up a value it owns | | `Option<&T>` |

- Do not take `&String`, `&Vec<T>`, or `&Box<T>`. They accept fewer callers and add nothing.
- If the body clones an argument to store it, take the owned value. The caller can then move it for free.
- Return owned data from anything that crosses a thread, a task, or a trait boundary.

### Cloning

Cloning is not a failure. A clone of a short string at a request boundary costs less than a lifetime parameter that spreads through three structs.

- Clone when it keeps a signature simple and the path is not hot.
- Do not clone to silence the borrow checker without knowing why it complained. The usual cause is a value with two owners or a borrow held for too long.
- In a hot path, measure before you remove a clone. See [../quality/performance.md](../quality/performance.md).

### Lifetimes

- Rely on elision. Name a lifetime only when the compiler asks or two inputs differ.
- Prefer owned fields in structs. A struct with a lifetime parameter suits short-lived views, such as an iterator or a parsed borrow of a buffer.
- Do not store references in types that live in application state.

### Sharing

| Situation | Use |
|---|---|
| read-only data shared by tasks | `Arc<T>` |
| a small critical section with no `.await` | `std::sync::Mutex<T>` |
| a lock that must be held across `.await` | `tokio::sync::Mutex<T>`, after you try to remove the need |
| many readers, rare replacement of the whole value | `RwLock<Arc<T>>`, cloning the inner `Arc` |
| a counter or flag | an atomic |
| handing work to another task | a bounded channel |

- Keep the lock inside the type that owns the data, and expose methods. Callers never see a guard.
- Hold a guard for as few statements as possible. Clippy reports a standard guard held across `.await`.
- Decide what a poisoned lock means. If every critical section leaves the data consistent, recover with `PoisonError::into_inner` and say why in a comment, as [`memory.rs`](../reference/exampleservice/crates/core/src/memory.rs) does. Otherwise let the panic spread.
- `Rc` and `RefCell` are for single-threaded structures. They do not fit in async services.

Cloning an `Arc` in every constructor call is normal. Handlers in the references clone one state struct per request, which copies a few pointers.

### Resource Cleanup

`Drop` runs on every exit path: return, `?`, panic, and cancelled future. Use it to make cleanup impossible to forget.

- A dropped database transaction rolls back. Commit is the only explicit step.
- A dropped message delivery comes back from the broker. `ack` consumes the value, so it cannot run twice. See [`broker.rs`](../reference/exampleworker/crates/service/src/messaging/broker.rs).
- A dropped request record still writes its log line and metric. See [`observe.rs`](../reference/exampleservice/crates/service/src/http/observe.rs).

`Drop` cannot be async and cannot return an error. If cleanup can fail or must wait, add an explicit `close` or `shutdown` method and call it on the normal path. Use `Drop` as the fallback.

### Types That State Their Contract

- Mark a function `#[must_use]` when ignoring its result is a mistake. Clippy suggests most cases.
- Return `impl Iterator<Item = T>` for lazy sequences. Return `Vec<T>` when the caller needs the whole list.
- Derive `Debug` on every type. Write it by hand when a field is secret. Derive `Clone`, `PartialEq`, and `Eq` when they make sense for the value.
- Derive `Copy` only for small plain values. Adding a non-`Copy` field later breaks callers.
- Replace `bool` arguments with a two-variant enum when the call site does not explain them.

## Common Mistakes And Forbidden Patterns

- `Arc<Mutex<T>>` around state that one task could own and receive messages for.
- `Arc<Mutex<PgPool>>`. A pool is already a cheap, shared handle. Clone it.
- A struct with a lifetime parameter that forces every caller to add one.
- `unwrap()` on a lock without a decision about poisoning.
- A guard kept alive by a temporary in a `match` or `if let` head for longer than intended.
- `mem::forget`, or a cycle of `Arc` values, that stops `Drop` from running.
- A `Deref` implementation on a newtype to imitate inheritance. It exposes every method of the inner type.

## Verification And Proof

- `make lint` passes. It reports needless borrows, arguments that should be references, and guards held across `.await`.
- Each `Arc<Mutex<_>>` in a review has a reason that a single owner would not satisfy.
- Each type that holds a resource has a test that drops it early.

## Where To Go Next

- Tasks, cancellation, and dropped futures: [async-and-cancellation.md](async-and-cancellation.md)
- Newtypes and enums: [data-modeling.md](data-modeling.md)
- The upstream checklist: [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/checklist.html)
