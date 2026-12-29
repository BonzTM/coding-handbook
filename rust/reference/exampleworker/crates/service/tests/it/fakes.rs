//! In-memory broker and store that fail in chosen ways.

use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::SeqCst},
    },
    time::Duration,
};

use exampleworker::{
    Metrics,
    messaging::{
        Applied, ApplyError, Attempt, Broker, BrokerError, Consumer, DeadLetter, Delivery,
        EventStore, Health, Message, StoreError,
    },
};
use exampleworker_core::{Decision, Entry, EventKey, WidgetEvent, WidgetKey, decide};
use tokio::{
    sync::Notify,
    time::{Instant, sleep, sleep_until, timeout},
};
use tokio_util::sync::CancellationToken;

use crate::meters::Meters;

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap()
}

/// Queue with delayed redelivery on the paused clock of a test.
#[derive(Debug, Clone, Default)]
pub(crate) struct FakeBroker(Arc<Queue>);

#[derive(Debug, Default)]
struct Queue {
    waiting: Mutex<Vec<(Instant, Message)>>,
    arrived: Notify,
    refuses: Mutex<HashSet<String>>,
    /// Ids of the messages it has stored. It drops a repeated one, as NATS does.
    stored: Mutex<HashSet<String>>,
    down: AtomicBool,
    /// Stores a message, but its answer is lost.
    silent: AtomicBool,
    publishes: AtomicU32,
    /// Number of publishes after which the broker goes down.
    lifetime: Mutex<Option<u32>>,
    /// Time that one publish takes.
    publish_time: Mutex<Duration>,
}

impl FakeBroker {
    pub(crate) fn send(&self, message: Message) {
        self.put(Instant::now(), message);
    }

    fn put(&self, due: Instant, message: Message) {
        lock(&self.0.waiting).push((due, message));
        self.0.arrived.notify_one();
    }

    pub(crate) fn depth(&self) -> usize {
        lock(&self.0.waiting).len()
    }

    pub(crate) fn topics(&self) -> Vec<String> {
        let waiting = lock(&self.0.waiting);
        waiting.iter().map(|(_, sent)| sent.topic.clone()).collect()
    }

    /// Refuses a message by its id, or by the id of the event in it.
    pub(crate) fn refuse(&self, id: &str) {
        lock(&self.0.refuses).insert(id.to_owned());
    }

    pub(crate) fn accept_all(&self) {
        lock(&self.0.refuses).clear();
    }

