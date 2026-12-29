import type { EventProcessor, WidgetEvent } from "./events.js";
import type { WidgetProjection } from "./widget-projection.js";

/** Keeps the latest known state of each widget. */
export class WidgetProjector implements EventProcessor {
  async process(
    event: WidgetEvent,
    projection: WidgetProjection,
    signal: AbortSignal,
  ): Promise<void> {
    signal.throwIfAborted();
    const current = await projection.find(event.tenantId, event.widgetId);
    // A retry can let a newer event overtake. The older one changes nothing.
    if (current !== undefined && current.version >= event.version) return;
    await projection.save(event.tenantId, event.widgetId, {
      name: event.kind === "created" ? event.name : (current?.name ?? ""),
      deleted: event.kind === "deleted",
      version: event.version,
    });
  }
}
