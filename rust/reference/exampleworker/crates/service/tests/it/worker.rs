//! The built binary with a real broker and a real database.

use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    time::Duration,
};

use exampleworker::{
    config::NatsConfig,
    messaging::{Broker, Message},
    nats::Nats,
};
use serde_json::Value;
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::{Mutex, MutexGuard},
    time::{sleep, timeout},
};

use crate::fakes::{created, deleted};

const PATIENCE: Duration = Duration::from_secs(20);

/// The binary, with a database and a durable consumer of its own.
struct Setup {
    database_url: String,
    nats: NatsConfig,
    _turn: MutexGuard<'static, ()>,
}

/// The tests share one stream, because two streams cannot have the same
/// subjects. Each test deletes it at the start, so they take turns.
static STREAM: Mutex<()> = Mutex::const_new(());

impl Setup {
    async fn start(pool: &PgPool) -> Self {
        let turn = STREAM.lock().await;
        let database = pool.connect_options().get_database().unwrap().to_owned();
        let env = |name: &str| std::env::var(name).unwrap().parse::<url::Url>().unwrap();
        let mut database_url = env("DATABASE_URL");
        database_url.set_path(&database);
        let setup = Self {
            _turn: turn,
            database_url: database_url.to_string(),
            nats: NatsConfig {
                url: env("NATS_URL"),
                credentials_file: None,
                stream: "events".to_owned(),
                // The broker outlives a test run and drops a repeated message id.
                consumer: format!("t{}", uuid::Uuid::now_v7().simple()),
            },
        };
        setup.forget_earlier_runs().await;
        setup
    }

    /// A new consumer starts with the oldest event of the stream. The events of
    /// earlier runs would delay the test more each time.
    async fn forget_earlier_runs(&self) {
        let client = async_nats::connect(self.nats.url.as_str()).await.unwrap();
        let jetstream = async_nats::jetstream::new(client);
        // The first run has no stream.
        jetstream.delete_stream(&self.nats.stream).await.ok();
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_exampleworker"));
        command
            .env_clear()
            .env("APP_ENV", "test")
            .envs([("HTTP_HOST", "127.0.0.1"), ("HTTP_PORT", "0")])
            .env("DATABASE_URL", &self.database_url)
            .env("NATS_URL", self.nats.url.as_str())
            .env("NATS_CONSUMER", &self.nats.consumer)
            .env("OUTBOX_INTERVAL", "100ms")
            .env("SHUTDOWN_DRAIN_DELAY", "50ms")
            .args(args)
            .stdout(Stdio::piped());
        command
    }
}

/// Ends the process when an assertion fails.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

async fn wait_for(pool: &PgPool, condition: &'static str) {
    let holds = async {
        while !sqlx::query_scalar::<_, bool>(condition)
            .fetch_one(pool)
            .await
            .unwrap()
        {
            sleep(Duration::from_millis(20)).await;
        }
    };
    assert!(timeout(PATIENCE, holds).await.is_ok(), "{condition}");
}

