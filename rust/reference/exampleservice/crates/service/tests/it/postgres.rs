//! Store behavior against a real server.
//!
//! Each test gets its own database. Run them with
//! `DATABASE_URL=... cargo test -- --ignored`.

use std::{sync::Arc, time::Duration};

use exampleservice::db::{self, PgStore};
use exampleservice_core::{
    Clock, CreateOutcome, CreateWidget, IdempotencyKey, PageSize, Principal, Role, TenantId,
    Widget, WidgetError, WidgetId, WidgetService, WidgetStore,
};
use jiff::Timestamp;
use sqlx::{PgPool, postgres::PgConnectOptions};

use crate::support::{FixedClock, postgres_config};

/// Clock that has moved past the lifetime of keys made at [`FixedClock`].
#[derive(Debug)]
struct NextDay;

impl Clock for NextDay {
    fn now(&self) -> Timestamp {
        FixedClock
            .now()
            .checked_add(Duration::from_hours(24))
            .unwrap()
    }
}

const HOUR: Duration = Duration::from_hours(1);

fn service(pool: PgPool) -> WidgetService<PgStore> {
    WidgetService::new(PgStore::new(pool), Arc::new(FixedClock), HOUR)
}

fn caller(tenant: &str) -> Principal {
    Principal {
        subject: "user-1".to_owned(),
        tenant: TenantId::parse(tenant).unwrap(),
        roles: vec![Role::Reader, Role::Writer],
    }
}

fn command(id: &str) -> CreateWidget {
    CreateWidget::parse(id, "name").unwrap()
}

