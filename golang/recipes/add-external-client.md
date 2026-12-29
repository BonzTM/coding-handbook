# Recipe: Add External Client

Use this when the service calls another system over HTTP or gRPC. Rules: [resilience.md](../operations/resilience.md) and the [deadlines of the platform](../../platform/operations.md#deadlines).

## Files To Touch

- `internal/client/<name>/`
- `internal/core/` for the interface that the use case needs
- `internal/config/` and `.env.example` for the address and the credential
- the tests with `httptest`

## Steps

1. Define the interface in the consuming package, with domain types.
2. Create one `http.Client` for each system and reuse it. A client for each request cannot reuse a connection, and it leaks file descriptors.

   ```go
   func newHTTPClient(parallelCalls int) *http.Client {
   	transport := http.DefaultTransport.(*http.Transport).Clone()
   	transport.MaxIdleConnsPerHost = parallelCalls // the default is 2
   	transport.TLSHandshakeTimeout = attemptTimeout
   	transport.ResponseHeaderTimeout = attemptTimeout
   	return &http.Client{Transport: otelhttp.NewTransport(transport)}
   }
   ```

   With the default of 2, a busy HTTP/1.1 client opens a new connection for almost every call. The clone keeps the proxy settings and HTTP/2.
3. Limit each attempt to 3 seconds and each response to a size.
4. Decode with `encoding/json/v2`. Ignore unknown members. Map an unknown enum value to a [safe default](../foundations/data-modeling.md#enums), because the other service can add a value at any time. A Protobuf enum keeps the unknown number, so its `switch` needs a `default`.
5. Map a status to a domain error. Only the client package knows the statuses.
6. Retry a transient failure of an idempotent call, at most three attempts in total:

   ```go
   func retry(ctx context.Context, attempt func(context.Context) error) error {
   	ctx, cancel := context.WithTimeout(ctx, callTimeout) // an earlier deadline of the caller stays
   	defer cancel()
   	for n := 1; ; n++ {
   		try, cancelTry := context.WithTimeout(ctx, attemptTimeout)
   		err := attempt(try)
   		cancelTry()
   		failure, ok := errors.AsType[*transientError](err)
   		if !ok || n == maxAttempts {
   			return err
   		}
   		wait := rand.N(100*time.Millisecond<<n) + failure.retryAfter // full jitter
   		if end, _ := ctx.Deadline(); time.Until(end) <= wait {
   			return err // no attempt can start in time, so the caller gets the answer now
   		}
   		select {
   		case <-ctx.Done():
   			return err
   		case <-time.After(wait):
   		}
   	}
   }

   // transientError is a failure that another attempt can cure.
   type transientError struct {
   	cause      error
   	retryAfter time.Duration // the wait that the server asks for, or 0
   }

   func (e *transientError) Error() string { return e.cause.Error() }
   func (e *transientError) Unwrap() error { return e.cause }

   // parseRetryAfter reads seconds or a date. It returns 0 without a valid value.
   func parseRetryAfter(header string, now time.Time) time.Duration {
   	if seconds, err := strconv.ParseUint(header, 10, 31); err == nil {
   		return time.Duration(seconds) * time.Second
   	}
   	if at, err := http.ParseTime(header); err == nil {
   		return max(0, at.Sub(now))
   	}
   	return 0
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
   			return &transientError{cause: withoutURL(err)}
   		}
   		defer func() { _ = resp.Body.Close() }()
   		if resp.StatusCode != http.StatusOK {
   			return statusError(resp)
   		}
   		if err := json.UnmarshalRead(http.MaxBytesReader(nil, resp.Body, maxResponseBytes), &order); err != nil {
   			return errors.New("the answer is not the expected JSON") // the text of the decoder can quote it
   		}
   		return nil
   	})
   	return order, err
   }

   func statusError(resp *http.Response) error {
   	switch resp.StatusCode {
   	case http.StatusTooManyRequests, http.StatusBadGateway, http.StatusServiceUnavailable, http.StatusGatewayTimeout:
   		return &transientError{cause: core.ErrUnavailable, retryAfter: parseRetryAfter(resp.Header.Get("Retry-After"), time.Now())}
   	case http.StatusNotFound:
   		return core.ErrNotFound
   	default:
   		return fmt.Errorf("the order service answered %d", resp.StatusCode)
   	}
   }

   // withoutURL removes the address from an error. Its path and query can name a person.
   func withoutURL(err error) error {
   	if call, ok := errors.AsType[*url.Error](err); ok {
   		return call.Err
   	}
   	return err
   }
   ```

7. Treat a network error, 429, 502, 503 and 504 as transient. Follow `Retry-After` only when the wait ends before the deadline. Otherwise return the failure at once: an earlier attempt adds load, and a longer wait helps nobody.
8. For a write, send an `Idempotency-Key`, and use the same key for every attempt. After a timeout you do not know whether the write happened.
9. Count the calls, the retries and the exhausted retries of this dependency, with its name and the outcome as the only attributes.

## Invariants

- The context of the caller ends the call and the wait between attempts.
- No error holds the URL or the body.
- An identifier is validated before it becomes part of a path. `JoinPath` follows `..`.
- `http.DefaultClient` and `http.Get` are not used. They have no timeout.
- The address comes from the configuration, never from a request.
- You do not need to read the rest of a body before `Close`. Since Go 1.27, `Close` does it up to a limit. A body of unknown size must not be read without a limit.

## Proof

- A server that never answers: the call ends at the deadline.
- One 503 and then a 200: two attempts. A 400, a 401 and a body that is not valid JSON: one attempt and a domain error each.
- 20 parallel callers open about 20 connections for 400 calls. Count them in `Config.ConnState` of the test server.
- A response over the limit: an error.
- A response with an unknown member and an unknown enum value: the call succeeds with the safe default.
- `Retry-After: 2` with 10 seconds left: the second attempt starts after 2 seconds. `Retry-After: 60`: one attempt, and the call returns at once.
- The caller cancels during the wait: the call returns at once.

Run these in a `synctest` bubble with `httptest.NewTestServer`.
