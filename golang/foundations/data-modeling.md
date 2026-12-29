# Data Modeling

How to choose types that make a wrong value hard to write.

## Default Approach

### Enums

```go
type Status string

const (
	StatusPending Status = "pending"
	StatusShipped Status = "shipped"
)

// ParseStatus is the only way from outside text to a Status.
func ParseStatus(text string) (Status, error) {
	switch s := Status(text); s {
	case StatusPending, StatusShipped:
		return s, nil
	default:
		return "", fmt.Errorf("unknown status %q", text)
	}
}
```

- Use a string type for a value that leaves the process. A number in a log or a row has no meaning, and a new constant in the middle changes the old rows.
- Use `iota` only for a value that stays in memory. A missing number decodes to 0, and 0 is the first valid state of an `iota` enum.
- If a number must be stored, give each constant an explicit value.
- The zero value means "not set" and is never valid input.
- The linter reports a `switch` that misses a constant.
- **Refuse an unknown value in a request. Accept it in a response or event of another service,** because that service can [add a value](../../platform/http-contract.md#versions-and-compatibility) before you know it. Map it to a safe default, on which the code does nothing that it cannot undo:

  ```go
  // StatusUnknown is a value that this version does not know. ParseStatus refuses it.
  const StatusUnknown Status = "unknown"

  func statusFromResponse(text string) Status {
  	status, err := ParseStatus(text)
  	if err != nil {
  		return StatusUnknown
  	}
  	return status
  }
  ```

### Identifiers

- The server creates identifiers with `uuid.NewV7()` from the standard library. They sort by time, so inserts stay at the end of an index.
- Store them as the `uuid` type of PostgreSQL.
- Define a type for an identifier, `type OrderID string`, when a function takes two of them.
- Never show a sequential number to a client. It can be enumerated, and it tells the volume of your business.
- Accept an identifier from a client only when the client owns it, for example the key of another system. Then store it in its own column, with a unique key on tenant and client identifier. A second create gives a conflict and not a second row.

### Optional Values

| Model | When |
|---|---|
| zero value | "absent" and "zero" mean the same |
| pointer | they differ, for example in a partial update |
| `(value, bool)` | a function looks something up |
| `sql.Null[T]` | inside `internal/db` only |

Do not make every field a pointer.

### Zero Values And Constructors

A type works with its zero value, like `sync.Mutex`, or it has a constructor that validates and unexported fields. A type that compiles and then behaves wrongly is not acceptable.

### Slices And Maps

- Copy a slice or a map that you store or return, with `slices.Clone` or `maps.Clone`. Otherwise the caller changes your state.
- `append` can write into the array of another slice. Limit the capacity of a part that you hand out: `s[a:b:b]`. The next `append` then allocates.
- Map order is random. Sort the keys: `slices.Sorted(maps.Keys(m))`.
- Check a length from untrusted input before you allocate for it.

## Common Mistakes And Forbidden Patterns

- Three `string` parameters in a row.
- An enum from the wire without a check.
- A struct that a caller must fill in a certain order.
- A type with a mutex that is passed by value.

## Verification And Proof

- A test proves that a request with an unknown enum value is refused, and that a response with one gives the safe default.
- `make race` covers code that shares a slice or a map.
