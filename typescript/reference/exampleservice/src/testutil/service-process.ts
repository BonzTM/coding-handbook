import { spawn, type ChildProcess } from "node:child_process";
import { createServer, type AddressInfo } from "node:net";
import { createInterface } from "node:readline";

type LogRecord = Readonly<Record<string, unknown>>;

/** Runs the built artifact in the way the container does. */
export class ServiceProcess {
  readonly url: string;
  readonly logs: LogRecord[] = [];
  readonly exitCode: Promise<number | null>;
  readonly #child: ChildProcess;
  readonly #waiters = new Set<() => void>();

  private constructor(port: number, env: Readonly<Record<string, string>>) {
    this.url = `http://127.0.0.1:${String(port)}`;
    const child = spawn(process.execPath, ["dist/main.js"], {
      env: { PATH: process.env.PATH, HTTP_PORT: String(port), ...env },
      stdio: ["ignore", "pipe", "inherit"],
    });
    this.#child = child;
    this.exitCode = new Promise((resolve) => {
      child.once("exit", resolve);
    });
    createInterface({ input: child.stdout }).on("line", (line) => {
      this.logs.push(JSON.parse(line) as LogRecord);
      for (const notify of this.#waiters) notify();
    });
  }

  static async start(
    env: Readonly<Record<string, string>>,
  ): Promise<ServiceProcess> {
    const service = new ServiceProcess(await freePort(), env);
    await service.logged("service started");
    return service;
  }

  /** Resolves with the first record that has this message. */
  logged(message: string): Promise<LogRecord> {
    return new Promise((resolve) => {
      const check = (): void => {
        const record = this.logs.find((entry) => entry.message === message);
        if (record === undefined) return;
        this.#waiters.delete(check);
        resolve(record);
      };
      this.#waiters.add(check);
      check();
    });
  }

  terminate(): void {
    this.#child.kill("SIGTERM");
  }

  kill(): void {
    this.#child.kill("SIGKILL");
  }
}

function freePort(): Promise<number> {
  return new Promise((resolve) => {
    const probe = createServer();
    probe.listen(0, "127.0.0.1", () => {
      const { port } = probe.address() as AddressInfo;
      probe.close(() => {
        resolve(port);
      });
    });
  });
}
