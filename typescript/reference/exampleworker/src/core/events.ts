type WidgetFact = Readonly<{
  widgetId: string;
  tenantId: string;
  /** Increases with each change of the widget. It decides the order. */
  version: number;
}>;

export type WidgetEvent =
  | (WidgetFact & Readonly<{ kind: "created"; name: string }>)
  | (WidgetFact & Readonly<{ kind: "deleted" }>);

/** A domain rule rejects the event. Another attempt cannot succeed. */
export class PermanentError extends Error {
  override readonly name = "PermanentError";
}

export interface EventProcessor {
  process(event: WidgetEvent, signal: AbortSignal): Promise<void>;
}
