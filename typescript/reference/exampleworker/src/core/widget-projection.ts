export type ProjectedWidget = Readonly<{
  name: string;
  deleted: boolean;
  version: number;
}>;

/** The stored widgets, bound to the transaction of one event. */
export interface WidgetProjection {
  find(
    tenantId: string,
    widgetId: string,
  ): Promise<ProjectedWidget | undefined>;
  /** Changes nothing when the stored version is the same or newer. */
  save(
    tenantId: string,
    widgetId: string,
    widget: ProjectedWidget,
  ): Promise<void>;
}
