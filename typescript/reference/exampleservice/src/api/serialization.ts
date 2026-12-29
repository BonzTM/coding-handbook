import type { StoredResponse } from "../core/widget-repository.js";
import type { Widget } from "../core/widget.js";
import { widgetResponseSchema, type WidgetResponse } from "./schemas.js";

export function encodeWidget(widget: Widget): WidgetResponse {
  return {
    id: widget.id,
    name: widget.name,
    description: widget.description,
    createdAt: widget.createdAt.toISOString(),
    updatedAt: widget.updatedAt.toISOString(),
    version: widget.version,
  };
}

export function createdResponse(widget: Widget): StoredResponse {
  return { status: 201, body: JSON.stringify(encodeWidget(widget)) };
}

export function decodeStoredWidget(response: StoredResponse): WidgetResponse {
  return widgetResponseSchema.parse(JSON.parse(response.body));
}
