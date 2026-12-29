import { z } from "zod";
import type { WidgetEvent } from "../core/events.js";
import { ServiceError } from "../core/service-error.js";

export const MAX_MESSAGE_BYTES = 256 * 1_024;

// z.object drops unknown members, so an added attribute or property is safe.
const envelopeSchema = z.object({
  specversion: z.literal("1.0"),
  id: z.string().min(1).max(200),
  source: z.string().min(1).max(200),
  type: z.string().min(1).max(200),
  subject: z.string().min(1).max(200),
  time: z.iso.datetime({ offset: true }),
  datacontenttype: z.literal("application/json"),
  traceparent: z.string().max(55).optional(),
  tenantid: z.string().min(1).max(200),
  data: z.record(z.string(), z.unknown()),
});

const deletedSchema = z.object({
  widgetId: z.uuid(),
  version: z.int().positive(),
});
const createdSchema = deletedSchema.extend({
  name: z.string().min(1).max(100),
});

export type CloudEvent = z.output<typeof envelopeSchema>;

export function parseCloudEvent(body: string): CloudEvent {
  if (Buffer.byteLength(body, "utf8") > MAX_MESSAGE_BYTES) {
    throw new ServiceError("the message is too large");
  }
  return envelopeSchema.parse(JSON.parse(body));
}

/** Throws when the type is unknown or the payload does not match the type. */
export function toWidgetEvent(event: CloudEvent): WidgetEvent {
  const fact = { tenantId: event.tenantid };
  switch (event.type) {
    case "widgets.widget.created.v1":
      return { ...fact, kind: "created", ...createdSchema.parse(event.data) };
    case "widgets.widget.deleted.v1":
      return { ...fact, kind: "deleted", ...deletedSchema.parse(event.data) };
    default:
      throw new ServiceError("the event type is not supported");
  }
}