fn key(raw: &str) -> IdempotencyKey {
    IdempotencyKey::parse(raw).unwrap()
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn created_widget_reads_back_equal(pool: PgPool) {
    let service = service(pool);
    let outcome = service
        .create(&caller("t1"), command("w1"), key("k1"))
        .await;
    let CreateOutcome::Created(created) = outcome.unwrap() else {
        panic!("first request must create");
    };
    let id = WidgetId::parse("w1").unwrap();
    assert_eq!(service.get(&caller("t1"), &id).await.unwrap(), created);
    assert!(matches!(
        service.get(&caller("t2"), &id).await,
        Err(WidgetError::NotFound)
    ));
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn concurrent_retries_insert_one_widget(pool: PgPool) {
    let service = Arc::new(service(pool.clone()));
    let attempts: Vec<_> = (0..8)
        .map(|_| {
            let service = Arc::clone(&service);
            tokio::spawn(async move {
                service
                    .create(&caller("t1"), command("w1"), key("k1"))
                    .await
            })
        })
        .collect();
    let mut created = 0;
    for attempt in attempts {
        if let CreateOutcome::Created(_) = attempt.await.unwrap().unwrap() {
            created += 1;
        }
    }
    assert_eq!(created, 1);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn failed_create_does_not_consume_its_key(pool: PgPool) {
    let service = service(pool);
    let writer = caller("t1");
    service
        .create(&writer, command("w1"), key("k1"))
        .await
        .unwrap();

    let duplicate = service.create(&writer, command("w1"), key("k2")).await;
    assert!(matches!(duplicate, Err(WidgetError::AlreadyExists)));
    let reused = service.create(&writer, command("w2"), key("k1")).await;
    assert!(matches!(reused, Err(WidgetError::IdempotencyKeyReused)));
    // The failed attempt rolled its key back, so the key is still free.
    let fresh = service.create(&writer, command("w3"), key("k2")).await;
    assert!(matches!(fresh, Ok(CreateOutcome::Created(_))));
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_locked_key_reports_in_progress(pool: PgPool) {
    let mut holder = pool.begin().await.unwrap();
    sqlx::query("INSERT INTO idempotency_keys VALUES ('t1', 'k1', '', 'w1', now())")
        .execute(&mut *holder)
        .await
        .unwrap();

    let options = PgConnectOptions::clone(&pool.connect_options());
    let impatient = PgPool::connect_with(options.options([("lock_timeout", "100ms")]))
        .await
        .unwrap();
    let blocked = service(impatient)
        .create(&caller("t1"), command("w1"), key("k1"))
        .await;
    assert!(matches!(blocked, Err(WidgetError::InProgress)));
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn pages_cover_ties_without_overlap(pool: PgPool) {
    let service = service(pool);
    let both = caller("t1");
    for id in ["c", "a", "b"] {
        service.create(&both, command(id), key(id)).await.unwrap();
    }
    let size = PageSize::from_request(Some(2));
    let first = service.list(&both, None, size).await.unwrap();
    let last = service
        .list(&both, first.next.as_ref(), size)
        .await
        .unwrap();
    let ids = |widgets: &[Widget]| -> Vec<_> {
        widgets
            .iter()
            .map(|widget| widget.id.as_str().to_owned())
            .collect()
    };
    assert_eq!(ids(&first.widgets), ["a", "b"]);
    assert_eq!(ids(&last.widgets), ["c"]);
    assert_eq!(last.next, None);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn an_expired_key_can_be_used_again(pool: PgPool) {
    let writer = caller("t1");
    service(pool.clone())
        .create(&writer, command("w1"), key("k1"))
        .await
        .unwrap();
    let later = WidgetService::new(PgStore::new(pool), Arc::new(NextDay), HOUR);

    let reused = later.create(&writer, command("w2"), key("k1")).await;
    assert!(matches!(reused, Ok(CreateOutcome::Created(_))));
    // The key now belongs to the second request.
    let retry = later.create(&writer, command("w2"), key("k1")).await;
    assert!(matches!(retry, Ok(CreateOutcome::Replayed(_))));
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn only_expired_keys_are_purged(pool: PgPool) {
    let store = PgStore::new(pool);
    let service = WidgetService::new(store.clone(), Arc::new(FixedClock), HOUR);
    service
        .create(&caller("t1"), command("w1"), key("k1"))
        .await
        .unwrap();

    let start = FixedClock.now();
    assert_eq!(store.purge_expired_keys(start).await.unwrap(), 0);
    let expiry = start.checked_add(HOUR).unwrap();
    assert_eq!(store.purge_expired_keys(expiry).await.unwrap(), 1);
}

#[sqlx::test(migrations = false)]
#[ignore = "needs DATABASE_URL"]
async fn migrations_apply_revert_and_reapply(pool: PgPool) {
    let migrator = sqlx::migrate!();
    migrator.run(&pool).await.unwrap();
    migrator.undo(&pool, 0).await.unwrap();
    migrator.run(&pool).await.unwrap();
    let created = service(pool)
        .create(&caller("t1"), command("w1"), key("k1"))
        .await;
    assert!(matches!(created, Ok(CreateOutcome::Created(_))));
}

async fn limits_of(pool: &PgPool) -> (String, String) {
    sqlx::query_as("SELECT current_setting('statement_timeout'), current_setting('lock_timeout')")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// `PgBouncer` rejects a client that sends limits, so the role must set them.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn limits_come_from_the_connection_or_from_the_role(pool: PgPool) {
    let database = pool.connect_options().get_database().unwrap().to_owned();
    let mut url: reqwest::Url = std::env::var("DATABASE_URL").unwrap().parse().unwrap();
    url.set_path(&database);
    let open = async |source: &str| {
        let flag = format!("--db-limits-from={source}");
        let config = postgres_config(url.as_str(), &[&flag]);
        db::connect(&config).await
    };
    let ours = limits_of(&open("connection").await.unwrap()).await;
    assert_eq!(ours, ("5s".to_owned(), "2s".to_owned()));
    let error = open("role").await.unwrap_err();
    assert!(error.to_string().contains("has no limits"), "{error:#}");

    for limit in ["statement_timeout = '7s'", "lock_timeout = '3s'"] {
        let statement = format!(r#"ALTER DATABASE "{database}" SET {limit}"#);
        sqlx::query(sqlx::AssertSqlSafe(statement))
            .execute(&pool)
            .await
            .unwrap();
    }
    let role = limits_of(&open("role").await.unwrap()).await;
    assert_eq!(role, ("7s".to_owned(), "3s".to_owned()));
}

/// A long index build must not be cancelled by limits meant for requests.
#[sqlx::test(migrations = false)]
#[ignore = "needs DATABASE_URL"]
async fn migrate_command_outlasts_the_service_limits(pool: PgPool) {
    let mut blocker = pool.begin().await.unwrap();
    sqlx::query("CREATE TABLE widgets ()")
        .execute(&mut *blocker)
        .await
        .unwrap();
    let database = pool.connect_options().get_database().unwrap().to_owned();
    let mut url: reqwest::Url = std::env::var("DATABASE_URL").unwrap().parse().unwrap();
    url.set_path(&database);
    let mut migrate = std::process::Command::new(env!("CARGO_BIN_EXE_exampleservice"))
        .arg("migrate")
        .env_clear()
        .envs([
            ("APP_ENV", "test"),
            ("DATABASE_URL", url.as_str()),
            ("DB_LOCK_TIMEOUT", "40ms"),
            ("DB_STATEMENT_TIMEOUT", "50ms"),
        ])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();

    let blocked = "SELECT EXISTS (SELECT FROM pg_stat_activity
                   WHERE datname = current_database() AND wait_event_type = 'Lock')";
    while !sqlx::query_scalar::<_, bool>(blocked)
        .fetch_one(&pool)
        .await
        .unwrap()
    {
        assert_eq!(migrate.try_wait().unwrap(), None, "migrate ended early");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    // Longer than both limits.
    tokio::time::sleep(Duration::from_millis(200)).await;
    blocker.rollback().await.unwrap();
    assert!(migrate.wait().unwrap().success());
}
