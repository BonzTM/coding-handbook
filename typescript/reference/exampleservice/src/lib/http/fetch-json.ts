import { ServiceError } from "../../core/service-error.js";

export type FetchJsonOptions = Readonly<{
  signal: AbortSignal;
  timeoutMs: number;
  maxBytes: number;
}>;

/** Reads one bounded JSON document. The caller must parse the result. */
export async function fetchJson(
  url: URL,
  options: FetchJsonOptions,
): Promise<unknown> {
  const response = await fetch(url, {
    headers: { accept: "application/json" },
    redirect: "error",
    signal: AbortSignal.any([
      options.signal,
      AbortSignal.timeout(options.timeoutMs),
    ]),
  });
  if (!response.ok || response.body === null) {
    await response.body?.cancel();
    throw new ServiceError(`${url.host} returned ${String(response.status)}`);
  }
  const text = await readBounded(response.body, options.maxBytes);
  return JSON.parse(text) as unknown;
}

async function readBounded(
  body: ReadableStream<Uint8Array>,
  maxBytes: number,
): Promise<string> {
  const chunks: Uint8Array[] = [];
  let size = 0;
  for await (const chunk of body) {
    size += chunk.byteLength;
    if (size > maxBytes) throw new ServiceError("response is too large");
    chunks.push(chunk);
  }
  return Buffer.concat(chunks).toString("utf8");
}
