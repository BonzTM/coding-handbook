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
  add(letter: DeadLetter): Promise<void>;
}

export class MemoryDeadLetterStore implements DeadLetterStore {
  readonly letters: DeadLetter[] = [];

  add(letter: DeadLetter): Promise<void> {
    this.letters.push(letter);
    return Promise.resolve();
  }
}
