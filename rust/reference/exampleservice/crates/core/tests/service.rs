//! Behavior of the widget service over the in-memory store.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers fail the test by panicking"
)]

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use exampleservice_core::{
    Clock, CreateOutcome, CreateWidget, IdempotencyKey, MemoryStore, PageSize, Principal, Role,
    TenantId, WidgetError, WidgetId, WidgetService,
};
use jiff::Timestamp;

const HOUR: Duration = Duration::from_hours(1);

#[derive(Debug)]
struct ManualClock(Mutex<Timestamp>);

impl ManualClock {
    fn advance(&self, by: Duration) {
        let mut now = self.0.lock().unwrap();
        *now = now.checked_add(by).unwrap();
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Timestamp {
        *self.0.lock().unwrap()
    }
}

fn setup() -> (WidgetService<MemoryStore>, Arc<ManualClock>) {
    let start = "2026-01-02T03:04:05.123456789Z".parse().unwrap();
    let clock = Arc::new(ManualClock(Mutex::new(start)));
    let service = WidgetService::new(MemoryStore::default(), clock.clone(), HOUR);
    (service, clock)
}

fn caller(tenant: &str, roles: &[Role]) -> Principal {
    Principal {
        subject: "user-1".to_owned(),
        tenant: TenantId::parse(tenant).unwrap(),
        roles: roles.to_vec(),
    }
}

fn command(id: &str, name: &str) -> CreateWidget {
    CreateWidget::parse(id, name).unwrap()
}

fn key(raw: &str) -> IdempotencyKey {
    IdempotencyKey::parse(raw).unwrap()
}

#[tokio::test]
async fn retry_replays_the_first_result() {
    let (service, clock) = setup();
    let writer = caller("t1", &[Role::Writer]);

    let first = service
        .create(&writer, command("w1", "One"), key("k1"))
        .await;
    let CreateOutcome::Created(created) = first.unwrap() else {
        panic!("first request must create");
    };
    clock.advance(Duration::from_mins(5));
    let retry = service
        .create(&writer, command("w1", "One"), key("k1"))
        .await;

    assert_eq!(retry.unwrap(), CreateOutcome::Replayed(created));
}

#[tokio::test]
async fn key_reuse_with_other_input_is_rejected_until_it_expires() {
    let (service, clock) = setup();
    let writer = caller("t1", &[Role::Writer]);
    service
        .create(&writer, command("w1", "One"), key("k1"))
        .await
        .unwrap();

    let reused = service
        .create(&writer, command("w2", "Two"), key("k1"))
        .await;
    assert!(matches!(reused, Err(WidgetError::IdempotencyKeyReused)));

    clock.advance(HOUR);
    let after_expiry = service
        .create(&writer, command("w2", "Two"), key("k1"))
        .await;
    assert!(matches!(after_expiry, Ok(CreateOutcome::Created(_))));
}

#[tokio::test]
async fn duplicate_id_with_a_new_key_conflicts() {
    let (service, _) = setup();
    let writer = caller("t1", &[Role::Writer]);
    service
        .create(&writer, command("w1", "One"), key("k1"))
        .await
        .unwrap();

    let duplicate = service
        .create(&writer, command("w1", "One"), key("k2"))
        .await;
    assert!(matches!(duplicate, Err(WidgetError::AlreadyExists)));
}

#[tokio::test]
async fn tenants_cannot_see_each_other() {
    let (service, _) = setup();
    let writer = caller("t1", &[Role::Writer]);
    service
        .create(&writer, command("w1", "One"), key("k1"))
        .await
        .unwrap();

    let other = caller("t2", &[Role::Reader]);
    let id = WidgetId::parse("w1").unwrap();
    assert!(matches!(
        service.get(&other, &id).await,
        Err(WidgetError::NotFound)
    ));
    let page = service
        .list(&other, None, PageSize::from_request(None))
        .await
        .unwrap();
    assert_eq!(page.widgets, []);
}

#[tokio::test]
async fn each_operation_requires_its_role() {
    let (service, _) = setup();
    let id = WidgetId::parse("w1").unwrap();

    let reader = caller("t1", &[Role::Reader]);
    let created = service
        .create(&reader, command("w1", "One"), key("k1"))
        .await;
    assert!(matches!(
        created,
        Err(WidgetError::Forbidden {
            required: Role::Writer
        })
    ));

    let writer = caller("t1", &[Role::Writer]);
    let read = service.get(&writer, &id).await;
    assert!(matches!(
        read,
        Err(WidgetError::Forbidden {
            required: Role::Reader
        })
    ));
}

#[tokio::test]
async fn pages_cover_every_widget_once_when_instants_tie() {
    let (service, clock) = setup();
    let both = caller("t1", &[Role::Reader, Role::Writer]);
    for id in ["c", "a", "b", "e", "d"] {
        if id == "e" {
            clock.advance(Duration::from_secs(1));
        }
        service
            .create(&both, command(id, "n"), key(id))
            .await
            .unwrap();
    }

    let mut seen = Vec::new();
    let mut cursor = None;
    loop {
        let size = PageSize::from_request(Some(2));
        let page = service.list(&both, cursor.as_ref(), size).await.unwrap();
        seen.extend(
            page.widgets
                .iter()
                .map(|widget| widget.id.as_str().to_owned()),
        );
        cursor = page.next;
        if cursor.is_none() {
            break;
        }
    }
    assert_eq!(seen, ["a", "b", "c", "d", "e"]);
}

#[tokio::test]
async fn purge_removes_only_expired_keys() {
    let (service, clock) = setup();
    let writer = caller("t1", &[Role::Writer]);
    service
        .create(&writer, command("w1", "One"), key("old"))
        .await
        .unwrap();
    clock.advance(Duration::from_mins(30));
    service
        .create(&writer, command("w2", "Two"), key("new"))
        .await
        .unwrap();
    clock.advance(Duration::from_mins(30));

    assert_eq!(service.purge_expired_keys().await.unwrap(), 1);
    let retry = service
        .create(&writer, command("w2", "Two"), key("new"))
        .await;
    assert!(matches!(retry, Ok(CreateOutcome::Replayed(_))));
}