    fn refuses(&self, id: &str, message: &Message) -> bool {
        let body = String::from_utf8_lossy(&message.body);
        let in_body = |refused: &String| body.contains(&format!(r#""id":"{refused}""#));
        let refuses = lock(&self.0.refuses);
        refuses
            .iter()
            .any(|refused| refused == id || in_body(refused))
    }

    pub(crate) fn set_publish_time(&self, time: Duration) {
        *lock(&self.0.publish_time) = time;
    }

    pub(crate) fn set_down(&self, down: bool) {
        self.0.down.store(down, SeqCst);
    }

    pub(crate) fn set_silent(&self, silent: bool) {
        self.0.silent.store(silent, SeqCst);
    }

    pub(crate) fn go_down_after(&self, publishes: u32) {
        *lock(&self.0.lifetime) = Some(publishes);
    }

    /// Number of attempts to publish, with the failed ones.
    pub(crate) fn publishes(&self) -> u32 {
        self.0.publishes.load(SeqCst)
    }

    /// Removes the first message that is due, or returns the next due time.
    fn take(&self) -> Result<Message, Option<Instant>> {
        let mut waiting = lock(&self.0.waiting);
        let now = Instant::now();
        match waiting.iter().position(|(due, _)| *due <= now) {
            Some(index) => Ok(waiting.remove(index).1),
            None => Err(waiting.iter().map(|(due, _)| *due).min()),
        }
    }
}

impl Broker for FakeBroker {
    type Delivery = FakeDelivery;

    async fn receive(&self) -> Result<FakeDelivery, BrokerError> {
        loop {
            let next = match self.take() {
                Ok(message) => {
                    let broker = self.clone();
                    let message = Some(message);
                    return Ok(FakeDelivery { message, broker });
                }
                Err(next) => next,
            };
            let arrived = self.0.arrived.notified();
            match next {
                Some(due) => drop(timeout(due - Instant::now(), arrived).await),
                None => arrived.await,
            }
        }
    }

    async fn publish(&self, id: &str, message: &Message) -> Result<(), BrokerError> {
        let time = *lock(&self.0.publish_time);
        sleep(time).await;
        let before = self.0.publishes.fetch_add(1, SeqCst);
        if lock(&self.0.lifetime)
            .take_if(|lifetime| *lifetime <= before)
            .is_some()
        {
            self.set_down(true);
        }
        if self.0.down.load(SeqCst) {
            return Err(BrokerError("connection reset".into()));
        }
        if self.refuses(id, message) {
            // NATS does not answer a publish to a subject that is denied.
            return std::future::pending().await;
        }
        if lock(&self.0.stored).insert(id.to_owned()) {
            self.send(message.clone());
        }
        if self.0.silent.load(SeqCst) {
            return std::future::pending().await;
        }
        Ok(())
    }

    async fn oldest_waiting(&self) -> Result<Duration, BrokerError> {
        if self.0.down.load(SeqCst) {
            return Err(BrokerError("connection reset".into()));
        }
        Ok(Duration::ZERO)
    }

    async fn check(&self) -> Result<(), BrokerError> {
        if self.0.down.load(SeqCst) {
            return Err(BrokerError("connection reset".into()));
        }
        Ok(())
    }
}

/// Message that returns to the queue when it is dropped without a decision.
#[derive(Debug)]
pub(crate) struct FakeDelivery {
    message: Option<Message>,
    broker: FakeBroker,
}

impl Delivery for FakeDelivery {
    fn message(&self) -> &Message {
        self.message.as_ref().unwrap()
    }

    async fn ack(mut self) -> Result<(), BrokerError> {
        self.message = None;
        Ok(())
    }

    async fn give_back(mut self, delay: Duration) -> Result<(), BrokerError> {
        let message = self.message.take().unwrap();
        self.broker.put(Instant::now() + delay, message);
        Ok(())
    }
}

impl Drop for FakeDelivery {
    fn drop(&mut self) {
        if let Some(message) = self.message.take() {
            self.broker.send(message);
        }
    }
}

/// How storage treats one event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault {
    /// Storage answers with an error for this event only.
    Refuses,
    /// The attempt never ends.
    Hangs,
    /// The code has a bug that this event triggers.
    Panics,
}

#[derive(Debug, Default)]
pub(crate) struct State {
    pub(crate) attempts: HashMap<EventKey, u32>,
    settled: HashSet<EventKey>,
    entries: HashMap<WidgetKey, Entry>,
    pub(crate) letters: Vec<DeadLetter>,
}

/// Store that keeps the same promises as the real one.
#[derive(Debug, Clone, Default)]
pub(crate) struct FakeStore {
    pub(crate) state: Arc<Mutex<State>>,
    /// Fault and the number of times it happens, by event id.
    pub(crate) faults: Arc<Mutex<HashMap<String, (Fault, u32)>>>,
    pub(crate) down: Arc<AtomicBool>,
    /// Number of dead letters that cannot be written.
    pub(crate) broken_parks: Arc<AtomicUsize>,
}

impl FakeStore {
    fn answer(&self) -> Result<(), StoreError> {
        if self.down.load(SeqCst) {
            return Err(StoreError("connection refused".into()));
        }
        Ok(())
    }

    fn fault(&self, event: &WidgetEvent) -> Option<Fault> {
        let mut faults = lock(&self.faults);
        let (fault, times) = faults.get_mut(event.key.id())?;
        *times = times.checked_sub(1)?;
        Some(*fault)
    }

    pub(crate) fn name(&self, widget: &str) -> Option<String> {
        let state = lock(&self.state);
        let entry = state
            .entries
            .get(&WidgetKey::parse("t1", widget).unwrap())?;
        entry.name.as_ref().map(|name| name.as_str().to_owned())
    }

    pub(crate) fn classes(&self) -> Vec<&'static str> {
        let state = lock(&self.state);
        let letters = state.letters.iter();
        letters.map(|letter| letter.class.as_str()).collect()
    }
}

