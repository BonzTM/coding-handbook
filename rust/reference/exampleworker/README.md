# exampleworker

A complete event worker. It consumes widget events, relays an outbox, and shows what happens when something fails.

## Run It

```bash
make run
```

The broker and the storage live in memory. One demo event passes through the outbox, the broker, and the consumer. Look for `event applied` in the log. Stop the process with Ctrl+C.

## Verify

```bash
make verify
```

## Map

| Path | Responsibility | Rules |
|---|---|---|
| `crates/core/src/event.rs` | events and their rules | [foundations/data-modeling.md](../../foundations/data-modeling.md) |
| `crates/core/src/projection.rs` | the storage trait: record the id and apply the change in one step | [services/eventing-and-messaging.md](../../services/eventing-and-messaging.md) |
| `crates/core/src/backoff.rs` | retry delays as a pure function | [operations/resilience.md](../../operations/resilience.md) |
| `messaging/broker.rs` | the broker trait and its delivery rules | [services/eventing-and-messaging.md](../../services/eventing-and-messaging.md) |
| `messaging/consumer.rs` | decode, apply, retry, park, acknowledge | [recipes/add-event-consumer.md](../../recipes/add-event-consumer.md) |
| `messaging/outbox.rs` | the relay | [recipes/add-event-publisher.md](../../recipes/add-event-publisher.md) |
| `messaging/memory.rs` | in-memory adapters | [quality/testing.md](../../quality/testing.md) |
| `lib.rs` | supervision and draining | [foundations/async-and-cancellation.md](../../foundations/async-and-cancellation.md) |

## Guarantees And Their Tests

| Guarantee | Test |
|---|---|
| a redelivered event is applied once | `redelivered_event_is_applied_once` |
| a storage outage delays events, parks none, and keeps their order | `storage_outage_delays_events_and_keeps_their_order` |
| an event that breaks a rule is parked, and later events continue | `rejected_event_is_parked_and_later_events_continue` |
| an event that cannot be decoded is parked at once | `invalid_event_is_parked_without_retries` |
| an event that cannot be parked is kept | `event_that_cannot_be_parked_is_not_lost` |
| a panic keeps the event | `panic_ends_the_task_and_keeps_the_event` |
| stopping during a wait keeps the event | `stopping_during_backoff_returns_the_event_to_the_queue` |
| a failed publish keeps the record and the order | `failed_publish_keeps_the_record_and_everything_after_it` |

A storage outage is retried without a limit on attempts. Parking those events would hand an operator the whole backlog, out of order. The reasons are in [services/eventing-and-messaging.md](../../services/eventing-and-messaging.md#retries-and-dead-letters).

## Connecting A Real Broker And Database

1. Implement `Broker` and `Delivery` for your client. Dropping a delivery must release the message.
2. Extend the broker's acknowledgement deadline while a delivery is held. An outage can outlast it.
3. Implement `Projection` with one transaction that inserts the event id and applies the change.
4. Implement `Outbox` and `DeadLetters` with tables.
5. Set a time limit inside every adapter call.
6. Replace the four in-memory values in `lib.rs`.
7. Run the same tests against the real systems.
