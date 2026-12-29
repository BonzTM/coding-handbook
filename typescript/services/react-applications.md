# React Applications

Accessible, testable browser applications with React and Vite. The worked example is [examplefrontend](../reference/examplefrontend/).

## Default Approach

Use function components, Vite, React Router, semantic HTML and one folder for each feature.

### Shape

- Composition creates the router, the `QueryClient`, the error boundaries, the telemetry and the API client.
- Routes and components stay thin. Parsing, network policy and complex decisions live outside JSX.
- Another framework, server rendering, or a second router, build tool, component library or state store needs an [ADR](../../platform/process/decision-records.md).

### Components And Hooks

- A component takes readonly props and reports the intent of the user through a typed callback, for example `onSelect: () => void`.
- Extract a hook when it owns reusable state, not to shorten a component.
- An effect synchronizes with an external system. It does not compute a derived value, handle an event or fetch server state.
- An effect returns its cleanup for each subscription, timer, observer and request:

```tsx
useEffect(() => {
  const markOnline = () => {
    setOnline(true);
  };
  window.addEventListener("online", markOnline);
  return () => {
    window.removeEventListener("online", markOnline);
  };
}, []);
```

- Strict Mode runs an effect twice in development. It must not cause an irreversible action.
- Context is for a narrow value that rarely changes.

### Routing

See [router.tsx](../reference/examplefrontend/src/app/router.tsx).

- Each route has a loading and an error state. Load a page lazily.
- A direct link works without earlier navigation. The API lives below `/api/`, and every other path returns the application.
- Show a not-found page and a forbidden page. A route guard is not authorization. The server decides.
- After navigation, set the page title and move the focus. Never navigate during a render.

### Forms

See [widget-form.tsx](../reference/examplefrontend/src/features/widgets/components/widget-form.tsx).

- Start with native form elements. Parse the values with Zod.
- Show each error beside its control. Move the focus to the first invalid control or to a summary. Keep the input.
- Show the pending state in place, and the safe text of a server problem.
- A disabled button only helps the user. The [idempotency key](frontend-data-and-state.md#mutations) prevents the duplicate.

### Accessibility

An accessibility finding blocks the merge.

- Use semantic elements, labels, names, keyboard support, a visible focus, enough contrast and status messages. A clickable `div` is not a button.
- Add no ARIA where native HTML has the meaning.
- Use a proven pattern for a dialog, a menu and focus.

### Error Boundaries And Suspense

- Put a boundary around each route or region that can recover, and one around the application. React needs a class for it. Copy [route-error-boundary.tsx](../reference/examplefrontend/src/app/route-error-boundary.tsx).
- Report the error once, with safe context, and offer an action. Never show a stack or a raw dependency error.
- Put `Suspense` inside the boundary, and use it only with a loader that supports it. The fallback has `role="status"` and does not move the layout.

### Assets And Security

- Set the cache headers and the CSP where the HTML is served. See [deployment](../operations/deployment.md#frontend).
- `VITE_*` values are public.
- Avoid raw HTML. If the product needs it, sanitize it in one adapter and test XSS payloads.

## Common Mistakes And Forbidden Patterns

- `fetch` in a component instead of TanStack Query.
- An `isMounted` flag instead of an abort.
- A test ID instead of an accessible name.

## Verification And Proof

- Component tests use the keyboard and accessible names. See [testing.md](../quality/testing.md#react).
- Hook tests cover a rerender, a changed dependency, the cleanup and the abort.
- Route tests cover navigation, a direct link, not-found, forbidden, lazy loading and the error boundary.
- A test requests a page address from a real Vite server and gets HTML. A memory router cannot prove this.
- Form tests cover validation, a server rejection, focus, a second submission and a double click.
- The production build loads under its base path and contains no secret.

Related: [frontend data and state](frontend-data-and-state.md) and [linting](../quality/linting.md#react).
