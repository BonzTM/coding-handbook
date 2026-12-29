import { createHash } from "node:crypto";

/**
 * Hashes everything that decides the result of a write. With the body alone,
 * the same key on `/orders/2/copies` would return the answer of
 * `/orders/1/copies`.
 */
export function fingerprint(
  request: Readonly<{ params: unknown; query: unknown; body: unknown }>,
): string {
  const { params, query, body } = request;
  return createHash("sha256")
    .update(JSON.stringify([params, query, body]))
    .digest("hex");
}
