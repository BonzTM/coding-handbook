export type DeadLetterClass = "invalid" | "permanent" | "exhausted";

export type DeadLetter = Readonly<{
  /** Undefined for an outbox message that the broker refused. */
  consumer: string | undefined;
  messageId: string;
  body: string;
  class: DeadLetterClass;
  reason: string;
  attempts: number;
  deadLetteredAt: Date;
}>;

export interface DeadLetterStore {
  /** Keeps one letter for each consumer when the same message arrives again. */
  add(letter: DeadLetter): Promise<void>;
}

export class MemoryDeadLetterStore implements DeadLetterStore {
  readonly letters: DeadLetter[] = [];

  add(letter: DeadLetter): Promise<void> {
    const known = this.letters.some(
      ({ consumer, messageId }) =>
        consumer === letter.consumer && messageId === letter.messageId,
    );
    if (!known) this.letters.push(letter);
    return Promise.resolve();
  }
}
