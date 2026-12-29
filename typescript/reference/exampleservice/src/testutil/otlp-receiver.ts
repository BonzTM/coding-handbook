import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { json } from "node:stream/consumers";

/** Stores the OTLP/HTTP JSON payloads that a process exports. */
export class OtlpReceiver {
  readonly #server: Server;
  readonly #payloads: string[] = [];

  private constructor() {
    this.#server = createServer((request, response) => {
      void json(request).then((body) => {
        this.#payloads.push(`${request.url ?? ""} ${JSON.stringify(body)}`);
        response.setHeader("content-type", "application/json");
        response.end("{}");
      });
    });
  }

  static async start(): Promise<OtlpReceiver> {
    const receiver = new OtlpReceiver();
    await new Promise<void>((resolve) => {
      receiver.#server.listen(0, "127.0.0.1", resolve);
    });
    return receiver;
  }

  get endpoint(): string {
    const { port } = this.#server.address() as AddressInfo;
    return `http://127.0.0.1:${String(port)}`;
  }

  received(path: "/v1/traces" | "/v1/metrics"): string {
    return this.#payloads.filter((entry) => entry.startsWith(path)).join("\n");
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
