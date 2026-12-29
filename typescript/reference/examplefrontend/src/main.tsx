import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { AppProviders } from "./app/providers.js";
import { createQueryClient } from "./app/query-client.js";
import { createAppRouter } from "./app/router.js";
import { WidgetsApi } from "./features/widgets/api/widgets-api.js";
import { ApiClient } from "./lib/api/http-client.js";
import "./styles.css";

async function start(): Promise<void> {
  if (import.meta.env.DEV && import.meta.env.VITE_ENABLE_MSW === "true") {
    const { worker } = await import("./mocks/browser.js");
    await worker.start({ onUnhandledFrame: "bypass" });
  }
  const root = document.querySelector("#root");
  if (root === null) throw new Error("the root element is missing");
  // The browser calls only its own origin. See README.md.
  const client = new ApiClient(new URL("/api/", window.location.origin));
  createRoot(root).render(
    <StrictMode>
      <AppProviders
        api={new WidgetsApi(client)}
        queryClient={createQueryClient()}
        router={createAppRouter()}
      />
    </StrictMode>,
  );
}

start().catch((error: unknown) => {
  console.error("application startup failed", error);
});
