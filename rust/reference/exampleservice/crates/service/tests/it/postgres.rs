//! Store behavior against a real server.
//!
//! Each test gets its own database. Run them with
//! `DATABASE_URL=... cargo test -- --ignored`.

use std::{io::Write, net::TcpStream, sync::Arc, time::Duration};

use exampleservice::db::{self, DbFault, PgStore};
use exampleservice_core::{
    Ambient, CreateOutcome, CreateWidget, IdempotencyKey, PageSize, Principal, Reply, Role,
    StoreError, TenantId, Widget, WidgetError, WidgetId, WidgetName, WidgetService, WidgetStore,
};
use jiff::Timestamp;
use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use uuid::Uuid;

use crate::{
    meters::Meters,
    process::Service,
    support::{Fixed, postgres_config},
};

const DAY: Duration = Duration::from_hours(24);

/// Clock that has moved past the lifetime of keys made at [`Fixed`].
#[derive(Debug)]
struct NextDay;

impl Ambient for NextDay {
    fn now(&self) -> Timestamp {
        Fixed::default().now().checked_add(DAY).unwrap()
    }

    fn new_widget_id(&self) -> WidgetId {
        WidgetId::new(Uuid::now_v7())
    }
}

fn service(pool: PgPool) -> WidgetService<PgStore> {
    WidgetService::new(PgStore::new(pool), Arc::new(Fixed::default()))
}

fn caller(tenant: &str) -> Principal {
    Principal {
        subject: "user-1".to_owned(),
        tenant: TenantId::parse(tenant).unwrap(),
        roles: vec![Role::Reader, Role::Writer],
    }
}

/// Returns the URL of the database of a test, for a child process.
fn url_of(pool: &PgPool) -> reqwest::Url {
    let options = pool.connect_options();
    let mut url: reqwest::Url = std::env::var("DATABASE_URL").unwrap().parse().unwrap();
    url.set_path(options.get_database().unwrap());
    url
}

/// Waits until a statement in the database waits for a lock.
async fn wait_for_a_lock(pool: &PgPool) {
    let blocked = "SELECT EXISTS (SELECT FROM pg_stat_activity
                   WHERE datname = current_database() AND wait_event_type = 'Lock')";
    while !sqlx::query_scalar::<_, bool>(blocked)
        .fetch_one(pool)
        .await
        .unwrap()
    {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// Creates a widget for a caller. The reply holds its id.
async fn create(
    service: &WidgetService<PgStore>,
    caller: &Principal,
    name: &str,
    key: &str,
) -> Result<CreateOutcome, WidgetError> {
    let command = CreateWidget::new(WidgetName::parse(name).unwrap());
    let key = IdempotencyKey::parse(key).unwrap();
    let encode = |widget: &Widget| {
        Ok(Reply {
            status: 201,
            location: widget.id.as_uuid().to_string(),
            body: b"{}".to_vec(),
        })
    };
    service.create(caller, command, key, encode).await
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_created_widget_can_be_read_in_its_tenant(pool: PgPool) {
    let service = service(pool);
    let outcome = create(&service, &caller("t1"), "One", "k1").await;
    let CreateOutcome::Created(reply) = outcome.unwrap() else {
        panic!("first request must create");
    };
    let id = WidgetId::parse(&reply.location).unwrap();
    let widget = service.get(&caller("t1"), id).await.unwrap();
    assert_eq!(widget.name.as_str(), "One");
    assert_eq!(widget.created_at, Fixed::default().now());
    let other = service.get(&caller("t2"), id).await;
    assert!(matches!(other, Err(WidgetError::NotFound)));

    let retry = create(&service, &caller("t1"), "One", "k1").await;
    assert_eq!(retry.unwrap(), CreateOutcome::Replayed(reply));
}

/// Every attempt creates, replays, or is told to retry. None waits.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn concurrent_retries_insert_one_widget(pool: PgPool) {
    let service = Arc::new(service(pool.clone()));
    let attempts: Vec<_> = (0..8)
        .map(|_| {
            let service = Arc::clone(&service);
            tokio::spawn(async move { create(&service, &caller("t1"), "One", "k1").await })
        })
        .collect();
    let mut created = 0;
    for attempt in attempts {
        match attempt.await.unwrap() {
            Ok(CreateOutcome::Created(_)) => created += 1,
            Ok(CreateOutcome::Replayed(_)) | Err(WidgetError::InProgress) => {}
            Err(other) => panic!("{other:?}"),
        }
    }
    assert_eq!(created, 1);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_failed_create_does_not_consume_its_key(pool: PgPool) {
    let service = service(pool);
    let writer = caller("t1");
    create(&service, &writer, "One", "k1").await.unwrap();

    let taken = create(&service, &writer, "One", "k2").await;
    assert!(matches!(taken, Err(WidgetError::NameTaken)));
    let reused = create(&service, &writer, "Two", "k1").await;
    assert!(matches!(reused, Err(WidgetError::IdempotencyKeyReused)));
    // The failed attempt rolled back, so its key is still free.
    let fresh = create(&service, &writer, "Three", "k2").await;
    assert!(matches!(fresh, Ok(CreateOutcome::Created(_))));
}

/// The first request has not finished, so the second one must not wait for it.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_key_in_use_reports_in_progress_at_once(pool: PgPool) {
    let service = Arc::new(service(pool.clone()));
    // The insert of the first request waits for this lock.
    let mut blocker = pool.begin().await.unwrap();
    sqlx::query("LOCK TABLE widgets IN EXCLUSIVE MODE")
        .execute(&mut *blocker)
        .await
        .unwrap();
    let first = Arc::clone(&service);
    let first = tokio::spawn(async move { create(&first, &caller("t1"), "One", "k1").await });
    let holds = "SELECT EXISTS (SELECT FROM pg_locks l JOIN pg_database d ON d.oid = l.database
                 WHERE d.datname = current_database() AND l.locktype = 'advisory')";
    while !sqlx::query_scalar::<_, bool>(holds)
        .fetch_one(&pool)
        .await
        .unwrap()
    {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }

    let second = create(&service, &caller("t1"), "One", "k1").await;
    assert!(matches!(second, Err(WidgetError::InProgress)));
    // Another caller can use the same key.
    blocker.rollback().await.unwrap();
    let created = first.await.unwrap();
    assert!(matches!(created, Ok(CreateOutcome::Created(_))));
}

