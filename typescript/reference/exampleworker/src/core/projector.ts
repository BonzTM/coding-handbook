import type { EventProcessor, WidgetEvent } from "./events.js";

export type ProjectedWidget = Readonly<{
  name: string;
  deleted: boolean;
  version: number;
}>;

/** Keeps the latest known state of each widget. */
export class WidgetProjector implements EventProcessor {
  readonly #widgets = new Map<string, ProjectedWidget>();

  process(event: WidgetEvent, signal: AbortSignal): Promise<void> {
    return Promise.try(() => {
      signal.throwIfAborted();
      const key = keyOf(event.tenantId, event.widgetId);
      const current = this.#widgets.get(key);
      // A retry can let a newer event overtake. The older one changes nothing.
      if (current !== undefined && current.version >= event.version) return;
      this.#widgets.set(key, {
        name: event.kind === "created" ? event.name : (current?.name ?? ""),
        deleted: event.kind === "deleted",
        version: event.version,
      });
    });
  }

  get(tenantId: string, widgetId: string): ProjectedWidget | undefined {
    return this.#widgets.get(keyOf(tenantId, widgetId));
  }
}

function keyOf(tenantId: string, widgetId: string): string {
  return JSON.stringify([tenantId, widgetId]);
}
