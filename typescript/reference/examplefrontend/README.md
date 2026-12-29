# examplefrontend

A React application for the widgets of [exampleservice](../exampleservice/).

**The API that it calls stands in for a backend-for-frontend.** The browser calls only its own origin, below `/api/`. In production, a backend-for-frontend answers there. It holds the tokens and gives the browser a session cookie, as the [browser rules](../../../platform/security.md#browsers) say. This repository has no reference for it. In development, the Vite proxy takes its place: it removes `/api` and adds a token on the server side.

## What It Shows

- Routes with lazy loading, error boundaries, page titles and direct links.
- TanStack Query for server state: cursor pages, precise invalidation, and a delete that rolls back.
- One API client with a time limit, cancellation, a size limit and tolerant Zod parsing.
- A form with connected errors, focus on the first invalid field, and one idempotency key for each set of values.
- Tests by role and name, MSW for the API, and one test against a real Vite server.

## Run It

With mock data and no backend:

```bash
npm ci
VITE_ENABLE_MSW=true npm run dev
```

With the service: start its [compose stack](../exampleservice/README.md#run-it), get a token as described there, then:

```bash
cp .env.example .env.local    # set DEV_ACCESS_TOKEN
npm run dev
```

After an MSW upgrade, run `npx msw init public --save`.

## Configuration

| Key                | Read by    | Meaning                                                          |
| ------------------ | ---------- | ---------------------------------------------------------------- |
| `API_TARGET`       | dev server | the service behind the proxy, `http://localhost:8080` by default |
| `DEV_ACCESS_TOKEN` | dev server | the token that the proxy adds. It never reaches the browser.     |
| `VITE_ENABLE_MSW`  | browser    | `true` answers API calls with the test handlers                  |

A `VITE_` value is public.

## Verify And Deliver

```bash
npm run verify
```

`npm run build` writes `dist/`. [Deployment](../../operations/deployment.md#frontend) says how to serve it.
