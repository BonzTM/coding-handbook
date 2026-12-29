import { connect, createServer, type AddressInfo, type Socket } from "node:net";

/** Stands between a process and PostgreSQL, so that a test can cut the line. */
export class DatabaseProxy {
  readonly url: string;
  readonly #sockets = new Set<Socket>();
  readonly #close: () => void;
  #state: "open" | "refused" | "silent" = "open";

  private constructor(url: string, close: () => void) {
    this.url = url;
    this.#close = close;
  }

  static async start(databaseUrl: string): Promise<DatabaseProxy> {
    const target = new URL(databaseUrl);
    const server = createServer((socket) => {
      proxy.#accept(socket, Number(target.port), target.hostname);
    });
    await new Promise<void>((resolve) => {
      server.listen(0, "127.0.0.1", resolve);
    });
    const url = new URL(databaseUrl);
    url.hostname = "127.0.0.1";
    url.port = String((server.address() as AddressInfo).port);
    const proxy = new DatabaseProxy(url.href, () => server.close());
    return proxy;
  }

  /** The database is stopped: every connection ends, and no new one opens. */
  refuse(): void {
    this.#state = "refused";
    this.#destroyAll();
  }

  /** The network is broken: connections stay open, and nothing answers. */
  silence(): void {
    this.#state = "silent";
    for (const socket of this.#sockets) socket.unpipe();
  }

  restore(): void {
    this.#state = "open";
    this.#destroyAll();
  }

  stop(): void {
    this.#destroyAll();
    this.#close();
  }

  #accept(socket: Socket, port: number, host: string): void {
    this.#track(socket);
    if (this.#state === "refused") socket.destroy();
    if (this.#state !== "open") return;
    const upstream = connect(port, host);
    this.#track(upstream);
    socket.pipe(upstream).pipe(socket);
    socket.once("close", () => upstream.destroy());
    upstream.once("close", () => socket.destroy());
  }

  #track(socket: Socket): void {
    this.#sockets.add(socket);
    // The tests cut connections on purpose.
    socket.on("error", () => undefined);
    socket.once("close", () => this.#sockets.delete(socket));
  }

  #destroyAll(): void {
    for (const socket of this.#sockets) socket.destroy();
  }
}
