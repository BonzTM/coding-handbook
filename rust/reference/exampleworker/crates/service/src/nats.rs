//! NATS `JetStream` adapter. No other module knows the broker.

use std::{
    error::Error,
    time::{Duration, SystemTime},
};

use anyhow::Context;
use async_nats::{
    Client, ConnectOptions,
    connection::State,
    jetstream::{
        self, AckKind,
        consumer::{AckPolicy, PullConsumer, pull},
        context::PublishErrorKind,
        message::PublishMessage,
        stream::{self, RawMessageErrorKind},
    },
};
use futures_util::StreamExt;
use tokio::{sync::OnceCell, time::timeout};
use tracing::{debug, warn};

use crate::{
    config::NatsConfig,
    messaging::{Broker, BrokerError, CONSUMED, Delivery, Message, PublishError},
};

const CONNECT_LIMIT: Duration = Duration::from_secs(5);
const CALL_LIMIT: Duration = Duration::from_secs(3);
/// One request for a message. The loop asks again when none arrives.
const PULL_WAIT: Duration = Duration::from_secs(5);
/// Longer than an attempt and the calls to storage around it.
const ACK_WAIT: Duration = Duration::from_secs(30);
/// How long the stream keeps events. The inbox must keep its rows longer.
const STREAM_AGE: Duration = Duration::from_hours(7 * 24);

/// Receives from one durable consumer and publishes to `JetStream`.
#[derive(Debug)]
pub struct Nats {
    client: Client,
    jetstream: jetstream::Context,
    config: NatsConfig,
    consumer: OnceCell<PullConsumer>,
}

impl Nats {
    /// Starts the connection. It connects in the background and reconnects
    /// after a loss, both without a limit.
    ///
    /// # Errors
    ///
    /// Fails when the URL or the credentials file cannot be used.
    pub async fn connect(config: NatsConfig) -> anyhow::Result<Self> {
        let mut options = ConnectOptions::new()
            .name(env!("CARGO_PKG_NAME"))
            .connection_timeout(CONNECT_LIMIT)
            .retry_on_initial_connect()
            .event_callback(async |event| warn!(%event, "broker connection changed"));
        if let Some(file) = &config.credentials_file {
            let read = options.credentials_file(file).await;
            options = read.context("read NATS_CREDENTIALS_FILE")?;
        }
        let connecting = options.connect(config.url.as_str()).await;
        let client = connecting.context("connect to NATS_URL")?;
        Ok(Self {
            jetstream: jetstream::new(client.clone()),
            client,
            config,
            consumer: OnceCell::new(),
        })
    }

    /// Creates or updates the stream and the durable consumer. The `migrate`
    /// command calls this, so the worker itself needs no right to do it.
    ///
    /// # Errors
    ///
    /// Fails when the broker does not answer or refuses the change.
    pub async fn provision(&self) -> anyhow::Result<()> {
        let stream = stream::Config {
            name: self.config.stream.clone(),
            subjects: vec!["widgets.>".to_owned(), "catalog.>".to_owned()],
            max_age: STREAM_AGE,
            ..stream::Config::default()
        };
        let consumer = pull::Config {
            durable_name: Some(self.config.consumer.clone()),
            filter_subjects: CONSUMED.map(str::to_owned).to_vec(),
            ack_policy: AckPolicy::Explicit,
            ack_wait: ACK_WAIT,
            // The consumer counts attempts in its database. A limit here would
            // drop a message without a record, and would count an outage.
            max_deliver: -1,
            ..pull::Config::default()
        };
        self.jetstream
            .create_or_update_stream(stream)
            .await
            .context("create the stream")?;
        self.jetstream
            .create_consumer_on_stream(consumer, self.config.stream.as_str())
            .await
            .context("create the consumer")?;
        Ok(())
    }

