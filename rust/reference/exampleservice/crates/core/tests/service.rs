//! Behavior of the widget service over the in-memory store.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers fail the test by panicking"
)]

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering::SeqCst},
    },
    time::Duration,
};

use exampleservice_core::{
    Ambient, CreateOutcome, CreateWidget, IdempotencyKey, MemoryStore, PageSize, Principal, Reply,
    Role, TenantId, Widget, WidgetError, WidgetId, WidgetName, WidgetService,
};
use jiff::Timestamp;
use uuid::Uuid;

const DAY: Duration = Duration::from_hours(24);

/// Clock that a test moves, and identifiers that count up.
#[derive(Debug)]
struct Manual {
    now: Mutex<Timestamp>,
    ids: AtomicU64,
}

impl Manual {
    fn advance(&self, by: Duration) {
        let mut now = self.now.lock().unwrap();
        *now = now.checked_add(by).unwrap();
    }
}

impl Ambient for Manual {
    fn now(&self) -> Timestamp {
        *self.now.lock().unwrap()
    }

    fn new_widget_id(&self) -> WidgetId {
        let id = self.ids.fetch_add(1, SeqCst);
        WidgetId::new(Uuid::from_u128(id.into()))
    }
}

struct Setup {
    widgets: WidgetService<MemoryStore>,
    ambient: Arc<Manual>,
}

fn setup() -> Setup {
    let start = "2026-01-02T03:04:05.123456789Z".parse().unwrap();
    let ambient = Arc::new(Manual {
        now: Mutex::new(start),
        ids: AtomicU64::new(1),
    });
    let widgets = WidgetService::new(MemoryStore::default(), ambient.clone());
    Setup { widgets, ambient }
}

/// Encodes a widget as its number and name.
fn reply(widget: &Widget) -> Reply {
    Reply {
        status: 201,
        location: widget.id.as_uuid().as_u128().to_string(),
        body: widget.name.as_str().as_bytes().to_vec(),
    }
}

impl Setup {
    async fn create(
        &self,
        caller: &Principal,
        name: &str,
        key: &str,
    ) -> Result<CreateOutcome, WidgetError> {
        let command = CreateWidget::new(WidgetName::parse(name).unwrap());
        let key = IdempotencyKey::parse(key).unwrap();
        let encode = |widget: &Widget| Ok(reply(widget));
        self.widgets.create(caller, command, key, encode).await
    }
}

fn caller(tenant: &str, roles: &[Role]) -> Principal {
    Principal {
        subject: "user-1".to_owned(),
        tenant: TenantId::parse(tenant).unwrap(),
        roles: roles.to_vec(),
    }
}

#[tokio::test]
async fn a_retry_replays_the_first_reply() {
    let setup = setup();
    let writer = caller("t1", &[Role::Writer]);
    let Ok(CreateOutcome::Created(first)) = setup.create(&writer, "One", "k1").await else {
        panic!("first request must create");
    };
    setup.ambient.advance(Duration::from_secs(24 * 3600 - 1));
    let retry = setup.create(&writer, "One", "k1").await;
    assert_eq!(retry.unwrap(), CreateOutcome::Replayed(first));
}

#[tokio::test]
async fn a_key_belongs_to_one_request_for_a_day() {
    let setup = setup();
    let writer = caller("t1", &[Role::Writer]);
    setup.create(&writer, "One", "k1").await.unwrap();
    let reused = setup.create(&writer, "Two", "k1").await;
    assert!(matches!(reused, Err(WidgetError::IdempotencyKeyReused)));

    setup.ambient.advance(DAY);
    let after_expiry = setup.create(&writer, "Two", "k1").await;
    assert!(matches!(after_expiry, Ok(CreateOutcome::Created(_))));
}

