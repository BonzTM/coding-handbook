# Web Apps

Defaults for server-rendered pages: templates, forms, sessions, and browser security. Everything in [http-services.md](http-services.md) still applies.

## Default Approach

Render HTML on the server with `axum` and `askama`. Add small scripts where a page needs them. Build a separate single-page application only when the interface needs rich client state. For that, use the [TypeScript handbook](../../typescript/README.md) and serve it a JSON API from Rust.

| Concern | Default |
|---|---|
| templates | `askama` with `askama_web`; checked at compile time, HTML-escaped by default |
| forms | `axum::Form` and the same `core` parsing as JSON |
| sessions | `tower-sessions` with a PostgreSQL store |
| cross-site request forgery | `tower_http::csrf::CsrfLayer` |
| static files | `tower_http::services::ServeDir` |

Rust frameworks that run in the browser, such as Leptos and Dioxus, need a decision record. They are a different architecture, not a template engine.

### Templates

```rust
#[derive(Template, WebTemplate)]
#[template(path = "widgets.html")]
struct WidgetsPage {
    names: Vec<String>,
}

async fn page() -> WidgetsPage { /* ... */ }
```

- Each page has its own struct. A missing field fails the build.
- `askama` escapes values in `.html` files. The `|safe` filter turns that off. Treat each use as a security review item.
- Escaping does not protect a value inside a `<script>` block or an unquoted attribute. Pass data to scripts through a `data-` attribute.
- Keep logic out of templates. Compute it in the struct.

### Forms

Follow Post/Redirect/Get:

1. Parse the form into a `core` command.
2. On a validation failure, render the form again with status 422, the entered values, and a message beside each field.
3. On success, redirect with status 303. A reload then repeats a `GET`.

Show a one-time message through the session. Give each form an idempotency key in a hidden field when a double submit would do harm.

### Sessions

```rust
let sessions = SessionManagerLayer::new(store)
    .with_name("__Host-session")
    .with_path("/")
    .with_secure(true)
    .with_http_only(true)
    .with_same_site(SameSite::Lax)
    .with_expiry(Expiry::OnInactivity(time::Duration::hours(8)));
```

- Keep session data on the server. The cookie carries only a random id.
- Call `session.cycle_id()` at login. It prevents session fixation.
- Call `session.flush()` at logout.
- Do not use a JSON Web Token as a session. It cannot be revoked.
- Delete expired sessions on a schedule.

### Cross-Site Request Forgery

`CsrfLayer` compares the `Sec-Fetch-Site` and `Origin` headers with the host. It rejects a cross-origin `POST`, `PUT`, `PATCH`, or `DELETE` with 403. Forms need no token.

- A `GET` handler must never change state. The layer does not check it.
- The proxy must forward `Host` and `Origin` unchanged. Otherwise the check weakens.
- Requests without either header pass, because they do not come from a current browser.

### Security Headers

Set these on every response with `SetResponseHeaderLayer`:

| Header | Value |
|---|---|
| `Content-Security-Policy` | `default-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'` |
| `X-Content-Type-Options` | `nosniff` |
| `Referrer-Policy` | `strict-origin-when-cross-origin` |
| `Strict-Transport-Security` | `max-age=31536000`, set where TLS ends |

Keep scripts and styles in files, so the policy needs no `'unsafe-inline'`. Send `Cache-Control: no-store` with pages that show personal data.

### Sign-In

Use an identity provider with OpenID Connect and the `openidconnect` crate. Set `default-features = false` and pass it your own `reqwest` client. Its defaults bring in a second crypto provider, which `deny.toml` rejects. If you must store passwords, hash them with Argon2id through the `password-auth` crate, inside `spawn_blocking`. Limit attempts per account and per address.

### Accessibility

Use semantic elements first. Give each input a label, connect each error to its field with `aria-describedby`, and keep every action reachable from the keyboard. Test with a keyboard and with an automated checker.

## Common Mistakes And Forbidden Patterns

- HTML built with `format!`.
- `|safe` on anything a user wrote.
- A session cookie without `Secure`, `HttpOnly`, or `SameSite`.
- A link that deletes something.
- A redirect to a URL taken from a query parameter without checking it.
- An error page that shows an internal message.
- `tower-sessions`' `MemoryStore` in production. Sessions vanish on restart and do not reach other replicas.

## Verification And Proof

- A test renders a page with `<script>` in a value and finds it escaped.
- A test posts with `Sec-Fetch-Site: cross-site` and gets 403.
- A test checks every cookie attribute.
- A test shows that the session id changes at login.
- An automated accessibility check passes, and one person completes the main flow with the keyboard.

## Where To Go Next

- Routes and limits: [http-services.md](http-services.md)
- Security rules: [../operations/security.md](../operations/security.md)
