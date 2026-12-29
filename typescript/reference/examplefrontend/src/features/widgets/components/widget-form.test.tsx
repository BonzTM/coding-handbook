import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { http, HttpResponse } from "msw";
import { describe, expect, it } from "vitest";
import { problem } from "../../../mocks/handlers.js";
import { renderApp } from "../../../test/render-app.js";
import { server } from "../../../test/server.js";

async function openForm() {
  const user = userEvent.setup();
  renderApp();
  await screen.findByRole("link", { name: "Meter" });
  const submit = () =>
    user.click(screen.getByRole("button", { name: "Create widget" }));
  return { user, submit };
}

describe("create form", () => {
  it("connects an error to its field and moves the focus", async () => {
    const { submit } = await openForm();
    await submit();

    expect(screen.getByRole("alert")).toHaveTextContent(
      "Correct the highlighted fields",
    );
    expect(screen.getByLabelText("Name")).toHaveAccessibleDescription(
      "Enter a widget name",
    );
    expect(screen.getByLabelText("Name")).toHaveFocus();
  });

  it("creates a widget, then clears the form", async () => {
    const { user, submit } = await openForm();
    await user.type(screen.getByLabelText("Name"), "Valve");
    await submit();

    expect(await screen.findByRole("link", { name: "Valve" })).toBeVisible();
    expect(screen.getByLabelText("Name")).toHaveValue("");
  });

  it("keeps the idempotency key for a retry, but not for a change", async () => {
    const keys: (string | null)[] = [];
    server.use(
      http.post("*/api/widgets", ({ request }) => {
        keys.push(request.headers.get("idempotency-key"));
        return HttpResponse.error();
      }),
    );
    const { user, submit } = await openForm();
    await user.type(screen.getByLabelText("Name"), "Valve");
    for (const attempt of [1, 2]) {
      await submit();
      await waitFor(() => {
        expect(keys).toHaveLength(attempt);
      });
      await screen.findByText(/could not be created/);
    }
    await user.type(screen.getByLabelText("Name"), " 2");
    await submit();
    await waitFor(() => {
      expect(keys).toHaveLength(3);
    });

    expect(keys[0]).toBe(keys[1]);
    expect(keys[2]).not.toBe(keys[1]);
    expect(screen.getByLabelText("Name")).toHaveValue("Valve 2");
  });

  it("explains a taken name, and gives a reference for other failures", async () => {
    server.use(
      http.post(
        "*/api/widgets",
        () => problem(409, "widget_name_taken", "Widget name taken"),
        { once: true },
      ),
      http.post("*/api/widgets", () =>
        problem(500, "internal_error", "Internal error"),
      ),
    );
    const { user, submit } = await openForm();
    await user.type(screen.getByLabelText("Name"), "Meter");
    await submit();
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Use another name",
    );
    await submit();

    expect(await screen.findByText(/Reference: request-1/)).toBeVisible();
  });
});
