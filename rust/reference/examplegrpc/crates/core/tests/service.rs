//! Authorization and tenancy of the widget service.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers fail the test by panicking"
)]

use std::sync::Arc;

use examplegrpc_core::{
    Clock, CreateWidget, Cursor, MemoryStore, PageSize, Principal, Role, TenantId, WidgetError,
    WidgetId, WidgetService,
};
use jiff::Timestamp;

#[derive(Debug)]
struct FixedClock;

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        "2026-01-02T03:04:05.123456789Z".parse().unwrap()
    }
}

fn service() -> WidgetService<MemoryStore> {
    WidgetService::new(MemoryStore::default(), Arc::new(FixedClock))
}

fn caller(tenant: &str, roles: &[Role]) -> Principal {
    Principal {
        subject: "user-1".to_owned(),
        tenant: TenantId::parse(tenant).unwrap(),
        roles: roles.to_vec(),
    }
}

fn command() -> CreateWidget {
    CreateWidget::parse("w1", "One").unwrap()
}

#[tokio::test]
async fn pages_do_not_repeat_widgets() {
    let service = service();
    let both = caller("t1", &[Role::Reader, Role::Writer]);
    for id in ["c", "a", "b"] {
        let command = CreateWidget::parse(id, "n").unwrap();
        service.create(&both, command).await.unwrap();
    }
    let size = PageSize::from_request(Some(1));
    let (mut seen, mut after) = (Vec::new(), None);
    for _ in 0..3 {
        let page = service.list(&both, after.as_ref(), size).await.unwrap();
        seen.extend(
            page.widgets
                .iter()
                .map(|widget| widget.id.as_str().to_owned()),
        );
        // Clients only hold the encoded form.
        after = page
            .next
            .map(|next| Cursor::decode(&next.encode()).unwrap());
    }
    assert_eq!(seen, ["a", "b", "c"]);
    assert_eq!(after, None);
}

#[tokio::test]
async fn each_operation_requires_its_role() {
    let service = service();
    let reader = caller("t1", &[Role::Reader]);
    let created = service.create(&reader, command()).await;
    assert!(matches!(
        created,
        Err(WidgetError::Forbidden {
            required: Role::Writer
        })
    ));

    let writer = caller("t1", &[Role::Writer]);
    let read = service.get(&writer, &WidgetId::parse("w1").unwrap()).await;
    assert!(matches!(
        read,
        Err(WidgetError::Forbidden {
            required: Role::Reader
        })
    ));
}

#[tokio::test]
async fn tenants_cannot_see_each_other() {
    let service = service();
    let both = [Role::Reader, Role::Writer];
    service
        .create(&caller("t1", &both), command())
        .await
        .unwrap();

    let other = caller("t2", &both);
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
    // The same id is free in another tenant.
    assert!(service.create(&other, command()).await.is_ok());
}
