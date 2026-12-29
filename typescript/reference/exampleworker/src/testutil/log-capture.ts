import type { DestinationStream } from "pino";

export class LogCapture implements DestinationStream {
  readonly #lines: string[] = [];

  write(line: string): void {
    this.#lines.push(line);
  }

  records(): readonly Readonly<Record<string, unknown>>[] {
    return this.#lines.map(
      (line) => JSON.parse(line) as Record<string, unknown>,
    );
  }
}
