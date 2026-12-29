import { jwtVerify } from "jose";
import { z } from "zod";
import type { Principal } from "../../core/auth.js";
import type { Clock } from "../../core/clock.js";
import { unauthenticated } from "../../core/errors.js";
import type { ProviderKeys } from "./provider-keys.js";

const ALGORITHMS = ["RS256", "ES256"];
const CLOCK_TOLERANCE_SECONDS = 60;
const BEARER = /^Bearer ([A-Za-z0-9._~+/-]+=*)$/i;

const claimsSchema = z.object({
  sub: z.string().min(1),
  tenant_id: z.string().min(1),
  roles: z.array(z.string()).default([]),
});

export interface Authenticator {
  authenticate(authorization: string | undefined): Promise<Principal>;
  isReady(): boolean;
}

export type TokenAuthenticatorOptions = Readonly<{
  issuer: string;
  audience: string;
  keys: ProviderKeys;
  clock: Clock;
}>;

export class TokenAuthenticator implements Authenticator {
  readonly #options: TokenAuthenticatorOptions;

  constructor(options: TokenAuthenticatorOptions) {
    this.#options = options;
  }

  isReady(): boolean {
    return this.#options.keys.isLoaded();
  }

  async authenticate(authorization: string | undefined): Promise<Principal> {
    const token = BEARER.exec(authorization ?? "")?.[1];
    if (token === undefined) throw unauthenticated();
    try {
      return await this.#verify(token);
    } catch (error: unknown) {
      // The caller learns only that the token is not valid.
      throw unauthenticated(error);
    }
  }

  async #verify(token: string): Promise<Principal> {
    const { issuer, audience, keys, clock } = this.#options;
    const { payload } = await jwtVerify(token, keys.resolve, {
      issuer,
      audience,
      algorithms: ALGORITHMS,
      typ: "at+jwt",
      requiredClaims: ["exp", "sub", "tenant_id"],
      clockTolerance: CLOCK_TOLERANCE_SECONDS,
      currentDate: clock.now(),
    });
    const claims = claimsSchema.parse(payload);
    return {
      subject: claims.sub,
      tenantId: claims.tenant_id,
      roles: new Set(claims.roles),
    };
  }
}
