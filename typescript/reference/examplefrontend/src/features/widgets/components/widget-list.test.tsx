import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { http, HttpResponse } from "msw";
import { describe, expect, it } from "vitest";
import { problem } from "../../../mocks/handlers.js";
import { renderApp } from "../../../test/render-app.js";
import { server } from "../../../test/server.js";

const meter = {
  id: "0197a1b2-0000-7000-8000-000000000001",
  name: "Meter",
  description: "Measures throughput",
  createdAt: "2026-08-09T12:00:00.000Z",
  updatedAt: "2026-08-09T12:00:00.000Z",
  version: 1,
};

async function openList() {
  const user = userEvent.setup();
  renderApp();
  await screen.findByRole("link", { name: "Meter" });
  return user;
}

describe("widget list", () => {
  it("shows progress, then links", async () => {
    renderApp();

    expect(screen.getByRole("status")).toHaveTextContent("Loading widgets");
    expect(await screen.findByRole("link", { name: "Meter" })).toBeVisible();
    expect(screen.getByRole("link", { name: "Gauge" })).toBeVisible();
  });

  it("shows a recoverable error", async () => {
    server.use(
      http.get("*/api/widgets", () =>
        problem(503, "dependency_unavailable", "Dependency unavailable"),
      ),
    );
    renderApp();

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Widgets could not be loaded",
    );
    expect(screen.getByRole("button", { name: "Retry" })).toBeEnabled();
  });

  it("loads the next page with the cursor", async () => {
    const cursors: (string | null)[] = [];
    server.use(
      http.get("*/api/widgets", ({ request }) => {
        const cursor = new URL(request.url).searchParams.get("cursor");
        cursors.push(cursor);
        const second = {
          ...meter,
          id: "0197a1b2-0000-7000-8000-000000000002",
          name: "Gauge",
        };
        return HttpResponse.json(
          cursor === null
            ? { items: [meter], nextCursor: "page-two" }
            : { items: [second], nextCursor: null },
        );
      }),
    );
    const user = await openList();
    await user.click(screen.getByRole("button", { name: "Load more" }));

    expect(await screen.findByRole("link", { name: "Gauge" })).toBeVisible();
    expect(cursors).toEqual([null, "page-two"]);
    expect(screen.queryByRole("button", { name: "Load more" })).toBeNull();
  });

  it("removes a deleted widget", async () => {
    const user = await openList();
    await user.click(screen.getByRole("button", { name: "Delete Meter" }));

    await waitFor(() => {
      expect(screen.queryByRole("link", { name: "Meter" })).toBeNull();
    });
  });
});
