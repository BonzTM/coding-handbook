# Web Applications (Server-Rendered)

What Razor Pages add to an HTTP service: HTML, cookies, forms and static files. [http-services.md](http-services.md) still applies, and so do the [browser rules](../../platform/security.md#browsers) of the platform.

## Default Approach

- Razor Pages is the default for "a web app" without more detail. For some interactivity, add HTMX and page handlers that return a partial. Every page works without JavaScript.
- Blazor needs an ADR and a specification that asks for rich state in the page.
- A single-page application is another project with its own tools. It uses the JSON API.
- One host can serve `Pages/` and `Endpoints/`. Both use the same Core.

```text
src/Orders.Api/
  Pages/
    _ViewStart.cshtml  _ViewImports.cshtml
    Shared/_Layout.cshtml  Shared/_Flash.cshtml
    Orders/Create.cshtml  Orders/Create.cshtml.cs
    Error.cshtml
  wwwroot/
```

### Pages

- `@value` encodes HTML. That is the defense against script injection. `Html.Raw` and `HtmlString` turn it off. Use them only for text that the server itself built.
- The `PageModel` has typed properties. Do not use `ViewData`. A view shows values and decides nothing.
- The build compiles the pages, so the gate finds a broken one. Keep that default.

### Forms

```csharp
public sealed class CreateModel(OrderService orders) : PageModel
{
    [BindProperty]
    public CreateOrderForm Form { get; set; } = new();

    public async Task<IActionResult> OnPostAsync(CancellationToken cancellationToken)
    {
        if (!ModelState.IsValid)
        {
            return Page(); // the input and the messages stay
        }

        var order = await orders.CreateAsync(User.RequiredCaller(), Form.ToDomain(), cancellationToken);
        TempData["Flash"] = "Order created.";
        return RedirectToPage("Details", new { id = order.Id });
    }
}
```

- Bind to a form type with attributes, never to an entity. A client could set any property of it.
- After a successful write, redirect. A reload then does not send the form again.
- `TempData` holds one short message for the next page.
- `OnGet` never changes anything. Browsers and link scanners call it without asking, and the antiforgery check does not cover it.

### Sessions

```csharp
builder.Services.AddAuthentication(CookieAuthenticationDefaults.AuthenticationScheme)
    .AddCookie(options =>
    {
        options.Cookie.Name = "__Host-orders";
        options.Cookie.SecurePolicy = CookieSecurePolicy.Always;
        options.Cookie.HttpOnly = true;
        options.Cookie.SameSite = SameSiteMode.Lax;
        options.ExpireTimeSpan = TimeSpan.FromHours(8);
    });
```

- The cookie holds an encrypted ticket with the identity. Users sign in at the identity provider (`AddOpenIdConnect`), and the tokens stay on the server.
- When a session must end at once, or the claims become too large, set an `ITicketStore`. The cookie then holds only a key, and you can delete the ticket.
- Call `SignInAsync` at sign-in and after each change of rights, and `SignOutAsync` at sign-out. An old ticket would keep the old rights. [Record each of them](../../platform/security.md#audit).
- Do not store domain data in the cookie, in `TempData` or in `ISession`. It belongs in the database.
- Several replicas share the Data Protection keys ([security.md](../operations/security.md#data-protection)). Otherwise each deployment signs everyone out and breaks open forms.

### Antiforgery

- `<form method="post">` adds the token, and Razor Pages checks it for every unsafe method. Do not turn it off.
- A webhook gets its own exception, or better a JSON endpoint with a token. Never an exception for the application.
- A Minimal API endpoint that takes a form needs `AddAntiforgery()`, `UseAntiforgery()` and the token in the form. Prefer a page.

### Static Files

- `MapStaticAssets()` compresses the files, adds a hash to the names and lets browsers keep them. Link with `~/` in the tag helpers, so that the page gets the name with the hash. Never write such a name by hand.
- An HTML page has `Cache-Control: no-cache`, and `no-store` when it shows personal data.

### Security Headers

- `SecurityHeadersMiddleware` of the reference sets the [platform headers](../../platform/http-contract.md#headers-and-limits). Add `Content-Security-Policy: default-src 'self'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'`. It is the second defense after the encoding.
- Loosen one directive at a time, with a reason. Do not allow `unsafe-inline`.
- A page of the same origin needs no CORS.

### Error Pages

The error page shows the request ID and no details. When one host has pages and JSON endpoints, each needs its own branch:

```csharp
app.UseWhen(context => context.Request.Path.StartsWithSegments("/api"), api =>
{
    api.UseExceptionHandler();
    api.UseStatusCodePages();
});
app.UseWhen(context => !context.Request.Path.StartsWithSegments("/api"), pages =>
{
    pages.UseExceptionHandler("/Error");
    pages.UseStatusCodePagesWithReExecute("/Error/{0}");
});
```

`ProblemExceptionHandler` runs in both branches. Let it return false for a path outside `/api`, or a page error becomes JSON.

## Common Mistakes And Forbidden Patterns

- `Html.Raw` on text of a user, or HTML that C# code joins.
- A `GET` that changes data.
- A cookie without `Secure`, `HttpOnly` or `SameSite`.
- Antiforgery turned off for all pages because of one webhook.
- A key ring in the container.

## Verification And Proof

- `<script>` in an input appears encoded in the page.
- A `POST` without the token gives 400.
- The cookie has the prefix and all three flags. With a ticket store, the old cookie fails after the sign-out.
- A valid form redirects. An invalid one shows its messages and keeps the input.
- An unknown path and an unhandled error give JSON under `/api`, and the error page elsewhere.
- No `OnGet` handler changes data. Check the list of handlers.
- Pages work with the keyboard and have labels. Run an accessibility check in the browser test.
- Run `pwsh ./verify.ps1`.
