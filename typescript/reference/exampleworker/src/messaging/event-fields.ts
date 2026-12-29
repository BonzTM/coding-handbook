type EventIdentity = Readonly<{ id: string; type: string; subject: string }>;

/** Belongs on every log record about one event, and never in a metric. */
export function eventFields({ id, type, subject }: EventIdentity) {
  return { event_id: id, event_type: type, event_subject: subject };
}
