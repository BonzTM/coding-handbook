import { expect, it } from "vitest";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { renderApp } from "../test/render-app.js";

it("navigates from the list to a lazy widget detail route", async () => {
  const user = userEvent.setup();
  renderApp();

  await user.click(await screen.findByRole("link", { name: "Meter" }));

  expect(
    await screen.findByRole("heading", { name: "Meter", level: 1 }),
  ).toBeVisible();
  expect(screen.getByText("Measures throughput")).toBeVisible();
  expect(document.title).toBe("Meter | Widget administration");
});

it("loads a widget detail from a direct deep link", async () => {
  renderApp("/widgets/0197a1b2-0000-7000-8000-000000000002");

  expect(
    await screen.findByRole("heading", { name: "Gauge", level: 1 }),
  ).toBeVisible();
  expect(screen.getByText("No description")).toBeVisible();
});

it("rejects a malformed deep-link parameter without requesting it", async () => {
  renderApp("/widgets/not-a-uuid");

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "The widget address is invalid",
  );
});

it("says that an unknown page does not exist", async () => {
  renderApp("/nope");

  expect(
    await screen.findByRole("heading", { name: "Page not found" }),
  ).toBeVisible();
});
