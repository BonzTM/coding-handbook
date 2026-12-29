//! Store behavior against a real server.
//!
//! Each test gets its own database.

use std::{num::NonZeroU32, time::Duration};

use exampleworker::{
    db::{DbFault, PgStore},
    messaging::{
        Applied, ApplyError, Attempt, Broker, DeadLetter, Delivery, EventStore, FailureClass,
        Message, Outbox, OutboxBatch, decode,
    },
};
use exampleworker_core::WidgetEvent;
use serde_json::Value;
use sqlx::PgPool;

use crate::fakes::{FakeBroker, created, deleted};

const TEN: NonZeroU32 = NonZeroU32::new(10).unwrap();

fn event(message: &Message) -> WidgetEvent {
    decode(&message.body).unwrap().0
}

/// Counts an attempt and applies the event, as the consumer does.
async fn process(store: &PgStore, event: &WidgetEvent) -> Result<Applied, ApplyError> {
    store.begin_attempt(&event.key).await?;
    store.apply(event).await
}

async fn announced(store: &PgStore) -> Vec<Value> {
    let mut batch = store.lock(TEN).await.unwrap().unwrap();
    let rows = batch.take().into_iter();
    rows.map(|row| serde_json::from_slice(&row.message.body).unwrap())
        .collect()
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn an_event_changes_the_catalog_and_the_outbox_once(pool: PgPool) {
    let store = PgStore::new(pool);
    let event = event(&created("e1", "w1", 1, "One"));
    assert_eq!(process(&store, &event).await.unwrap(), Applied::Processed);
    assert_eq!(store.apply(&event).await.unwrap(), Applied::Duplicate);
    let again = store.begin_attempt(&event.key).await.unwrap();
    assert_eq!(again, Attempt::AlreadySettled);

    let [added] = &announced(&store).await[..] else {
        panic!("one event must be announced");
    };
    assert_eq!(added["type"], "catalog.entry.added.v1");
    assert_eq!(added["subject"], "w1");
    assert_eq!(added["tenantid"], "t1");
    assert_eq!(added["data"]["widgetId"], "w1");
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn attempts_are_counted_and_taken_back(pool: PgPool) {
    let store = PgStore::new(pool);
    let key = event(&created("e1", "w1", 1, "One")).key;
    for number in 1..=3 {
        let attempt = store.begin_attempt(&key).await.unwrap();
        assert_eq!(attempt, Attempt::Number(number));
    }
    store.take_back_attempt(&key).await.unwrap();
    assert_eq!(store.begin_attempt(&key).await.unwrap(), Attempt::Number(3));
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_rejected_event_leaves_no_mark(pool: PgPool) {
    let store = PgStore::new(pool);
    let gone = event(&deleted("e1", "w1", 1));
    process(&store, &gone).await.unwrap();
    let rejected = event(&created("e2", "w1", 2, "Again"));
    let failure = process(&store, &rejected).await;
    assert!(matches!(failure, Err(ApplyError::Rejected(_))));
    // The mark rolled back with the change.
    let attempt = store.begin_attempt(&rejected.key).await.unwrap();
    assert_eq!(attempt, Attempt::Number(2));
}

/// Two replicas get different events of one new widget at the same time.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn concurrent_events_of_one_widget_end_in_the_newest_version(pool: PgPool) {
    let store = PgStore::new(pool.clone());
    let attempts: Vec<_> = (1..=8)
        .map(|version| {
            let (store, id) = (store.clone(), format!("e{version}"));
            let event = event(&created(&id, "w1", version, &format!("Name {version}")));
            tokio::spawn(async move { process(&store, &event).await })
        })
        .collect();
    for attempt in attempts {
        // The older one changes nothing when it comes last.
        assert_ne!(attempt.await.unwrap().unwrap(), Applied::Duplicate);
    }
    let entry: (i64, String) = sqlx::query_as("SELECT version, name FROM catalog_entries")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(entry, (8, "Name 8".to_owned()));
    // The outbox has the same order as the changes.
    let rows = announced(&store).await;
    let versions = rows.iter().map(|row| row["data"]["version"].as_i64());
    assert!(versions.is_sorted());
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn one_relay_works_at_a_time(pool: PgPool) {
    let store = PgStore::new(pool);
    let first = store.lock(TEN).await.unwrap().unwrap();
    assert!(store.lock(TEN).await.unwrap().is_none());
    first.commit().await.unwrap();
    assert!(store.lock(TEN).await.unwrap().is_some());
}

/// The server ends a session that waits too long inside a transaction, and the
/// marks of the batch are lost with it.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_batch_outlives_the_idle_limit_of_the_session(pool: PgPool) {
    let event = event(&created("e1", "w1", 1, "One"));
    process(&PgStore::new(pool.clone()), &event).await.unwrap();
    let short = [("idle_in_transaction_session_timeout", "500ms")];
    let options = (*pool.connect_options()).clone().options(short);
    let store = PgStore::new(PgPool::connect_with(options).await.unwrap());

    let mut batch = store.lock(TEN).await.unwrap().unwrap();
    let id = batch.take()[0].id.clone();
    // The broker is slow.
    tokio::time::sleep(Duration::from_secs(1)).await;
    batch.sent(&id).await.unwrap();
    batch.commit().await.unwrap();
    assert_eq!(announced(&store).await.len(), 0);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn the_fifth_refusal_moves_a_row_to_the_dead_letters(pool: PgPool) {
    let store = PgStore::new(pool);
    let event = event(&created("e1", "w1", 1, "One"));
    process(&store, &event).await.unwrap();
    for refusal in 1..=5 {
        let mut batch = store.lock(TEN).await.unwrap().unwrap();
        let id = batch.take()[0].id.clone();
        let parked = batch.refused(&id, "too large").await.unwrap();
        assert_eq!(parked, refusal == 5);
        batch.commit().await.unwrap();
    }
    assert_eq!(announced(&store).await.len(), 0);
    assert_eq!(store.parked().await.unwrap(), 1);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_redrive_publishes_again_and_starts_a_new_count(pool: PgPool) {
    let (store, broker) = (PgStore::new(pool), FakeBroker::default());
    let message = created("e1", "w1", 1, "One");
    let key = event(&message).key;
    for _ in 1..=5 {
        store.begin_attempt(&key).await.unwrap();
    }
    let letter = DeadLetter {
        message: message.clone(),
        key: Some(key.clone()),
        class: FailureClass::Exhausted,
        reason: "bad\0text".to_owned(),
    };
    store.park(&letter).await.unwrap();
    let parked = store.begin_attempt(&key).await.unwrap();
    assert_eq!(parked, Attempt::AlreadySettled);

    broker.set_down(true);
    store.redrive(TEN, &broker).await.unwrap_err();
    assert_eq!(store.parked().await.unwrap(), 1, "a failure keeps it");

    broker.set_down(false);
    assert_eq!(store.redrive(TEN, &broker).await.unwrap().published, 1);
    assert_eq!(store.parked().await.unwrap(), 0);
    assert_eq!(broker.receive().await.unwrap().message(), &message);
    assert_eq!(store.begin_attempt(&key).await.unwrap(), Attempt::Number(1));
}

/// Parks an event as the consumer does after its last attempt.
async fn park(store: &PgStore, id: &str) {
    let message = created(id, id, 1, "One");
    let key = event(&message).key;
    store.begin_attempt(&key).await.unwrap();
    let letter = DeadLetter {
        message,
        key: Some(key),
        class: FailureClass::Exhausted,
        reason: "broken".to_owned(),
    };
    store.park(&letter).await.unwrap();
}

/// Takes every message from the broker as the worker does. It ignores an event
/// that is settled. Returns the ids of the others.
async fn receive_all(store: &PgStore, broker: &FakeBroker) -> Vec<String> {
    let mut received = Vec::new();
    while broker.depth() > 0 {
        let delivery = broker.receive().await.unwrap();
        let key = event(delivery.message()).key;
        if store.begin_attempt(&key).await.unwrap() != Attempt::AlreadySettled {
            received.push(key.id().to_owned());
        }
        delivery.ack().await.unwrap();
    }
    received
}

/// The next redrive follows at once, while the broker still remembers the
/// message ids. The operator must learn which message stayed.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_refused_letter_stays_and_the_others_arrive(pool: PgPool) {
    let (store, broker) = (PgStore::new(pool), FakeBroker::default());
    for id in ["e1", "e2", "e3"] {
        park(&store, id).await;
    }
    broker.refuse("e1");
    let done = store.redrive(TEN, &broker).await.unwrap();
    assert_eq!(done.published, 2);
    assert_eq!(done.kept, ["dead letter 1 (event e1)"]);
    assert_eq!(receive_all(&store, &broker).await, ["e2", "e3"]);
    assert_eq!(store.parked().await.unwrap(), 1);

    broker.accept_all();
    let done = store.redrive(TEN, &broker).await.unwrap();
    assert_eq!((done.published, done.kept), (1, Vec::new()));
    assert_eq!(receive_all(&store, &broker).await, ["e1"]);
    assert_eq!(store.parked().await.unwrap(), 0);
}

/// The broker has the message, but the redrive does not know it. The worker
/// ignores that copy, so the next copy must not count as a duplicate.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_redrive_whose_answer_is_lost_loses_no_event(pool: PgPool) {
    let (store, broker) = (PgStore::new(pool), FakeBroker::default());
    park(&store, "e1").await;
    broker.set_silent(true);
    let done = store.redrive(TEN, &broker).await.unwrap();
    assert_eq!((done.published, done.kept.len()), (0, 1));
    assert_eq!(receive_all(&store, &broker).await, Vec::<String>::new());

    broker.set_silent(false);
    store.redrive(TEN, &broker).await.unwrap();
    assert_eq!(receive_all(&store, &broker).await, ["e1"]);
}

/// The broker goes away after the first message. A redrive that went on would
/// only wait for each of the others.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_redrive_stops_when_the_broker_does_not_answer(pool: PgPool) {
    let (store, broker) = (PgStore::new(pool), FakeBroker::default());
    for id in ["e1", "e2", "e3"] {
        park(&store, id).await;
    }
    broker.go_down_after(1);
    let error = store.redrive(TEN, &broker).await.unwrap_err();
    assert_eq!(error.to_string(), "published before the failure: 1");
    assert_eq!(broker.publishes(), 2, "it must not try the third one");
    assert_eq!(receive_all(&store, &broker).await, ["e1"]);

    broker.set_down(false);
    assert_eq!(store.redrive(TEN, &broker).await.unwrap().published, 2);
    assert_eq!(receive_all(&store, &broker).await, ["e2", "e3"]);
}

/// Another consumer in this database has applied the event. It must not lose
/// the record of that.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_redrive_leaves_other_consumers_alone(pool: PgPool) {
    let (store, broker) = (PgStore::new(pool.clone()), FakeBroker::default());
    let other = "INSERT INTO inbox_events (consumer, source, id, attempts, settled_at)
                 VALUES ('billing', '/widgets', 'e1', 1, now())";
    sqlx::query(other).execute(&pool).await.unwrap();
    let key = event(&created("e1", "e1", 1, "One")).key;
    let first = store.begin_attempt(&key).await.unwrap();
    assert_eq!(first, Attempt::Number(1), "each consumer counts for itself");
    park(&store, "e1").await;
    store.redrive(TEN, &broker).await.unwrap();
    let left = "SELECT count(*) FROM inbox_events WHERE consumer = 'billing'";
    let left: i64 = sqlx::query_scalar(left).fetch_one(&pool).await.unwrap();
    assert_eq!(left, 1);
}