/// Another user of the tenant must not receive the stored reply.
#[tokio::test]
async fn a_key_belongs_to_one_caller() {
    let setup = setup();
    let writer = caller("t1", &[Role::Writer]);
    setup.create(&writer, "One", "k1").await.unwrap();
    let colleague = Principal {
        subject: "user-2".to_owned(),
        ..writer
    };
    let other = setup.create(&colleague, "Two", "k1").await;
    assert!(matches!(other, Ok(CreateOutcome::Created(_))));
}

#[tokio::test]
async fn a_name_is_unique_in_its_tenant() {
    let setup = setup();
    let writer = caller("t1", &[Role::Writer]);
    setup.create(&writer, "One", "k1").await.unwrap();
    let taken = setup.create(&writer, "One", "k2").await;
    assert!(matches!(taken, Err(WidgetError::NameTaken)));

    let neighbor = caller("t2", &[Role::Writer]);
    let created = setup.create(&neighbor, "One", "k1").await;
    assert!(matches!(created, Ok(CreateOutcome::Created(_))));
}

#[tokio::test]
async fn tenants_cannot_see_each_other() {
    let setup = setup();
    let writer = caller("t1", &[Role::Writer]);
    setup.create(&writer, "One", "k1").await.unwrap();

    let other = caller("t2", &[Role::Reader]);
    let id = WidgetId::new(Uuid::from_u128(1));
    let found = setup.widgets.get(&other, id).await;
    assert!(matches!(found, Err(WidgetError::NotFound)));
    let size = PageSize::parse(None).unwrap();
    let page = setup.widgets.list(&other, None, size).await.unwrap();
    assert_eq!(page.widgets, []);
}

#[tokio::test]
async fn each_operation_requires_its_role() {
    let setup = setup();
    let reader = caller("t1", &[Role::Reader]);
    let created = setup.create(&reader, "One", "k1").await;
    let Err(WidgetError::Forbidden { required }) = created else {
        panic!("a reader must not create");
    };
    assert_eq!(required, Role::Writer);

    let writer = caller("t1", &[Role::Writer]);
    let id = WidgetId::new(Uuid::from_u128(1));
    let Err(WidgetError::Forbidden { required }) = setup.widgets.get(&writer, id).await else {
        panic!("a writer must not read");
    };
    assert_eq!(required, Role::Reader);
}

#[tokio::test]
async fn pages_cover_every_widget_once_when_instants_tie() {
    let setup = setup();
    let both = caller("t1", &[Role::Reader, Role::Writer]);
    for name in ["a", "b", "c", "d", "e"] {
        if name == "d" {
            setup.ambient.advance(Duration::from_secs(1));
        }
        setup.create(&both, name, name).await.unwrap();
    }

    let size = PageSize::parse(Some("2")).unwrap();
    let mut seen = Vec::new();
    let mut cursor = None;
    loop {
        let page = setup.widgets.list(&both, cursor.as_ref(), size);
        let page = page.await.unwrap();
        seen.extend(page.widgets.into_iter().map(|widget| widget.name));
        cursor = page.next;
        if cursor.is_none() {
            break;
        }
    }
    let seen: Vec<_> = seen.iter().map(WidgetName::as_str).collect();
    assert_eq!(seen, ["a", "b", "c", "d", "e"]);
}

#[tokio::test]
async fn a_purge_removes_expired_keys_in_batches() {
    let setup = setup();
    let writer = caller("t1", &[Role::Writer]);
    for name in ["a", "b", "c"] {
        setup.create(&writer, name, name).await.unwrap();
    }
    setup.ambient.advance(DAY / 2);
    setup.create(&writer, "new", "new").await.unwrap();
    setup.ambient.advance(DAY / 2);

    for removed in [2, 1, 0] {
        let purged = setup.widgets.purge_expired_keys(2).await;
        assert_eq!(purged.unwrap(), removed);
    }
    let retry = setup.create(&writer, "new", "new").await;
    assert!(matches!(retry, Ok(CreateOutcome::Replayed(_))));
}
