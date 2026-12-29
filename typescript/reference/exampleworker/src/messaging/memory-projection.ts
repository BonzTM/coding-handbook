import type {
  ProjectedWidget,
  WidgetProjection,
} from "../core/widget-projection.js";

/** Keeps the changes of one transaction apart until it commits. */
export class MemoryProjection implements WidgetProjection {
  readonly #parent: MemoryProjection | undefined;
  readonly #widgets = new Map<string, ProjectedWidget>();

  constructor(parent?: MemoryProjection) {
    this.#parent = parent;
  }

  find(
    tenantId: string,
    widgetId: string,
  ): Promise<ProjectedWidget | undefined> {
    return Promise.resolve(this.#get(JSON.stringify([tenantId, widgetId])));
  }

  save(
    tenantId: string,
    widgetId: string,
    widget: ProjectedWidget,
  ): Promise<void> {
    const key = JSON.stringify([tenantId, widgetId]);
    if ((this.#get(key)?.version ?? 0) < widget.version) {
      this.#widgets.set(key, widget);
    }
    return Promise.resolve();
  }

  commit(): void {
    const parent = this.#parent;
    if (parent === undefined) return;
    for (const [key, widget] of this.#widgets) {
      parent.#widgets.set(key, widget);
    }
  }

  #get(key: string): ProjectedWidget | undefined {
    const own = this.#widgets.get(key);
    if (own !== undefined || this.#parent === undefined) return own;
    return this.#parent.#get(key);
  }
}
