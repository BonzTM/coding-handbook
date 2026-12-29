import react from "@vitejs/plugin-react";
import { loadEnv } from "vite";
import { defineConfig } from "vitest/config";

export default defineConfig(({ mode }) => {
  // These names have no VITE_ prefix, so they never reach the browser.
  const { API_TARGET, DEV_ACCESS_TOKEN } = loadEnv(mode, import.meta.dirname, [
    "API_TARGET",
    "DEV_ACCESS_TOKEN",
  ]);
  return {
    plugins: [react()],
    build: { sourcemap: false },
    server: {
      // Stands in for the backend-for-frontend: one origin, and the token
      // stays on the server side.
      proxy: {
        "/api": {
          target: API_TARGET ?? "http://localhost:8080",
          rewrite: (path) => path.replace(/^\/api/, ""),
          headers:
            DEV_ACCESS_TOKEN === undefined
              ? {}
              : { authorization: `Bearer ${DEV_ACCESS_TOKEN}` },
        },
      },
    },
    test: {
      environment: "jsdom",
      environmentOptions: { jsdom: { url: "http://localhost/" } },
      setupFiles: ["src/test/setup.ts"],
      restoreMocks: true,
      maxWorkers: 2,
    },
  };
});
