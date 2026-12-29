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
use sqlx::PgPool;
use tokio::time::{sleep, timeout};

use crate::fakes::{created, deleted};

const PATIENCE: Duration = Duration::from_secs(20);

/// The binary, with a database and a durable consumer of its own.
struct Setup {
    database_url: String,
    nats: NatsConfig,
}

impl Setup {
    fn new(pool: &PgPool) -> Self {
        let database = pool.connect_options().get_database().unwrap().to_owned();
        let env = |name: &str| std::env::var(name).unwrap().parse::<url::Url>().unwrap();
        let mut database_url = env("DATABASE_URL");
        database_url.set_path(&database);
        Self {
            database_url: database_url.to_string(),
            nats: NatsConfig {
                url: env("NATS_URL"),
                credentials_file: None,
                stream: "events".to_owned(),
                // The broker outlives a test run and drops a repeated message id.
                consumer: format!("t{}", uuid::Uuid::now_v7().simple()),
            },
        }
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

#[sqlx::test]
#[ignore = "needs DATABASE_URL and NATS_URL"]
async fn an_event_passes_through_the_worker_and_sigterm_drains(pool: PgPool) {
    let setup = Setup::new(&pool);
    setup.forget_earlier_runs().await;
    assert!(setup.command(&["migrate"]).status().unwrap().success());
    let mut worker = Running(setup.command(&[]).spawn().unwrap());
    let mut logs = BufReader::new(worker.0.stdout.take().unwrap()).lines();
    for line in logs.by_ref().map(Result::unwrap) {
        assert!(!line.contains(r#""level":"error""#), "{line}");
        if line.contains("started") {
            break;
        }
    }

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

    let pid = worker.0.id().to_string();
    let killed = Command::new("kill").args(["-TERM", &pid]).status();
    assert!(killed.unwrap().success());
    let last: Vec<_> = logs.map(Result::unwrap).collect();
    assert!(worker.0.wait().unwrap().success(), "{last:#?}");
    assert!(last.iter().any(|line| line.contains("draining")));
    let records = last
        .iter()
        .map(|line| -> Value { serde_json::from_str(line).unwrap() });
    let errors: Vec<_> = records
        .filter(|record| record["level"] == "error")
        .collect();
    let parked = |record: &&Value| record["message"] == "event parked";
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
    assert_eq!(record["event_type"], rejected.topic);
    assert_eq!(record["event_subject"], gone.as_str());
}
