import {
  createLocalJWKSet,
  errors,
  type FlattenedJWSInput,
  type JWSHeaderParameters,
} from "jose";
import { z } from "zod";
import type { Clock } from "../../core/clock.js";
import { fetchJson } from "../http/fetch-json.js";
import { ServiceError } from "../../core/service-error.js";

const FETCH_TIMEOUT_MS = 3_000;
const MAX_DOCUMENT_BYTES = 256 * 1_024;
const REFRESH_COOLDOWN_MS = 60_000;
/** An outage may last this long. Then a withdrawn key must stop working. */
const MAX_AGE_MS = 24 * 60 * 60_000;

const metadataSchema = z.object({ issuer: z.string(), jwks_uri: z.url() });
const keySetSchema = z.object({
  keys: z
    .array(z.looseObject({ kty: z.string() }))
    .min(1)
    .max(100),
});

type KeyResolver = ReturnType<typeof createLocalJWKSet>;
type VerificationKey = Awaited<ReturnType<KeyResolver>>;

export type ProviderKeysOptions = Readonly<{
  issuer: string;
  /** Replaces discovery from the issuer. */
  jwksUrl?: string | undefined;
  clock: Clock;
  signal: AbortSignal;
}>;

/**
 * Holds the signing keys of one OpenID Connect provider. The composition calls
 * `refresh` every hour. A request with a known key never waits for the
 * provider. The cooldown applies to attempts, not to successes, so unknown key
 * IDs cannot flood the provider.
 */
export class ProviderKeys {
  readonly #options: ProviderKeysOptions;
  #resolver: KeyResolver | undefined;
  #lastAttempt = Number.NEGATIVE_INFINITY;
  #lastSuccess = Number.NEGATIVE_INFINITY;
  #pending: Promise<void> | undefined;

  constructor(options: ProviderKeysOptions) {
    this.#options = options;
  }

  /** False before the first load, and after a day without a refresh. */
  isLoaded(): boolean {
    return (
      this.#resolver !== undefined && this.#age(this.#lastSuccess) < MAX_AGE_MS
    );
  }

  /** Loads the current keys. Concurrent callers share one request. */
  refresh(): Promise<void> {
    this.#pending ??= this.#load().finally(() => {
      this.#pending = undefined;
    });
    return this.#pending;
  }

  readonly resolve = async (
    header: JWSHeaderParameters,
    token: FlattenedJWSInput,
  ): Promise<VerificationKey> => {
    try {
      return await this.#current()(header, token);
    } catch (error: unknown) {
      const unknownKey = error instanceof errors.JWKSNoMatchingKey;
      if (!unknownKey || this.#coolingDown()) throw error;
    }
    await this.refresh();
    return this.#current()(header, token);
  };

  #current(): KeyResolver {
    if (this.#resolver === undefined || !this.isLoaded()) {
      throw new errors.JWKSNoMatchingKey();
    }
    return this.#resolver;
  }

  #coolingDown(): boolean {
    return this.#age(this.#lastAttempt) < REFRESH_COOLDOWN_MS;
  }

  #age(time: number): number {
    return this.#options.clock.now().getTime() - time;
  }

  async #load(): Promise<void> {
    this.#lastAttempt = this.#options.clock.now().getTime();
    const jwksUrl = this.#options.jwksUrl ?? (await this.#discover());
    const keySet = await this.#fetch(new URL(jwksUrl));
    this.#resolver = createLocalJWKSet(keySetSchema.parse(keySet));
    this.#lastSuccess = this.#options.clock.now().getTime();
  }

  async #discover(): Promise<string> {
    const { issuer } = this.#options;
    const metadata = metadataSchema.parse(
      await this.#fetch(metadataUrl(issuer)),
    );
    if (metadata.issuer !== issuer) {
      throw new ServiceError("the provider metadata names a different issuer");
    }
    return metadata.jwks_uri;
  }

  #fetch(url: URL): Promise<unknown> {
    return fetchJson(url, {
      signal: this.#options.signal,
      timeoutMs: FETCH_TIMEOUT_MS,
      maxBytes: MAX_DOCUMENT_BYTES,
    });
  }
}

function metadataUrl(issuer: string): URL {
  const base = issuer.endsWith("/") ? issuer : `${issuer}/`;
  return new URL(".well-known/openid-configuration", base);
}
