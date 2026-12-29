# Recipe: Add External Client

Use this when the service calls another system over HTTP or gRPC. Rules: [resilience.md](../operations/resilience.md) and the [deadlines of the platform](../../platform/operations.md#deadlines).

## Files To Touch

- `internal/client/<name>/`
- `internal/core/` for the interface that the use case needs
- `internal/config/` and `.env.example` for the address and the credential
- the tests with `httptest`

## Steps

1. Define the interface in the consuming package, with domain types.
2. Create one `http.Client` for each system and reuse it. Clone the default transport, and wrap it with `otelhttp.NewTransport`.
3. Limit each attempt to 3 seconds and each response to a size.
4. Decode with `encoding/json/v2`. Ignore unknown members.
5. Map a status to a domain error. Only the client package knows the statuses.
6. Retry a transient failure of an idempotent call, at most three attempts in total:

   ```go
   func retry(ctx context.Context, attempt func(context.Context) error) error {
   	for n := 1; ; n++ {
   		try, cancel := context.WithTimeout(ctx, attemptTimeout)
   		err := attempt(try)
   		cancel()
   		if err == nil || n == maxAttempts || !transient(err) || ctx.Err() != nil {
   			return err
   		}
   		select {
   		case <-ctx.Done():
   			return err
   		case <-time.After(rand.N(100 * time.Millisecond << n)): // full jitter
   		}
   	}
   }
   ```

   ```go
   func (c *Client) GetOrder(ctx context.Context, id OrderID) (Order, error) {
   	var order Order
   	err := retry(ctx, func(ctx context.Context) error {
   		req, err := http.NewRequestWithContext(ctx, http.MethodGet, c.base.JoinPath("orders", string(id)).String(), http.NoBody)
   		if err != nil {
   			return fmt.Errorf("build the request: %w", err)
   		}
   		resp, err := c.http.Do(req)
   		if err != nil {
   			return fmt.Errorf("%w: %w", errTransient, err)
   		}
   		defer func() { _ = resp.Body.Close() }()
   		if resp.StatusCode != http.StatusOK {
   			return statusError(resp.StatusCode)
   		}
   		return json.UnmarshalRead(http.MaxBytesReader(nil, resp.Body, maxResponseBytes), &order)
   	})
   	return order, err
   }
   ```

7. Treat a network error, 429, 502, 503 and 504 as transient. Obey `Retry-After` if the wait fits the deadline.
8. For a write, send an `Idempotency-Key`, and use the same key for every attempt.

## Invariants

- The context of the caller ends the call and the wait between attempts.
- An identifier is validated before it becomes part of a path. `JoinPath` follows `..`.
- `http.DefaultClient` and `http.Get` are not used. They have no timeout.
- The address comes from the configuration, never from a request.
- You do not need to read the rest of a body before `Close`. Since Go 1.27, `Close` does it up to a limit. A body of unknown size must not be read without a limit.

## Proof

- A server that never answers: the call ends at the deadline.
- One 503 and then a 200: two attempts. A 400: one attempt.
- A response over the limit: an error.
- The caller cancels during the wait: the call returns at once.

Run these in a `synctest` bubble with `httptest.NewTestServer`.
