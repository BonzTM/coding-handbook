import {
  isRouteErrorResponse,
  Link,
  Outlet,
  useRouteError,
} from "react-router";
import type { ReactNode } from "react";
import { RouteErrorBoundary } from "./route-error-boundary.js";

export function AppLayout(): ReactNode {
  return (
    <>
      <header>
        <nav aria-label="Main navigation">
          <Link to="/">Widget administration</Link>
        </nav>
      </header>
      <main>
        <RouteErrorBoundary>
          <Outlet />
        </RouteErrorBoundary>
      </main>
    </>
  );
}

export function RouterErrorPage(): ReactNode {
  const error = useRouteError();
  const notFound = isRouteErrorResponse(error) && error.status === 404;
  return (
    <main>
      <h1>{notFound ? "Page not found" : "Something went wrong"}</h1>
      <p role="alert">
        {notFound
          ? "The requested page does not exist."
          : "The page could not be loaded."}
      </p>
      <Link to="/">Return to widgets</Link>
    </main>
  );
}
