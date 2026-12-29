import { requireRole, type Principal } from "./auth.js";
import type { Clock } from "./clock.js";
import type { WidgetCursor } from "./cursor.js";
import { notFound } from "./errors.js";
import type {
  CreateResult,
  OperationOptions,
  StoredResponse,
  WidgetRepository,
} from "./widget-repository.js";
import type { Widget } from "./widget.js";
import type { WidgetId } from "./widget-id.js";

export const DEFAULT_PAGE_SIZE = 20;
export const MAX_PAGE_SIZE = 100;
export const IDEMPOTENCY_TTL_MS = 24 * 60 * 60 * 1_000;

export type CreateWidgetCommand = Readonly<{
  name: string;
  description: string | null;
  idempotencyKey: string;
  fingerprint: string;
}>;

export type UpdateWidgetCommand = Readonly<{
  name: string;
  description: string | null;
  expectedVersion: number;
}>;

export type WidgetPage = Readonly<{
  items: readonly Widget[];
  nextCursor: WidgetCursor | undefined;
}>;

export type WidgetServiceOptions = Readonly<{
  repository: WidgetRepository;
  clock: Clock;
  createId: () => WidgetId;
}>;

export class WidgetService {
  readonly #options: WidgetServiceOptions;

  constructor(options: WidgetServiceOptions) {
    this.#options = options;
  }

  async create(
    principal: Principal | undefined,
    command: CreateWidgetCommand,
    respond: (widget: Widget) => StoredResponse,
    options: OperationOptions,
  ): Promise<CreateResult> {
    const actor = requireRole(principal, "widgets.writer");
    const now = this.#options.clock.now();
    const { name, description, idempotencyKey, fingerprint } = command;
    return this.#options.repository.create(
      actor.tenantId,
      { id: this.#options.createId(), name, description, createdAt: now },
      {
        subject: actor.subject,
        key: idempotencyKey,
        fingerprint,
        now,
        expiresAt: new Date(now.getTime() + IDEMPOTENCY_TTL_MS),
      },
      respond,
      options,
    );
  }

  async get(
    principal: Principal | undefined,
    id: WidgetId,
    options: OperationOptions,
  ): Promise<Widget> {
    const { tenantId } = requireRole(principal, "widgets.reader");
    const widget = await this.#options.repository.get(tenantId, id, options);
    if (widget === undefined) throw notFound();
    return widget;
  }

  async list(
    principal: Principal | undefined,
    cursor: WidgetCursor | undefined,
    requestedPageSize: number,
    options: OperationOptions,
  ): Promise<WidgetPage> {
    const { tenantId } = requireRole(principal, "widgets.reader");
    const pageSize = Math.min(requestedPageSize, MAX_PAGE_SIZE);
    const rows = await this.#options.repository.list(
      tenantId,
      cursor,
      pageSize + 1,
      options,
    );
    const items = rows.slice(0, pageSize);
    const last = items.at(-1);
    const more = rows.length > pageSize && last !== undefined;
    return {
      items,
      nextCursor: more ? { createdAt: last.createdAt, id: last.id } : undefined,
    };
  }

  async update(
    principal: Principal | undefined,
    id: WidgetId,
    command: UpdateWidgetCommand,
    options: OperationOptions,
  ): Promise<Widget> {
    const { tenantId } = requireRole(principal, "widgets.writer");
    const input = { ...command, updatedAt: this.#options.clock.now() };
    return this.#options.repository.update(tenantId, id, input, options);
  }

  async delete(
    principal: Principal | undefined,
    id: WidgetId,
    options: OperationOptions,
  ): Promise<void> {
    const { tenantId } = requireRole(principal, "widgets.writer");
    await this.#options.repository.delete(tenantId, id, options);
  }
}
