import {
  context,
  metrics,
  propagation,
  SpanKind,
  SpanStatusCode,
  trace,
  type Attributes,
  type Context,
} from "@opentelemetry/api";

const SCOPE = "exampleworker";

/**
 * The HTTP boundaries of the semantic conventions. The SDK default suits
 * milliseconds. Add the threshold of each latency objective.
 */
const DURATION_BOUNDARIES_S = [
  0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1, 2.5, 5, 7.5, 10,
];

/** A closed set. Never add an identifier. */
export type ProcessOutcome =
  | "applied"
  | "duplicate"
  | "ack_failed"
  | "retry"
  | "released"
  | "outage"
  | "invalid"
  | "permanent"
  | "exhausted";

export type PublishOutcome = "published" | "refused" | "dead_lettered";

export class Instruments {
  readonly #tracer = trace.getTracer(SCOPE);
  readonly #duration = metrics
    .getMeter(SCOPE)
    .createHistogram("messaging.process.duration", {
      unit: "s",
      description: "Duration of one processing attempt.",
      advice: { explicitBucketBoundaries: DURATION_BOUNDARIES_S },
    });
  readonly #processed = metrics
    .getMeter(SCOPE)
    .createCounter("widgets.events.processed", {
      unit: "{event}",
      description: "Deliveries by outcome.",
    });
  readonly #published = metrics
    .getMeter(SCOPE)
    .createCounter("widgets.events.published", {
      unit: "{event}",
      description: "Publish attempts of the outbox relay by outcome.",
    });

  /** Reports the age at each export. Alert when it grows. */
  observeQueue(oldestMessageAgeMs: () => number): void {
    metrics
      .getMeter(SCOPE)
      .createObservableGauge("widgets.queue.oldest_message_age", {
        unit: "s",
        description: "Age of the oldest message that nobody acknowledged.",
      })
      .addCallback((result) => {
        result.observe(oldestMessageAgeMs() / 1_000);
      });
  }

  /** Continues the trace of the publisher and measures the attempt. */
  async process(
    eventType: string,
    traceparent: string | undefined,
    work: () => Promise<ProcessOutcome>,
  ): Promise<void> {
    const started = performance.now();
    const attributes = {
      "messaging.operation.name": "process",
      type: eventType,
    };
    const outcome = await this.#tracer.startActiveSpan(
      `process ${eventType}`,
      { kind: SpanKind.CONSUMER, attributes },
      parentContext(traceparent),
      async (span) => {
        try {
          const result = await work();
          span.setAttribute("outcome", result);
          if (result !== "applied" && result !== "duplicate") {
            span.setAttribute("error.type", result);
            span.setStatus({ code: SpanStatusCode.ERROR });
          }
          return result;
        } finally {
          span.end();
        }
      },
    );
    const labels: Attributes = { ...attributes, outcome };
    this.#duration.record((performance.now() - started) / 1_000, labels);
    this.#processed.add(1, labels);
  }

  published(outcome: PublishOutcome): void {
    this.#published.add(1, { outcome });
  }
}

function parentContext(traceparent: string | undefined): Context {
  if (traceparent === undefined) return context.active();
  return propagation.extract(context.active(), { traceparent });
}