    async fn consumer(&self) -> Result<&PullConsumer, BrokerError> {
        let find = async || {
            let (stream, name) = (self.config.stream.as_str(), self.config.consumer.as_str());
            let found = self.jetstream.get_consumer_from_stream(name, stream);
            limited(found).await
        };
        self.consumer.get_or_try_init(find).await
    }

    async fn next(&self) -> Result<Option<NatsDelivery>, BrokerError> {
        let request = self.consumer().await?.fetch().max_messages(1);
        let mut batch = limited(request.expires(PULL_WAIT).messages()).await?;
        let Some(received) = batch.next().await else {
            return Ok(None);
        };
        let received = received.map_err(BrokerError)?;
        let message = Message {
            topic: received.subject.to_string(),
            body: received.payload.to_vec(),
        };
        Ok(Some(NatsDelivery { received, message }))
    }
}

/// Bounds a call that waits for an answer of the broker.
async fn limited<T, E: Into<Box<dyn Error + Send + Sync>>>(
    call: impl Future<Output = Result<T, E>>,
) -> Result<T, BrokerError> {
    match timeout(CALL_LIMIT, call).await {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(error)) => Err(BrokerError(error.into())),
        Err(slow) => Err(BrokerError(slow.into())),
    }
}

impl Broker for Nats {
    type Delivery = NatsDelivery;

    async fn receive(&self) -> Result<NatsDelivery, BrokerError> {
        loop {
            if let Some(delivery) = self.next().await? {
                return Ok(delivery);
            }
            debug!("no message arrived; asking again");
        }
    }

    async fn publish(&self, id: &str, message: &Message) -> Result<(), PublishError> {
        let request = PublishMessage::build()
            .payload(message.body.clone().into())
            .message_id(id)
            .header("Content-Type", "application/cloudevents+json");
        let send = async {
            let topic = message.topic.clone();
            self.jetstream.send_publish(topic, request).await?.await
        };
        let answer = timeout(CALL_LIMIT, send).await;
        let answer = answer.map_err(|slow| BrokerError(slow.into()))?;
        answer.map(|_| ()).map_err(|error| match error.kind() {
            PublishErrorKind::TimedOut
            | PublishErrorKind::BrokenPipe
            | PublishErrorKind::StreamNotFound
            | PublishErrorKind::MaxAckPending => BrokerError(error.into()).into(),
            _ => PublishError::Refused(error.into()),
        })
    }

    async fn oldest_waiting(&self) -> Result<Duration, BrokerError> {
        let finished = limited(self.consumer().await?.get_info()).await?;
        let next = finished.ack_floor.stream_sequence.saturating_add(1);
        let stream = limited(self.jetstream.get_stream_no_info(&self.config.stream)).await?;
        let mut oldest = Duration::ZERO;
        for topic in CONSUMED {
            let waiting = stream.get_first_raw_message_by_subject(topic, next);
            match timeout(CALL_LIMIT, waiting).await {
                Ok(Ok(message)) => {
                    let age = SystemTime::now().duration_since(message.time.into());
                    oldest = oldest.max(age.unwrap_or_default());
                }
                Ok(Err(error)) if error.kind() == RawMessageErrorKind::NoMessageFound => {}
                Ok(Err(error)) => return Err(BrokerError(error.into())),
                Err(slow) => return Err(BrokerError(slow.into())),
            }
        }
        Ok(oldest)
    }

    fn is_connected(&self) -> bool {
        self.client.connection_state() == State::Connected
    }
}

/// Message taken from the durable consumer.
#[derive(Debug)]
pub struct NatsDelivery {
    received: jetstream::Message,
    message: Message,
}

impl Delivery for NatsDelivery {
    fn message(&self) -> &Message {
        &self.message
    }

    async fn ack(self) -> Result<(), BrokerError> {
        limited(self.received.double_ack()).await
    }

    async fn give_back(self, delay: Duration) -> Result<(), BrokerError> {
        let delay = (!delay.is_zero()).then_some(delay);
        limited(self.received.ack_with(AckKind::Nak(delay))).await
    }
}
