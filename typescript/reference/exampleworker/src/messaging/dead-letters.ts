export type DeadLetterClass = "invalid" | "permanent" | "exhausted";

export type DeadLetter = Readonly<{
  messageId: string;
  body: string;
  class: DeadLetterClass;
  reason: string;
  attempts: number;
  deadLetteredAt: Date;
}>;

export interface DeadLetterStore {
  /** Keeps one letter when the same message arrives again. */
  add(letter: DeadLetter): Promise<void>;
}

export class MemoryDeadLetterStore implements DeadLetterStore {
  readonly letters: DeadLetter[] = [];

  add(letter: DeadLetter): Promise<void> {
    const known = this.letters.some(
      ({ messageId, body }) =>
        messageId === letter.messageId && body === letter.body,
    );
    if (!known) this.letters.push(letter);
    return Promise.resolve();
  }
}
