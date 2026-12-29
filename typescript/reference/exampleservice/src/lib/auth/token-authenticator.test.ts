import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { FakeClock } from "../../testutil/fake-clock.js";
import {
  createKey,
  IdentityProvider,
  type TokenOverrides,
} from "../../testutil/identity-provider.js";
import { readFixture } from "../../testutil/shape.js";
import { ProviderKeys } from "./provider-keys.js";
import { TokenAuthenticator } from "./token-authenticator.js";

const MINUTE_MS = 60_000;
const HOUR_MS = 60 * MINUTE_MS;
const invalid = { code: "unauthenticated" };

let provider: IdentityProvider;
let clock: FakeClock;
let keys: ProviderKeys;
let authenticator: TokenAuthenticator;

beforeEach(async () => {
  provider = await IdentityProvider.start();
  clock = new FakeClock(new Date());
  const { issuer, audience } = provider;
  const { signal } = new AbortController();
  keys = new ProviderKeys({ issuer, clock, signal });
  authenticator = new TokenAuthenticator({ issuer, audience, keys, clock });
  await keys.refresh();
});

afterEach(() => provider.stop());

const authenticate = async (overrides?: TokenOverrides) =>
  authenticator.authenticate(`Bearer ${await provider.sign(overrides)}`);

describe("TokenAuthenticator", () => {
  it("accepts the claims of the shared fixture", async () => {
    const fixture = (await readFixture("access-token-claims.json")) as object;
    const claims = {
      ...fixture,
      iss: provider.issuer,
      aud: [provider.audience, "another-service"],
    };

    await expect(authenticate({ claims })).resolves.toEqual({
      subject: "user-1",
      tenantId: "tenant-1",
      roles: new Set(["orders.reader", "orders.writer"]),
    });
  });

  it("accepts the long form of the token type", async () => {
    await expect(
      authenticate({ type: "application/at+jwt" }),
    ).resolves.toMatchObject({ subject: "user-1" });
  });

  it.each<[string, TokenOverrides]>([
    ["another issuer", { claims: { iss: "https://attacker.example.com" } }],
    ["another audience", { claims: { aud: ["another-service"] } }],
    ["an ID token", { type: "JWT" }],
    ["an expired token", { expiresAt: new Date(Date.now() - 2 * MINUTE_MS) }],
    ["no tenant", { claims: { tenant_id: undefined } }],
    ["an empty tenant", { claims: { tenant_id: "" } }],
    ["no subject", { claims: { sub: undefined } }],
    [
      "a token that is not valid yet",
      { claims: { nbf: Math.floor(Date.now() / 1_000) + 120 } },
    ],
  ])("rejects %s", async (_name, overrides) => {
    await expect(authenticate(overrides)).rejects.toMatchObject(invalid);
  });

  it("rejects a forged signature under a known key ID", async () => {
    const forged = await createKey("key-1");

    await expect(authenticate({ key: forged })).rejects.toMatchObject(invalid);
  });

  it("rejects an unsigned token", async () => {
    const encode = (value: object) =>
      Buffer.from(JSON.stringify(value)).toString("base64url");
    const token = [
      encode({ alg: "none", typ: "at+jwt" }),
      encode({ iss: provider.issuer, aud: provider.audience, sub: "user-1" }),
      "",
    ].join(".");

    await expect(
      authenticator.authenticate(`Bearer ${token}`),
    ).rejects.toMatchObject(invalid);
  });

  it.each([undefined, "", "Basic abc", "Bearer", "Bearer a b"])(
    "rejects the header %j",
    async (header) => {
      await expect(authenticator.authenticate(header)).rejects.toMatchObject(
        invalid,
      );
    },
  );
});

describe("ProviderKeys", () => {
  it("is not ready until the first load succeeds", async () => {
    const { issuer } = provider;
    const { signal } = new AbortController();
    const fresh = new ProviderKeys({ issuer, clock, signal });
    provider.available = false;

    await expect(fresh.refresh()).rejects.toThrow("503");
    expect(fresh.isLoaded()).toBe(false);
    provider.available = true;
    await fresh.refresh();
    expect(fresh.isLoaded()).toBe(true);
  });

  it("uses the cached keys for a day while the provider is down", async () => {
    const expiresAt = new Date(clock.now().getTime() + 72 * HOUR_MS);
    const header = `Bearer ${await provider.sign({ expiresAt })}`;
    provider.available = false;
    clock.advance(24 * HOUR_MS - 1);
    await expect(authenticator.authenticate(header)).resolves.toMatchObject({
      subject: "user-1",
    });
    clock.advance(1);

    await expect(authenticator.authenticate(header)).rejects.toMatchObject(
      invalid,
    );
    expect(authenticator.isReady()).toBe(false);
    provider.available = true;
    await keys.refresh();
    await expect(authenticator.authenticate(header)).resolves.toMatchObject({
      subject: "user-1",
    });
  });

  it("answers a known key while a refresh hangs", async () => {
    provider.hanging = true;
    let settled = false;
    const refresh = keys.refresh().catch(() => {
      settled = true;
    });

    await expect(authenticate()).resolves.toMatchObject({ subject: "user-1" });
    expect(settled).toBe(false);
    await provider.stop();
    await refresh;
  });

  it("rejects a withdrawn key after the next refresh", async () => {
    const withdrawn = await provider.publishKey("key-2");
    await keys.refresh();
    await expect(authenticate({ key: withdrawn })).resolves.toBeDefined();
    provider.withdrawKey("key-2");
    await keys.refresh();

    await expect(authenticate({ key: withdrawn })).rejects.toMatchObject(
      invalid,
    );
  });

  it("loads a rotated key once per minute at most", async () => {
    const rotated = await provider.publishKey("key-2");

    await expect(authenticate({ key: rotated })).rejects.toMatchObject(invalid);
    expect(provider.keySetRequests).toBe(1);
    clock.advance(MINUTE_MS);
    await expect(authenticate({ key: rotated })).resolves.toMatchObject({
      subject: "user-1",
    });
    expect(provider.keySetRequests).toBe(2);
  });

  it("limits attempts while the provider is down", async () => {
    const unknown = await createKey("unknown");
    provider.available = false;
    clock.advance(MINUTE_MS);
    await expect(authenticate({ key: unknown })).rejects.toMatchObject(invalid);
    provider.available = true;
    await expect(authenticate({ key: unknown })).rejects.toMatchObject(invalid);

    expect(provider.keySetRequests).toBe(1);
  });

  it("reads the keys from a fixed address without discovery", async () => {
    const { issuer } = provider;
    const { signal } = new AbortController();
    const fixed = new ProviderKeys({
      issuer: "https://identity.example.com",
      jwksUrl: `${issuer}/keys`,
      clock,
      signal,
    });
    await fixed.refresh();

    expect(fixed.isLoaded()).toBe(true);
  });

  it("rejects metadata that names another issuer", async () => {
    const issuer = `${provider.issuer}/`;
    const { signal } = new AbortController();

    await expect(
      new ProviderKeys({ issuer, clock, signal }).refresh(),
    ).rejects.toThrow("different issuer");
  });
});
