import { describe, expect, it } from "vitest";
import { ConfigError, loadConfig } from "./index.js";

const secure = {
  DATABASE_URL: "postgres://app:app@database:5432/app?sslmode=verify-full",
  AUTH_ISSUER: "https://identity.example.com",
  AUTH_AUDIENCE: "widgets",
};

describe("loadConfig", () => {
  it("defaults to production with authentication on", () => {
    const config = loadConfig(secure);

    expect(config.environment).toBe("production");
    expect(config.http.port).toBe(8080);
    expect(config.auth).toEqual({
      enabled: true,
      issuer: "https://identity.example.com",
      audience: "widgets",
    });
    expect(Object.isFrozen(config)).toBe(true);
  });

  it.each([
    ["no environment", {}],
    ["production", { APP_ENV: "production" }],
    ["staging", { APP_ENV: "staging" }],
  ])("refuses to start without authentication in %s", (_name, extra) => {
    expect(() =>
      loadConfig({ ...secure, ...extra, AUTH_ENABLED: "false" }),
    ).toThrow(/AUTH_ENABLED cannot be false outside development/);
  });

  it("allows authentication to be off in development only by request", () => {
    const development = {
      APP_ENV: "development",
      DATABASE_URL: secure.DATABASE_URL,
    };

    expect(() => loadConfig(development)).toThrow(/AUTH_ISSUER is required/);
    expect(loadConfig({ ...development, AUTH_ENABLED: "false" }).auth).toEqual({
      enabled: false,
    });
  });

  it.each([
    [{ DATABASE_URL: undefined }],
    [{ HTTP_PORT: "12x" }],
    [{ HTTP_PORT: "70000" }],
    [{ AUTH_ISSUER: "http://identity.example.com" }],
    [{ AUTH_JWKS_URL: "http://identity.example.com/keys" }],
    [{ DRAIN_DELAY_MS: "10000", IN_FLIGHT_TIMEOUT_MS: "20000" }],
  ])("rejects %j", (override) => {
    expect(() => loadConfig({ ...secure, ...override })).toThrow(ConfigError);
  });

  it.each([
    "",
    "?sslmode=require",
    "?sslmode=no-verify",
    "?sslmode=verify-full&sslmode=disable",
    "?sslmode=verify-full&ssl=false",
  ])("refuses a database connection without verified TLS: %j", (query) => {
    const url = `postgres://app:app@database:5432/app${query}`;

    expect(() => loadConfig({ ...secure, DATABASE_URL: url })).toThrow(
      /DATABASE_URL needs sslmode=verify-full/,
    );
    expect(
      loadConfig({ ...secure, APP_ENV: "development", DATABASE_URL: url })
        .database.url,
    ).toBe(url);
  });

  it.each(["*", "true", "0.0.0.0/0", "::/0", "10.0.0.0/33", "proxy.internal"])(
    "refuses the trusted proxy %j",
    (HTTP_TRUSTED_PROXIES) => {
      expect(() => loadConfig({ ...secure, HTTP_TRUSTED_PROXIES })).toThrow(
        /HTTP_TRUSTED_PROXIES must list addresses or networks/,
      );
    },
  );

  it("reads the trusted proxies as a list", () => {
    const { http } = loadConfig({
      ...secure,
      HTTP_TRUSTED_PROXIES: "10.0.0.0/8, 2001:db8::/32,192.0.2.7",
    });

    expect(http.trustedProxies).toEqual([
      "10.0.0.0/8",
      "2001:db8::/32",
      "192.0.2.7",
    ]);
  });

  it("never puts a rejected value in the message", () => {
    const load = (): string => {
      try {
        loadConfig({ ...secure, DATABASE_URL: "mysql://root:hunter2@db/app" });
        return "";
      } catch (error: unknown) {
        return String(error);
      }
    };

    expect(load()).toContain("DATABASE_URL");
    expect(load()).not.toContain("hunter2");
  });
});
