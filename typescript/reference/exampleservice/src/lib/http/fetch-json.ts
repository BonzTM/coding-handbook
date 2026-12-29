import { ServiceError } from "../../core/service-error.js";

export type FetchJsonOptions = Readonly<{
  signal: AbortSignal;
  timeoutMs: number;
  maxBytes: number;
  method?: string;
  headers?: Readonly<Record<string, string>>;
  body?: string;
}>;

/** An answer with an error status. */
export class HttpStatusError extends ServiceError {
  override readonly name = "HttpStatusError";
  readonly status: number;
  /** The raw `Retry-After` header. */
  readonly retryAfter: string | undefined;

  constructor(message: string, status: number, retryAfter?: string) {
    super(message);
    this.status = status;
    this.retryAfter = retryAfter;
  }
}

const JSON_TYPE = /^application\/(?:[\w.-]+\+)?json$/i;

/** Reads one bounded JSON document. The caller must parse the result. */
export async function fetchJson(
  url: URL,
  options: FetchJsonOptions,
): Promise<unknown> {
  const response = await fetch(url, {
    method: options.method ?? "GET",
    headers: { accept: "application/json", ...options.headers },
    body: options.body ?? null,
    redirect: "error",
    signal: AbortSignal.any([
      options.signal,
      AbortSignal.timeout(options.timeoutMs),
    ]),
  });
  if (!response.ok || response.body === null) {
    await response.body?.cancel();
    throw new HttpStatusError(
      `${url.host} returned ${String(response.status)}`,
      response.status,
      response.headers.get("retry-after") ?? undefined,
    );
  }
  const type = response.headers.get("content-type")?.split(";", 1)[0]?.trim();
  if (!JSON_TYPE.test(type ?? "")) {
    await response.body.cancel();
    throw new ServiceError(`${url.host} did not return JSON`);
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
