import { z } from "zod";
import { invalidCursor } from "./errors.js";
import { parseWidgetId, type WidgetId } from "./widget-id.js";

const cursorSchema = z.strictObject({
  createdAt: z.iso.datetime(),
  id: z.uuid(),
});

export type WidgetCursor = Readonly<{ createdAt: Date; id: WidgetId }>;

export function encodeCursor(cursor: WidgetCursor): string {
  const wire = { createdAt: cursor.createdAt.toISOString(), id: cursor.id };
  return Buffer.from(JSON.stringify(wire), "utf8").toString("base64url");
}

export function decodeCursor(token: string): WidgetCursor {
  try {
    const input: unknown = JSON.parse(
      Buffer.from(token, "base64url").toString("utf8"),
    );
    const wire = cursorSchema.parse(input);
    return { createdAt: new Date(wire.createdAt), id: parseWidgetId(wire.id) };
  } catch (error: unknown) {
    throw invalidCursor(error);
  }
}