/// The client goes away, or its request reaches the time limit. The key must be
/// free for its next attempt.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_cancelled_create_can_be_repeated_with_its_key(pool: PgPool) {
    let service = service(pool.clone());
    let mut blocker = pool.begin().await.unwrap();
    sqlx::query("LOCK TABLE widgets IN EXCLUSIVE MODE")
        .execute(&mut *blocker)
        .await
        .unwrap();
    let (limit, both) = (Duration::from_millis(200), caller("t1"));
    let cancelled = create(&service, &both, "One", "k1");
    assert!(tokio::time::timeout(limit, cancelled).await.is_err());
    blocker.rollback().await.unwrap();

    // The server ends the abandoned statement on its own.
    let repeated = async {
        loop {
            match create(&service, &both, "One", "k1").await {
                Err(WidgetError::InProgress) => tokio::time::sleep(Duration::from_millis(10)).await,
                outcome => return outcome,
            }
        }
    };
    let repeated = tokio::time::timeout(Duration::from_secs(5), repeated).await;
    assert!(matches!(repeated, Ok(Ok(CreateOutcome::Created(_)))));
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM widgets")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(rows, 1);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn pages_cover_ties_without_overlap(pool: PgPool) {
    let service = service(pool);
    let both = caller("t1");
    for name in ["a", "b", "c"] {
        create(&service, &both, name, name).await.unwrap();
    }
    let size = PageSize::parse(Some("2")).unwrap();
    let first = service.list(&both, None, size).await.unwrap();
    let last = service.list(&both, first.next.as_ref(), size);
    let last = last.await.unwrap();
    let names = |widgets: &[Widget]| -> Vec<_> {
        let names = widgets.iter().map(|widget| widget.name.as_str().to_owned());
        names.collect()
    };
    assert_eq!(names(&first.widgets), ["a", "b"]);
    assert_eq!(names(&last.widgets), ["c"]);
    assert_eq!(last.next, None);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn an_expired_key_can_be_used_again(pool: PgPool) {
    let writer = caller("t1");
    let first = service(pool.clone());
    create(&first, &writer, "One", "k1").await.unwrap();
    let later = WidgetService::new(PgStore::new(pool), Arc::new(NextDay));

    let reused = create(&later, &writer, "Two", "k1").await;
    assert!(matches!(reused, Ok(CreateOutcome::Created(_))));
    // The key now belongs to the second request.
    let retry = create(&later, &writer, "Two", "k1").await;
    assert!(matches!(retry, Ok(CreateOutcome::Replayed(_))));
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn only_expired_keys_are_purged_and_in_batches(pool: PgPool) {
    let store = PgStore::new(pool);
    let service = WidgetService::new(store.clone(), Arc::new(Fixed::default()));
    for name in ["a", "b", "c"] {
        create(&service, &caller("t1"), name, name).await.unwrap();
    }
    let start = Fixed::default().now();
    assert_eq!(store.purge_expired_keys(start, 2).await.unwrap(), 0);
    let expiry = start.checked_add(DAY).unwrap();
    for removed in [2, 1, 0] {
        assert_eq!(store.purge_expired_keys(expiry, 2).await.unwrap(), removed);
    }
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn the_pool_reports_its_connections(pool: PgPool) {
    let small = PgPoolOptions::new().max_connections(3);
    let options = (*pool.connect_options()).clone();
    let small = small.connect_with(options).await.unwrap();
    let meters = Meters::default();
    db::observe_pool(&meters.meter(), small.clone());
    let _busy = small.acquire().await.unwrap();
    let states = ["db.client.connection.state"];
    let counts = meters.read("db.client.connection.count", &states);
    assert_eq!(counts, ["idle: 0", "used: 1"]);
    assert_eq!(meters.read("db.client.connection.max", &[]), [": 3"]);
}

/// A replica that is busy must not lose its traffic.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_full_pool_is_still_ready(pool: PgPool) {
    let small = PgPoolOptions::new().max_connections(1);
    let options = (*pool.connect_options()).clone();
    let small = small.connect_with(options).await.unwrap();
    let store = PgStore::new(small.clone());
    store.ping().await.unwrap();
    let _busy = small.acquire().await.unwrap();
    let answer = tokio::time::timeout(Duration::from_secs(1), store.ping()).await;
    answer.unwrap().unwrap();
}

/// The pool is full while the database is down, because failed attempts to
/// connect use its places too.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_full_pool_does_not_hide_an_outage(pool: PgPool) {
    let small = PgPoolOptions::new().max_connections(1);
    let options = PgConnectOptions::clone(&pool.connect_options());
    let small = small.connect_with(options.clone()).await.unwrap();
    let store = PgStore::new(small.clone());
    store.ping().await.unwrap();
    let _busy = small.acquire().await.unwrap();

    let database = options.get_database().unwrap().to_owned();
    let admin = PgPool::connect_with(options.database("postgres"))
        .await
        .unwrap();
    let close = format!(r#"ALTER DATABASE "{database}" ALLOW_CONNECTIONS false"#);
    sqlx::query(sqlx::AssertSqlSafe(close))
        .execute(&admin)
        .await
        .unwrap();
    let end = "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = $1";
    sqlx::query(end)
        .bind(&database)
        .execute(&admin)
        .await
        .unwrap();
    let answer = tokio::time::timeout(Duration::from_secs(1), store.ping()).await;
    assert!(!matches!(answer, Ok(Ok(()))), "the outage must be visible");
}

/// A client repeats a 503, and an operator looks at the database. Neither helps
/// against a bug.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_bug_in_a_statement_is_not_an_outage(pool: PgPool) {
    let service = service(pool.clone());
    let check = "ALTER TABLE widgets ADD CHECK (name <> 'refused')";
    sqlx::query(check).execute(&pool).await.unwrap();
    let refused = create(&service, &caller("t1"), "refused", "k1").await;
    let Err(WidgetError::Storage(StoreError::Fault(_))) = refused else {
        panic!("a refused value is a fault: {refused:?}");
    };
    pool.close().await;
    let closed = create(&service, &caller("t1"), "One", "k2").await;
    let Err(WidgetError::Storage(StoreError::Unavailable(_))) = closed else {
        panic!("a closed pool is an outage: {closed:?}");
    };
}

