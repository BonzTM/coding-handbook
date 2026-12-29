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
use sqlx::PgPool;
use tokio::time::{sleep, timeout};

use crate::fakes::created;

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
    assert!(setup.command(&["migrate"]).status().unwrap().success());
    let mut worker = Running(setup.command(&[]).spawn().unwrap());
    let mut logs = BufReader::new(worker.0.stdout.take().unwrap()).lines();
    assert!(logs.any(|line| line.unwrap().contains("started")));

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
    wait_for(&pool, "SELECT EXISTS (SELECT FROM catalog_entries)").await;
    wait_for(&pool, "SELECT EXISTS (SELECT FROM dead_letters)").await;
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
    assert!(logs.any(|line| line.unwrap().contains("draining")));
    assert!(worker.0.wait().unwrap().success());
}
