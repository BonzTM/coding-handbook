import type { ApiClient } from "../../../lib/api/http-client.js";
import {
  widgetPageSchema,
  widgetSchema,
  type CreateWidgetInput,
  type Widget,
  type WidgetPage,
} from "./widget-schemas.js";

export class WidgetsApi {
  readonly #client: ApiClient;

  constructor(client: ApiClient) {
    this.#client = client;
  }

  list(cursor: string | null, signal: AbortSignal): Promise<WidgetPage> {
    const query = cursor === null ? "" : `?${new URLSearchParams({ cursor })}`;
    return this.#client.requestJson(`widgets${query}`, widgetPageSchema, {
      signal,
    });
  }

  get(id: string, signal: AbortSignal): Promise<Widget> {
    return this.#client.requestJson(
      `widgets/${encodeURIComponent(id)}`,
      widgetSchema,
      { signal },
    );
  }

  create({ idempotencyKey, ...body }: CreateWidgetInput): Promise<Widget> {
    return this.#client.requestJson("widgets", widgetSchema, {
      method: "POST",
      headers: { "idempotency-key": idempotencyKey },
      body,
    });
  }

  delete(id: string): Promise<void> {
    return this.#client.requestEmpty(`widgets/${encodeURIComponent(id)}`, {
      method: "DELETE",
    });
  }
}
