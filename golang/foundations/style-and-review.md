# Style And Review

Rules for readable Go that no tool checks completely.

## Default Approach

`make fmt` and `make lint` decide on format and idiom. This page has the rest.

### Names

- `ID`, `URL` and `HTTP` keep their case: `userID`.
- No `Get` prefix: `w.Name()`.
- A receiver has one or two letters, equal for all methods of the type.
- The length of a name follows its scope. `i` is good in three lines. A package variable needs a full name.
- A function name is a verb phrase. If it needs "and", split the function.

### Comments

- Every exported name and every package has a comment that starts with its name.
- A comment gives what the code cannot: a precondition, the owner of a value, the reason for an unusual choice. Delete a comment that repeats the code.
- Say in the comment of an exported type whether several goroutines can use it at the same time.
- Mark an old name with a paragraph `// Deprecated: use X.` The linter then reports its callers.
- Write an `Example` for a public library. `go test` runs it.

### Functions

- A function does one thing, in about 30 lines. More than 60 lines need a reason.
- Handle the error first and return. The normal path stays on the left.
- Separate the decision from the I/O. A decision is then a pure function with a simple test.
- Avoid a boolean parameter. Two functions, or a named type, read better at the call.

### Values And Pointers

- Use a pointer receiver when a method changes the value or when the type holds a lock. Use one kind for all methods.
- Use a value for a small type that does not change.
- A pointer means "optional" or "shared". One field must not mean both.
- Embed a type only when you want all its methods in your API.

### State

- No mutable package variable, and no `init`.
- Sentinel errors and constant tables are fine.

## Common Mistakes And Forbidden Patterns

- A naked return in a long function.
- An abstraction with one user.
- A design document outside the repository.

## Verification And Proof

`make verify` passes, and a reviewer can answer these questions from the diff:

- Is this the package that owns the behavior?
- Does the change export more than its callers need?
- Does each failure reach a person or a caller?
- Could a simpler type or a smaller function do the same?