/// Returns the status that the probe port answers.
async fn probe(address: &str, path: &str) -> u16 {
    let mut stream = TcpStream::connect(address).await.unwrap();
    let request = format!("GET {path} HTTP/1.1\r\nhost: test\r\nconnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    answer.split(' ').nth(1).unwrap().parse().unwrap()
}

async fn wait_until_ready(address: &str, ready: bool) {
    let expected = if ready { 200 } else { 503 };
    let answer = async {
        while probe(address, "/readyz").await != expected {
            sleep(Duration::from_millis(50)).await;
        }
    };
    assert!(timeout(PATIENCE, answer).await.is_ok(), "ready: {ready}");
    assert_eq!(probe(address, "/livez").await, 200);
}

/// No message arrives, so the consumer alone would not notice.
#[sqlx::test]
#[ignore = "needs DATABASE_URL and NATS_URL"]
async fn an_idle_worker_is_not_ready_without_its_dependencies(pool: PgPool) {
    let setup = Setup::start(&pool).await;
    assert!(setup.command(&["migrate"]).status().unwrap().success());
    let mut worker = Running(setup.command(&[]).spawn().unwrap());
    let logs = BufReader::new(worker.0.stdout.take().unwrap()).lines();
    let mut records = logs.map(|line| -> Value { serde_json::from_str(&line.unwrap()).unwrap() });
    let started = records.find(|record| record["message"] == "started");
    let address = started.unwrap()["probes"].as_str().unwrap().to_owned();
    // Nothing reads the log from here on, and it is short enough for the pipe.
    wait_until_ready(&address, true).await;

    let options = PgConnectOptions::clone(&pool.connect_options());
    let database = options.get_database().unwrap().to_owned();
    let admin = PgPool::connect_with(options.database("postgres"))
        .await
        .unwrap();
    let allow = async |allowed: bool| {
        let change = format!(r#"ALTER DATABASE "{database}" ALLOW_CONNECTIONS {allowed}"#);
        sqlx::query(AssertSqlSafe(change))
            .execute(&admin)
            .await
            .unwrap();
        let end = "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = $1";
        sqlx::query(end)
            .bind(&database)
            .execute(&admin)
            .await
            .unwrap();
    };
    allow(false).await;
    wait_until_ready(&address, false).await;
    allow(true).await;
    wait_until_ready(&address, true).await;

    let client = async_nats::connect(setup.nats.url.as_str()).await.unwrap();
    let jetstream = async_nats::jetstream::new(client);
    let stream = jetstream.get_stream(&setup.nats.stream).await.unwrap();
    stream.delete_consumer(&setup.nats.consumer).await.unwrap();
    wait_until_ready(&address, false).await;
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL and NATS_URL"]
async fn an_event_passes_through_the_worker_and_sigterm_drains(pool: PgPool) {
    let setup = Setup::start(&pool).await;
    assert!(setup.command(&["migrate"]).status().unwrap().success());
    let mut worker = Running(setup.command(&[]).spawn().unwrap());
    let mut logs = BufReader::new(worker.0.stdout.take().unwrap()).lines();
    let parse = |line: String| -> Value { serde_json::from_str(&line).unwrap() };
    let mut records = logs.by_ref().map(|line| parse(line.unwrap()));
    let started = records.find(|record| record["message"] == "started");
    let probes = started.unwrap()["probes"].as_str().unwrap().to_owned();

    let broker = Nats::connect(setup.nats.clone()).await.unwrap();
    let widget = setup.nats.consumer.as_str();
    let event = created(widget, widget, 1, "One");
    broker.publish(widget, &event).await.unwrap();
    let invalid = Message {
        body: b"not an event".to_vec(),
        ..event
    };
    let id = format!("{widget}-invalid");
    broker.publish(&id, &invalid).await.unwrap();
    // No event can follow a deletion.
    let (gone, again) = (format!("{widget}-gone"), format!("{widget}-again"));
    broker
        .publish(&gone, &deleted(&gone, &gone, 1))
        .await
        .unwrap();
    let rejected = created(&again, &gone, 2, "Again");
    broker.publish(&again, &rejected).await.unwrap();
    let parked = "SELECT count(*) > 0 FROM dead_letters WHERE class = 'permanent'";
    wait_for(&pool, parked).await;
    wait_for(&pool, "SELECT EXISTS (SELECT FROM catalog_entries)").await;
    let parked = "SELECT count(*) > 0 FROM dead_letters WHERE class = 'invalid'";
    wait_for(&pool, parked).await;
    wait_for(&pool, "SELECT NOT EXISTS (SELECT FROM outbox_events)").await;
    let settled = async {
        while !broker.oldest_waiting().await.unwrap().is_zero() {
            sleep(Duration::from_millis(20)).await;
        }
    };
    timeout(PATIENCE, settled).await.unwrap();

    let mut checked = setup.command(&["healthcheck"]);
    checked.env("HTTP_PORT", probes.rsplit(':').next().unwrap());
    assert!(checked.status().unwrap().success());

    let pid = worker.0.id().to_string();
    let killed = Command::new("kill").args(["-TERM", &pid]).status();
    assert!(killed.unwrap().success());
    let last: Vec<_> = logs.map(Result::unwrap).collect();
    assert!(worker.0.wait().unwrap().success(), "{last:#?}");
    assert!(last.iter().any(|line| line.contains("draining")));
    let records = last
        .iter()
        .map(|line| -> Value { serde_json::from_str(line).unwrap() });
    let records: Vec<_> = records.collect();
    assert_audited(&records, widget);
    let errors: Vec<_> = records
        .iter()
        .filter(|record| record["level"] == "error")
        .collect();
    let parked = |record: &&&Value| record["message"] == "event parked";
    assert_eq!(
        errors.iter().filter(parked).count(),
        errors.len(),
        "{errors:#?}"
    );
    let record = errors
        .iter()
        .find(|record| record["event_id"] == again.as_str());
    let record = record.unwrap();
    assert_eq!(record["message"], "event parked");
    assert_common_members(record);
    assert_eq!(record["event_type"], rejected.topic);
    assert_eq!(record["event_subject"], gone.as_str());
}

/// No stream takes the first message. An operator, or a script, must notice.
#[sqlx::test]
#[ignore = "needs DATABASE_URL and NATS_URL"]
async fn the_redrive_command_names_what_the_broker_refused(pool: PgPool) {
    let setup = Setup::start(&pool).await;
    assert!(setup.command(&["migrate"]).status().unwrap().success());
    let park = "INSERT INTO dead_letters (consumer, topic, body, class, reason, event_id)
                VALUES ('catalog', 'elsewhere.event', 'x', 'exhausted', '', 'e1'),
                       ('catalog', 'widgets.widget.created.v1', 'x', 'exhausted', '', 'e2')";
    sqlx::query(park).execute(&pool).await.unwrap();

    let output = setup.command(&["redrive", "10"]).output().unwrap();
    let log = String::from_utf8(output.stdout).unwrap();
    assert!(!output.status.success(), "{log}");
    assert!(
        log.contains("which stay parked: dead letter 1 (event e1)"),
        "{log}"
    );
    let left: Vec<String> = sqlx::query_scalar("SELECT event_id FROM dead_letters")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(left, ["e1"]);

    let discard = "DELETE FROM dead_letters";
    sqlx::query(discard).execute(&pool).await.unwrap();
    assert!(
        setup
            .command(&["redrive", "10"])
            .status()
            .unwrap()
            .success()
    );
}

/// A rejected or invalid event changes nothing, so it has no audit record.
fn assert_audited(records: &[Value], widget: &str) {
    let audited = |record: &&Value| record["stream"] == "audit";
    let audited: Vec<_> = records.iter().filter(audited).collect();
    let resource = format!("catalog/{widget}");
    let record = audited
        .iter()
        .find(|record| record["resource"] == *resource);
    let record = record.unwrap();
    assert_eq!(record["source"], "/widgets");
    assert_eq!(record["actor"], "/widgets");
    assert_eq!(record["tenant"], "t1");
    assert_eq!(record["action"], "catalog.update");
    assert_eq!(record["result"], "success");
    assert_eq!(record["event_id"], widget);
    assert_eq!(audited.len(), 2, "{audited:#?}");
}

/// A new developer copies the file. It must start a program.
#[test]
fn the_example_settings_are_valid() {
    let folder = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let example = std::fs::read_to_string(format!("{folder}/../../.env.example")).unwrap();
    let lines = example.lines().filter(|line| !line.starts_with('#'));
    let checked = Command::new(env!("CARGO_BIN_EXE_exampleworker"))
        .env_clear()
        .envs(lines.filter_map(|line| line.split_once('=')))
        .arg("check-config")
        .output()
        .unwrap();
    assert!(checked.status.success(), "{checked:?}");
}

/// Every log record has the common members of the platform, with their types.
/// The members of an HTTP request and of a trace do not apply here.
fn assert_common_members(record: &Value) {
    let folder = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let file = format!("{folder}/tests/platform-fixtures/log-record.json");
    let fixture: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    for (name, example) in fixture.as_object().unwrap() {
        let other = ["http_", "request_id", "trace_id", "span_id", "duration_ms"]
            .iter()
            .any(|other| name.starts_with(other));
        if !other {
            let actual = std::mem::discriminant(&record[name]);
            assert_eq!(actual, std::mem::discriminant(example), "{name}: {record}");
        }
    }
}
