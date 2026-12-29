import type { WidgetId } from "./widget-id.js";

export type Widget = Readonly<{
  id: WidgetId;
  name: string;
  description: string | null;
  createdAt: Date;
  updatedAt: Date;
  version: number;
}>;

export type CreateWidget = Readonly<{
  id: WidgetId;
  name: string;
  description: string | null;
  createdAt: Date;
}>;

export type UpdateWidget = Readonly<{
  name: string;
  description: string | null;
  expectedVersion: number;
  updatedAt: Date;
}>;
