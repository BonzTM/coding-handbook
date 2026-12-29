export type OutgoingMessage = Readonly<{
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