/// The server quotes the value that it refuses.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_database_error_names_its_code_and_no_data(pool: PgPool) {
    let refused = sqlx::query("SELECT 'marked'::date").execute(&pool).await;
    let error = refused.unwrap_err();
    assert!(error.to_string().contains("marked"));
    let fault = DbFault::from(error);
    assert_eq!(fault.to_string(), "SQLSTATE 22007");
    assert!(!format!("{fault:?}").contains("marked"));
}

#[sqlx::test(migrations = false)]
#[ignore = "needs DATABASE_URL"]
async fn migrations_apply_revert_and_reapply(pool: PgPool) {
    let migrator = sqlx::migrate!();
    migrator.run(&pool).await.unwrap();
    migrator.undo(&pool, 0).await.unwrap();
    migrator.run(&pool).await.unwrap();
    let created = create(&service(pool), &caller("t1"), "One", "k1").await;
    assert!(matches!(created, Ok(CreateOutcome::Created(_))));
}

/// The service must not be able to change its own schema, and it must be able
/// to use each new table without another grant.
#[sqlx::test(migrations = false)]
#[ignore = "needs DATABASE_URL"]
async fn the_migration_user_owns_the_schema(pool: PgPool) {
    let suffix = Uuid::now_v7().simple().to_string();
    let (owner, app) = (format!("owner_{suffix}"), format!("app_{suffix}"));
    let run = async |pool: &PgPool, statements: String| {
        let done = sqlx::raw_sql(sqlx::AssertSqlSafe(statements));
        done.execute(pool).await.map(|_| ()).map_err(DbFault::from)
    };
    let setup = format!(
        "CREATE ROLE {owner} LOGIN PASSWORD 'test'; CREATE ROLE {app} LOGIN PASSWORD 'test';
         GRANT USAGE, CREATE ON SCHEMA public TO {owner}; GRANT USAGE ON SCHEMA public TO {app};
         ALTER DEFAULT PRIVILEGES FOR ROLE {owner} IN SCHEMA public
             GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO {app};"
    );
    run(&pool, setup).await.unwrap();

    let login = |user: &str| {
        let options = (*pool.connect_options()).clone();
        options.username(user).password("test")
    };
    let migration = PgPool::connect_with(login(&owner)).await.unwrap();
    sqlx::migrate!().run(&migration).await.unwrap();
    let service_pool = PgPool::connect_with(login(&app)).await.unwrap();
    let created = create(&service(service_pool.clone()), &caller("t1"), "One", "k1").await;
    assert!(matches!(created, Ok(CreateOutcome::Created(_))));
    for change in ["DROP TABLE widgets", "CREATE TABLE extra ()"] {
        let refused = run(&service_pool, change.to_owned()).await.unwrap_err();
        assert_eq!(refused.to_string(), "SQLSTATE 42501", "{change}");
    }

    // Roles belong to the server and outlive the database of the test.
    let clean = format!("DROP OWNED BY {app}; DROP OWNED BY {owner}; DROP ROLE {app}, {owner};");
    run(&pool, clean).await.unwrap();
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

/// The client leaves while the service waits for the database.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_client_that_goes_away_is_logged_with_its_code(pool: PgPool) {
    let url = url_of(&pool);
    let service = Service::start(&[("STORAGE", "postgres"), ("DATABASE_URL", url.as_str())]);
    let mut blocker = pool.begin().await.unwrap();
    sqlx::query("LOCK TABLE widgets IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *blocker)
        .await
        .unwrap();
    let address = service.url.trim_start_matches("http://");
    let mut client = TcpStream::connect(address).unwrap();
    let request = b"GET /widgets HTTP/1.1\r\nhost: test\r\n\r\n";
    client.write_all(request).unwrap();
    wait_for_a_lock(&pool).await;
    drop(client);
    tokio::time::sleep(Duration::from_millis(200)).await;
    blocker.rollback().await.unwrap();

    let exit = service.stop();
    let [record] = exit.with_message("request completed")[..] else {
        panic!("the request must be logged: {:?}", exit.logs);
    };
    assert_eq!(record["http_status"], 499);
    assert_eq!(record["code"], "client_closed_request");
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
    let url = url_of(&pool);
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

    wait_for_a_lock(&pool).await;
    // Longer than both limits.
    tokio::time::sleep(Duration::from_millis(200)).await;
    // A stop must not interrupt a migration. PostgreSQL could finish an index
    // that SQLx then does not know.
    let pid = migrate.id().to_string();
    let sent = std::process::Command::new("kill")
        .args(["-TERM", &pid])
        .status();
    assert!(sent.unwrap().success());
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(migrate.try_wait().unwrap(), None, "the stop ended migrate");
    blocker.rollback().await.unwrap();
    assert!(migrate.wait().unwrap().success());
}
