import { createHash } from "node:crypto";
import rateLimit from "@fastify/rate-limit";
import type { FastifyReply, FastifyRequest } from "fastify";
import type {
  FastifyPluginAsyncZod,
  FastifyPluginCallbackZod,
} from "fastify-type-provider-zod";
import { z } from "zod";
import { decodeCursor, encodeCursor } from "../core/cursor.js";
import { AppError } from "../core/errors.js";
import type { StoredResponse } from "../core/widget-repository.js";
import type { WidgetService } from "../core/widget-service.js";
import { parseWidgetId } from "../core/widget-id.js";
import type { Authenticator } from "../lib/auth/token-authenticator.js";
import type { AuditEvent, AuditSink } from "../telemetry/audit.js";
import type { Instruments } from "../telemetry/instruments.js";
import {
  createWidgetBodySchema,
  createWidgetHeadersSchema,
  listWidgetsQuerySchema,
  problemResponse,
  updateWidgetBodySchema,
  widgetIdParamsSchema,
  widgetPageResponseSchema,
  widgetResponseSchema,
} from "./schemas.js";
import { createdResponse, encodeWidget } from "./serialization.js";

export type WidgetRoutesOptions = Readonly<{
  widgets: WidgetService;
  authenticator: Authenticator;
  audit: AuditSink;
  instruments: Instruments;
  rateLimitPerMinute: number;
  /** Aborts when the shutdown budget for running requests ends. */
  cancelSignal: AbortSignal;
}>;

type WidgetPlugin = FastifyPluginCallbackZod<WidgetRoutesOptions>;

export const widgetRoutes: FastifyPluginAsyncZod<WidgetRoutesOptions> = async (
  app,
  options,
) => {
  app.addHook("onRequest", async (request) => {
    request.principal = await options.authenticator.authenticate(
      request.headers.authorization,
    );
  });
  await app.register(rateLimit, {
    max: options.rateLimitPerMinute,
    timeWindow: "1 minute",
    keyGenerator: ({ principal }) =>
      JSON.stringify([principal?.tenantId, principal?.subject]),
    errorResponseBuilder: () =>
      new AppError("rate_limited", "Too many requests. Try again later."),
  });
  await app.register(createRoute, options);
  await app.register(readRoutes, options);
  await app.register(changeRoutes, options);
};

const createRoute: WidgetPlugin = (app, options, done) => {
  app.post(
    "/widgets",
    {
      schema: {
        operationId: "createWidget",
        headers: createWidgetHeadersSchema,
        body: createWidgetBodySchema,
        response: { 201: widgetResponseSchema, default: problemResponse },
      },
    },
    async (request, reply) => {
      const command = {
        ...request.body,
        idempotencyKey: request.headers["idempotency-key"],
        fingerprint: fingerprint(request.body),
      };
      const result = await options.instruments.idempotentWrite(() =>
        audited(options, request, "widget.create", async () => {
          const value = await options.widgets.create(
            request.principal,
            command,
            createdResponse,
            operation(request, options),
          );
          return { value, changed: value.created?.id };
        }),
      );
      if (result.created === undefined) {
        void reply.header("idempotency-replayed", "true");
      }
      return sendStored(reply, result.response);
    },
  );
  done();
};

/**
 * Sends the stored text without a parse. The current schema can require a
 * property that an older record does not have.
 */
function sendStored(reply: FastifyReply, { status, body }: StoredResponse) {
  return reply.code(status).type("application/json; charset=utf-8").send(body);
}

const readRoutes: WidgetPlugin = (app, options, done) => {
  app.get(
    "/widgets",
    {
      schema: {
        operationId: "listWidgets",
        querystring: listWidgetsQuerySchema,
        response: { 200: widgetPageResponseSchema, default: problemResponse },
      },
    },
    async (request) => {
      const { cursor, pageSize } = request.query;
      const page = await options.widgets.list(
        request.principal,
        cursor === undefined ? undefined : decodeCursor(cursor),
        pageSize,
        operation(request, options),
      );
      const next = page.nextCursor;
      return {
        items: page.items.map(encodeWidget),
        nextCursor: next === undefined ? null : encodeCursor(next),
      };
    },
  );
  app.get(
    "/widgets/:id",
    {
      schema: {
        operationId: "getWidget",
        params: widgetIdParamsSchema,
        response: { 200: widgetResponseSchema, default: problemResponse },
      },
    },
    async (request) =>
      encodeWidget(
        await options.widgets.get(
          request.principal,
          parseWidgetId(request.params.id),
          operation(request, options),
        ),
      ),
  );
  done();
};

const changeRoutes: WidgetPlugin = (app, options, done) => {
  app.put(
    "/widgets/:id",
    {
      schema: {
        operationId: "updateWidget",
        params: widgetIdParamsSchema,
        body: updateWidgetBodySchema,
        response: { 200: widgetResponseSchema, default: problemResponse },
      },
    },
    async (request) => {
      const id = parseWidgetId(request.params.id);
      const widget = await audited(
        options,
        request,
        "widget.update",
        async () => ({
          value: await options.widgets.update(
            request.principal,
            id,
            request.body,
            operation(request, options),
          ),
          changed: id,
        }),
      );
      return encodeWidget(widget);
    },
  );
  app.delete(
    "/widgets/:id",
    {
      schema: {
        operationId: "deleteWidget",
        params: widgetIdParamsSchema,
        response: { 204: z.undefined(), default: problemResponse },
      },
    },
    async (request, reply) => {
      const id = parseWidgetId(request.params.id);
      await audited(options, request, "widget.delete", async () => {
        await options.widgets.delete(
          request.principal,
          id,
          operation(request, options),
        );
        return { value: undefined, changed: id };
      });
      return reply.code(204).send();
    },
  );
  done();
};

/** Ends on client disconnect, request deadline or forced shutdown. */
function operation(request: FastifyRequest, options: WidgetRoutesOptions) {
  return {
    signal: AbortSignal.any([request.cancellation, options.cancelSignal]),
  };
}

function fingerprint(body: unknown): string {
  return createHash("sha256").update(JSON.stringify(body)).digest("hex");
}

/** Records a write as success, or as unknown when its result was lost. */
async function audited<T>(
  options: WidgetRoutesOptions,
  request: FastifyRequest,
  action: AuditEvent["action"],
  write: () => Promise<Readonly<{ value: T; changed: string | undefined }>>,
): Promise<T> {
  const emit = (resource: string, result: AuditEvent["result"]): void => {
    options.audit.emit({
      source: request.ip,
      actor: request.principal?.subject ?? "anonymous",
      tenant: request.principal?.tenantId ?? "unknown",
      action,
      resource,
      result,
      requestId: request.id,
    });
  };
  try {
    const { value, changed } = await write();
    if (changed !== undefined) emit(changed, "success");
    return value;
  } catch (error: unknown) {
    if (error instanceof AppError && error.outcomeUnknown) {
      emit(request.url.split("?")[0] ?? "unknown", "unknown");
    }
    throw error;
  }
}
