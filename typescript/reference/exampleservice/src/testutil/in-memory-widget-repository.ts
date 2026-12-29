import type { WidgetCursor } from "../core/cursor.js";
import {
  idempotencyKeyReused,
  notFound,
  versionConflict,
  widgetNameTaken,
} from "../core/errors.js";
import type {
  CreateResult,
  IdempotencyClaim,
  OperationOptions,
  StoredResponse,
  WidgetRepository,
} from "../core/widget-repository.js";
import type { CreateWidget, UpdateWidget, Widget } from "../core/widget.js";
import type { WidgetId } from "../core/widget-id.js";

type StoredRecord = Readonly<{
  fingerprint: string;
  expiresAt: Date;
  response: StoredResponse;
}>;

/** A test double. PostgreSQL behavior is proven in the integration suite. */
export class InMemoryWidgetRepository implements WidgetRepository {
  readonly #tenants = new Map<string, Map<WidgetId, Widget>>();
  readonly #records = new Map<string, StoredRecord>();

  create(
    tenantId: string,
    input: CreateWidget,
    claim: IdempotencyClaim,
    respond: (widget: Widget) => StoredResponse,
    { signal }: OperationOptions,
  ): Promise<CreateResult> {
    return Promise.try(() => {
      signal.throwIfAborted();
      const scope = JSON.stringify([tenantId, claim.subject, claim.key]);
      const prior = this.#records.get(scope);
      if (prior !== undefined && prior.expiresAt > claim.now) {
        if (prior.fingerprint !== claim.fingerprint)
          throw idempotencyKeyReused();
        return { response: prior.response, created: undefined };
      }
      this.#assertNameFree(tenantId, input.name);
      const created = { ...input, updatedAt: input.createdAt, version: 1 };
      const response = respond(created);
      this.#tenant(tenantId).set(created.id, created);
      const { fingerprint, expiresAt } = claim;
      this.#records.set(scope, { fingerprint, expiresAt, response });
      return { response, created };
    });
  }

  get(
    tenantId: string,
    id: WidgetId,
    { signal }: OperationOptions,
  ): Promise<Widget | undefined> {
    return Promise.try(() => {
      signal.throwIfAborted();
      return this.#tenant(tenantId).get(id);
    });
  }

  list(
    tenantId: string,
    cursor: WidgetCursor | undefined,
    limit: number,
    { signal }: OperationOptions,
  ): Promise<readonly Widget[]> {
    return Promise.try(() => {
      signal.throwIfAborted();
      const after = cursor === undefined ? "" : sortKey(cursor);
      return [...this.#tenant(tenantId).values()]
        .filter((widget) => sortKey(widget) > after)
        .sort((a, b) => (sortKey(a) < sortKey(b) ? -1 : 1))
        .slice(0, limit);
    });
  }

  update(
    tenantId: string,
    id: WidgetId,
    input: UpdateWidget,
    { signal }: OperationOptions,
  ): Promise<Widget> {
    return Promise.try(() => {
      signal.throwIfAborted();
      const current = this.#tenant(tenantId).get(id);
      if (current === undefined) throw notFound();
      if (current.version !== input.expectedVersion) throw versionConflict();
      if (current.name !== input.name)
        this.#assertNameFree(tenantId, input.name);
      const updated: Widget = {
        ...current,
        name: input.name,
        description: input.description,
        updatedAt: input.updatedAt,
        version: current.version + 1,
      };
      this.#tenant(tenantId).set(id, updated);
      return updated;
    });
  }

  delete(
    tenantId: string,
    id: WidgetId,
    { signal }: OperationOptions,
  ): Promise<void> {
    return Promise.try(() => {
      signal.throwIfAborted();
      if (!this.#tenant(tenantId).delete(id)) throw notFound();
    });
  }

  purgeExpiredRecords(now: Date, limit: number): Promise<number> {
    return Promise.try(() => {
      const expired = [...this.#records]
        .filter(([, record]) => record.expiresAt <= now)
        .slice(0, limit);
      for (const [scope] of expired) this.#records.delete(scope);
      return expired.length;
    });
  }

  ping(): Promise<void> {
    return Promise.try(() => {
      // Memory is always available.
    });
  }

  #tenant(tenantId: string): Map<WidgetId, Widget> {
    const existing = this.#tenants.get(tenantId);
    if (existing !== undefined) return existing;
    const created = new Map<WidgetId, Widget>();
    this.#tenants.set(tenantId, created);
    return created;
  }

  #assertNameFree(tenantId: string, name: string): void {
    const taken = this.#tenant(tenantId)
      .values()
      .some((widget) => widget.name === name);
    if (taken) throw widgetNameTaken();
  }
}

function sortKey(position: Pick<Widget, "createdAt" | "id">): string {
  return `${position.createdAt.toISOString()} ${position.id}`;
}
