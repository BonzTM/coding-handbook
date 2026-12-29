import { z } from "zod";

/**
 * Reads an enum that another service owns. A value that this version does not
 * know becomes the fallback. `z.enum` would reject the complete document.
 */
export function tolerantEnum<
  const Known extends string,
  const Fallback extends string,
>(known: readonly Known[], fallback: Fallback) {
  return z
    .string()
    .transform(
      (value): Known | Fallback =>
        known.find((candidate) => candidate === value) ?? fallback,
    );
}
