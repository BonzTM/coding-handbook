import { expect, it } from "vitest";
import { buildTestApp } from "../testutil/http-app.js";

// Regenerate with: npm test -- src/api/openapi.test.ts -u
it("matches the published OpenAPI document", async () => {
  const { app } = await buildTestApp();
  await app.ready();
  const document = app.swagger({ yaml: true });
  await app.close();

  await expect(document).toMatchFileSnapshot("../../api/openapi.yaml");
});
