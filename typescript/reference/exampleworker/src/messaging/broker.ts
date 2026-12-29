export type OutgoingMessage = Readonly<{
  /** The broker drops a second message with the same ID. A redrive needs a new one. */
  messageId: string;
  /** The `id`, `type` and `subject` of the event. */
  id: string;
  type: string;
  /** The ordering key. Partition by it. */
  subject: string;
  body: string;
}>;

/** One delivery of a message. The consumer settles it exactly once. */
export interface Delivery {
  readonly messageId: string;
  readonly body: string;
  /** The result is durable. Removes the message. */
  ack(): Promise<void>;
  /** Delivers the message again after the delay. */
  retryAfter(delayMs: number): Promise<void>;
  /** Returns the message at once, for example when the consumer stops. */
  release(): Promise<void>;
}

/**
 * An adapter for a real broker needs TLS and verifies the server outside
 * development and test. The service refuses to start with a plaintext address or
 * with credentials in the address, because an address appears in logs and errors.
 */
export interface Broker {
  publish(message: OutgoingMessage, signal: AbortSignal): Promise<void>;
  /** Ends when the signal aborts. */
  subscribe(signal: AbortSignal): AsyncIterable<Delivery>;
  /** Age of the oldest message that waits or is in progress, or zero. */
  oldestMessageAgeMs(): number;
  isHealthy(): boolean;
  /** Rejects while the broker is unreachable or accepts no message at all. */
  check(): Promise<void>;
  close(): Promise<void>;
}