/// `DELETE ... RETURNING` follows the order of the table and not of the query.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_redrive_starts_with_the_oldest_letter(pool: PgPool) {
    let (store, broker) = (PgStore::new(pool.clone()), FakeBroker::default());
    let ids: Vec<_> = (0..200).map(|number| format!("e{number}")).collect();
    for id in &ids[..150] {
        park(&store, id).await;
    }
    // New rows then use the space of the old ones, at the start of the table.
    let delete = "DELETE FROM dead_letters WHERE position <= 100";
    sqlx::query(delete).execute(&pool).await.unwrap();
    sqlx::query("VACUUM dead_letters")
        .execute(&pool)
        .await
        .unwrap();
    for id in &ids[150..] {
        park(&store, id).await;
    }
    let all = NonZeroU32::new(100).unwrap();
    let done = store.redrive(all, &broker).await.unwrap();
    assert_eq!((done.published, done.kept), (100, Vec::new()));
    let mut sent = Vec::new();
    while broker.depth() > 0 {
        let delivery = broker.receive().await.unwrap();
        sent.push(event(delivery.message()).key.id().to_owned());
        delivery.ack().await.unwrap();
    }
    assert_eq!(sent, ids[100..]);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn only_old_inbox_rows_are_purged(pool: PgPool) {
    let store = PgStore::new(pool.clone());
    for id in ["e0", "e1", "e2"] {
        let key = event(&created(id, "w1", 1, "One")).key;
        store.begin_attempt(&key).await.unwrap();
    }
    sqlx::query("UPDATE inbox_events SET seen_at = now() - interval '9 days' WHERE id <> 'e0'")
        .execute(&pool)
        .await
        .unwrap();
    for (limit, removed) in [(1, 1), (10, 1), (10, 0)] {
        assert_eq!(store.purge_inbox(8, limit).await.unwrap(), removed);
    }
}

/// The server quotes the value that it refuses.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_database_error_names_its_code_and_no_data(pool: PgPool) {
    for (statement, expected) in [
        ("SELECT 'marked'::date", "SQLSTATE 22007"),
        (
            "INSERT INTO dead_letters (consumer, topic, body, class, reason)
             VALUES ('c', 'marked', '', 'marked', '')",
            "SQLSTATE 23514, constraint dead_letters_class_check",
        ),
    ] {
        let error = sqlx::query(statement).execute(&pool).await.unwrap_err();
        assert!(format!("{error:?}").contains("marked"), "{error:?}");
        let fault = DbFault::from(error);
        assert_eq!(fault.to_string(), expected);
        assert!(!format!("{fault:?}").contains("marked"));
    }
}

#[sqlx::test(migrations = false)]
#[ignore = "needs DATABASE_URL"]
async fn migrations_apply_revert_and_reapply(pool: PgPool) {
    let migrator = sqlx::migrate!();
    migrator.run(&pool).await.unwrap();
    migrator.undo(&pool, 0).await.unwrap();
    migrator.run(&pool).await.unwrap();
    let event = event(&created("e1", "w1", 1, "One"));
    process(&PgStore::new(pool), &event).await.unwrap();
}
