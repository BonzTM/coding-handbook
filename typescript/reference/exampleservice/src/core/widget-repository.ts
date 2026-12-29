import type { WidgetCursor } from "./cursor.js";
import type { CreateWidget, UpdateWidget, Widget } from "./widget.js";
import type { WidgetId } from "./widget-id.js";

export type OperationOptions = Readonly<{ signal: AbortSignal }>;

export type IdempotencyClaim = Readonly<{
  subject: string;
  key: string;
  fingerprint: string;
  now: Date;
  expiresAt: Date;
}>;

/** The exact response that a replay returns. */
export type StoredResponse = Readonly<{ status: number; body: string }>;

export type CreateResult = Readonly<{
  response: StoredResponse;
  /** Absent when the response is a replay. */
  created: Widget | undefined;
}>;

export interface WidgetRepository {
  /** Claims the key, writes the widget and stores the response atomically. */
  create(
    tenantId: string,
    input: CreateWidget,
    claim: IdempotencyClaim,
    respond: (widget: Widget) => StoredResponse,
    options: OperationOptions,
  ): Promise<CreateResult>;
  get(
    tenantId: string,
    id: WidgetId,
    options: OperationOptions,
  ): Promise<Widget | undefined>;
  list(
    tenantId: string,
    cursor: WidgetCursor | undefined,
    limit: number,
    options: OperationOptions,
  ): Promise<readonly Widget[]>;
  update(
    tenantId: string,
    id: WidgetId,
    input: UpdateWidget,
    options: OperationOptions,
  ): Promise<Widget>;
  delete(
    tenantId: string,
    id: WidgetId,
    options: OperationOptions,
  ): Promise<void>;
  /** Deletes at most `limit` expired records and returns the count. */
  purgeExpiredRecords(now: Date, limit: number): Promise<number>;
  ping(): Promise<void>;
}