impl EventStore for FakeStore {
    async fn begin_attempt(&self, key: &EventKey) -> Result<Attempt, StoreError> {
        self.answer()?;
        let mut state = lock(&self.state);
        if state.settled.contains(key) {
            return Ok(Attempt::AlreadySettled);
        }
        let attempts = state.attempts.entry(key.clone()).or_default();
        *attempts += 1;
        Ok(Attempt::Number(*attempts))
    }

    async fn take_back_attempt(&self, key: &EventKey) -> Result<(), StoreError> {
        self.answer()?;
        *lock(&self.state).attempts.get_mut(key).unwrap() -= 1;
        Ok(())
    }

    async fn apply(&self, event: &WidgetEvent) -> Result<Applied, ApplyError> {
        self.answer()?;
        match self.fault(event) {
            Some(Fault::Refuses) => return Err(StoreError("numeric overflow".into()).into()),
            Some(Fault::Hangs) => std::future::pending().await,
            Some(Fault::Panics) => panic!("store bug"),
            None => {}
        }
        let mut state = lock(&self.state);
        if let Decision::Store(entry, _) = decide(state.entries.get(&event.widget), event)? {
            state.entries.insert(event.widget.clone(), entry);
        }
        state.settled.insert(event.key.clone());
        Ok(Applied::Processed)
    }

    async fn park(&self, letter: &DeadLetter) -> Result<(), StoreError> {
        self.answer()?;
        let broken = |left: usize| left.checked_sub(1);
        if self.broken_parks.try_update(SeqCst, SeqCst, broken).is_ok() {
            return Err(StoreError("disk full".into()));
        }
        let mut state = lock(&self.state);
        state.settled.extend(letter.key.clone());
        state.letters.push(letter.clone());
        Ok(())
    }

    async fn check(&self) -> Result<(), StoreError> {
        self.answer()
    }

    async fn parked(&self) -> Result<u64, StoreError> {
        Ok(lock(&self.state).letters.len() as u64)
    }
}

/// Everything a consumer test needs.
#[derive(Debug, Clone, Default)]
pub(crate) struct Fixture {
    pub(crate) broker: FakeBroker,
    pub(crate) store: FakeStore,
    pub(crate) meters: Meters,
    pub(crate) health: Health,
}

impl Fixture {
    pub(crate) fn new(messages: impl IntoIterator<Item = Message>) -> Self {
        let fixture = Self::default();
        for message in messages {
            fixture.broker.send(message);
        }
        fixture
    }

    pub(crate) fn with_fault(self, id: &str, fault: Fault, times: u32) -> Self {
        lock(&self.store.faults).insert(id.to_owned(), (fault, times));
        self
    }

    /// Runs the consumer for a while on the paused clock.
    pub(crate) async fn consume_for(&self, time: Duration) {
        let consumer = Consumer {
            broker: self.broker.clone(),
            store: Arc::new(self.store.clone()),
            metrics: Metrics::new(&self.meters.meter()),
            health: self.health.clone(),
        };
        let stop = CancellationToken::new();
        let end = Instant::now() + time;
        tokio::join!(consumer.run(stop.clone()), async {
            sleep_until(end).await;
            stop.cancel();
        });
    }
}

/// Creation of a widget as `CloudEvents` JSON.
pub(crate) fn created(id: &str, widget: &str, version: i64, name: &str) -> Message {
    let kind = "widgets.widget.created.v1";
    let data = serde_json::json!({ "version": version, "name": name });
    event(id, widget, kind, &data)
}

pub(crate) fn deleted(id: &str, widget: &str, version: i64) -> Message {
    let kind = "widgets.widget.deleted.v1";
    event(id, widget, kind, &serde_json::json!({ "version": version }))
}

fn event(id: &str, widget: &str, kind: &str, data: &serde_json::Value) -> Message {
    let body = serde_json::json!({
        "specversion": "1.0",
        "id": id,
        "source": "/widgets",
        "type": kind,
        "subject": widget,
        "time": "2026-12-29T18:00:00Z",
        "datacontenttype": "application/json",
        "tenantid": "t1",
        "data": data,
    });
    let (topic, body) = (kind.to_owned(), body.to_string().into_bytes());
    Message { topic, body }
}
