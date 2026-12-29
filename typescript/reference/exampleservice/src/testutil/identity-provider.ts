import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import {
  exportJWK,
  generateKeyPair,
  SignJWT,
  type CryptoKey,
  type JWK,
} from "jose";

type SigningKey = Readonly<{ kid: string; privateKey: CryptoKey; jwk: JWK }>;

export type TokenOverrides = Readonly<{
  claims?: Readonly<Record<string, unknown>>;
  type?: string;
  expiresAt?: Date;
  key?: SigningKey;
}>;

/** An OpenID Connect provider on localhost with real keys. */
export class IdentityProvider {
  readonly audience = "widgets";
  readonly #server: Server;
  readonly #published: SigningKey[] = [];
  keySetRequests = 0;
  available = true;
  /** Accepts connections and never answers. */
  hanging = false;

  private constructor() {
    this.#server = createServer((request, response) => {
      if (this.hanging) return;
      if (!this.available) {
        response.writeHead(503).end();
        return;
      }
      const isKeySet = request.url === "/keys";
      if (isKeySet) this.keySetRequests += 1;
      const body = isKeySet
        ? { keys: this.#published.map((key) => key.jwk) }
        : { issuer: this.issuer, jwks_uri: `${this.issuer}/keys` };
      response.setHeader("content-type", "application/json");
      response.end(JSON.stringify(body));
    });
  }

  static async start(): Promise<IdentityProvider> {
    const provider = new IdentityProvider();
    await new Promise<void>((resolve) => {
      provider.#server.listen(0, "127.0.0.1", resolve);
    });
    await provider.publishKey("key-1");
    return provider;
  }

  get issuer(): string {
    const { port } = this.#server.address() as AddressInfo;
    return `http://127.0.0.1:${String(port)}`;
  }

  async publishKey(kid: string): Promise<SigningKey> {
    const key = await createKey(kid);
    this.#published.push(key);
    return key;
  }

  withdrawKey(kid: string): void {
    const index = this.#published.findIndex((key) => key.kid === kid);
    this.#published.splice(index, 1);
  }

  sign(overrides: TokenOverrides = {}): Promise<string> {
    const key = overrides.key ?? this.#published.at(-1);
    if (key === undefined) throw new Error("no signing key");
    const claims = {
      iss: this.issuer,
      aud: [this.audience],
      sub: "user-1",
      tenant_id: "tenant-1",
      roles: ["widgets.reader", "widgets.writer"],
      ...overrides.claims,
    };
    return new SignJWT(claims)
      .setProtectedHeader({
        alg: "ES256",
        kid: key.kid,
        typ: overrides.type ?? "at+jwt",
      })
      .setIssuedAt()
      .setExpirationTime(
        overrides.expiresAt ?? new Date(Date.now() + 3_600_000),
      )
      .sign(key.privateKey);
  }

  stop(): Promise<void> {
    this.#server.closeAllConnections();
    return new Promise((resolve) => {
      this.#server.close(() => {
        resolve();
      });
    });
  }
}

export async function createKey(kid: string): Promise<SigningKey> {
  const { publicKey, privateKey } = await generateKeyPair("ES256");
  const jwk = {
    ...(await exportJWK(publicKey)),
    kid,
    alg: "ES256",
    use: "sig",
  };
  return { kid, privateKey, jwk };
}
