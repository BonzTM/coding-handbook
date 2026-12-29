# Web Applications (Server-Rendered)

HTML pages, forms, sessions and CSRF protection on the FastAPI service.

The reference service has no pages, sessions or CSRF code. Prove them in your project.

## Default Approach

A web application is [an HTTP service](http-services.md) with an HTML adapter. Use Jinja2, explicit view models and the same `core`. A single-page application needs an ADR and [the TypeScript handbook](../../typescript/README.md). [Platform security](../../platform/security.md#browsers) owns the cookie, token and CORS rules for browsers.

### Layout

```text
src/<app>/api/http/
  pages/         # page routes and form models
  templates/     # layouts, pages, partials
  static/        # CSS, images, small scripts
  sessions.py    # server-side sessions
  csrf.py        # token creation and check
```

Page routes and JSON routes are separate adapters. They share use cases, not wire models.

### Templates

- Create one `Jinja2Templates` environment. Turn on [`select_autoescape`](https://jinja.palletsprojects.com/en/stable/api/#jinja2.select_autoescape), and `StrictUndefined`, so that a missing value fails.
- Pass one typed view model. A template or filter contains no rule, query, permission check or network call.
- `|safe` and `Markup` need a security review. The content must come from the server or from a maintained allowlist sanitizer. Never use them to repair the display of a value.

### Untrusted Values

Every value from a user, a URL, the database, another service or a translation is untrusted. Escaping protects HTML text and attributes. It does not protect a script, a style, an event handler, a URL scheme or raw HTML. Do not put a value [there](https://cheatsheetseries.owasp.org/cheatsheets/Cross_Site_Scripting_Prevention_Cheat_Sheet.html#dangerous-contexts). In a script, use `textContent`, never `innerHTML`. Validation does not make HTML safe.

### Static Files

- Serve them with `StaticFiles` at one path. Put a content hash into the name and cache them as `immutable`. HTML must revalidate.
- Never store an upload there.
- A CDN needs an ADR, because it changes the content security policy, CORS and the cache rules.

### Forms

1. Bound the body, then validate it with a form model.
2. If it is invalid, render the form again with the values and the field errors. Do not redirect.
3. Check the permission again in the handler. A hidden field proves nothing.
4. After a change, answer `303 See Other`. A refresh then does not repeat the form.
5. Keep a one-time message in the session and remove it when it is shown.

`GET`, `HEAD` and `OPTIONS` never change state.

### Sessions

- The cookie contains a random identifier from `secrets`. PostgreSQL holds the session with its tokens.
- Give a session an idle limit and an absolute limit.
- Create a new identifier at login and at a change of permissions. Delete the session at logout.
- Record login, logout and each new identifier as [audit events](../../platform/security.md#audit). The identity provider does not see them.
- A session contains references, the CSRF token and small interface state. It contains no domain records.
- Do not use Starlette's `SessionMiddleware` for a login. The browser [can read its cookie](https://www.starlette.io/middleware/#sessionmiddleware), and the server cannot revoke it.

### CSRF

FastAPI has no protection. Use the [synchronizer token pattern](https://cheatsheetseries.owasp.org/cheatsheets/Cross-Site_Request_Forgery_Prevention_Cheat_Sheet.html#synchronizer-token-pattern).

1. Create a token with `secrets` when the session starts or gets a new identifier. Store it in the session.
2. Put it into a hidden field of each form, or into a request header for a script. Never put it into a URL.
3. Compare it with `hmac.compare_digest()` before the use case. Reject a missing or wrong one.

- Protect every unsafe method that a cookie authenticates, including JSON routes.
- Also check `Origin` and `Sec-Fetch-Site`. Refuse a request when a header is present and wrong. If it is absent, decide by the token alone, because some browsers and proxies do not send it. These checks and `SameSite` are additional barriers, not the protection.
- A webhook has its own authentication and one narrow exemption.

### Headers

| Header | Value for HTML |
|---|---|
| `Content-Security-Policy` | `default-src 'self'; object-src 'none'; base-uri 'self'; frame-ancestors 'none'`. Add a nonce or hash for a script that must be inline. Never add `unsafe-inline`. |
| `X-Content-Type-Options` | `nosniff` |
| `Referrer-Policy` | `strict-origin-when-cross-origin` or stricter |
| `Cache-Control` | `no-store` for private pages, otherwise revalidation |

`EnvelopeMiddleware` sets headers for JSON. Give HTML responses their own values. The HTTPS edge owns HSTS. Look at the effect on subdomains before you turn it on. A content security policy is a second barrier. It does not replace escaping.

### Error Pages

A browser gets a plain HTML page for 403, 404 and 500, with the request ID and no internal text. JSON routes keep the problem body.

## Common Mistakes And Forbidden Patterns

- HTML that is built from strings, or autoescape that is off.
- A form that answers a successful `POST` with 200.
- A permission or role in a cookie that the browser can read.
- A CSRF token in a URL, a log or a readable cookie.
- An exemption from CSRF for all JSON routes.

## Verification And Proof

```bash
uv run pytest tests/unit/api/http
make verify
```

- Render each page. A missing variable fails.
- Put a script, a quote and a `javascript:` URL into each displayed value.
- Test the 303, the cookie attributes, a new session identifier at login, logout and both expiry limits.
- Test CSRF with a correct token, no token, a wrong token, the token of another session and another origin.
- Test the headers, the cache rule of a private page and the error pages.
- Run one test through the HTTPS edge, because cookies and HSTS depend on it.

Related: [HTTP services](http-services.md), [security](../operations/security.md).
