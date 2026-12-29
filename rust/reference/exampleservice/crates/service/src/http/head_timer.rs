//! Separate limits for an idle connection and for a slow request head.
//!
//! hyper has one timer for both. It starts when hyper waits for the next head,
//! so a limit of a few seconds would also close idle connections that the proxy
//! in front is about to reuse, and the client would get a 502. This timer runs
//! for the idle limit, and moves to the head limit when a head begins to
//! arrive.

use std::{
    pin::Pin,
    sync::{Arc, Mutex, PoisonError},
    task::{Context, Poll},
    time::{Duration, Instant},
};

use hyper::rt::{Sleep, Timer};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    time,
};
use tokio_util::io::InspectReader;

/// Arrival of the head that one connection waits for.
#[derive(Debug, Clone)]
pub(super) struct HeadTimer {
    limit: Duration,
    began: Arc<Mutex<Option<Instant>>>,
}

impl HeadTimer {
    /// Starts at once, because a new connection has a request to send. A client
    /// that connects and stays silent does not get the idle limit.
    pub(super) fn new(limit: Duration) -> Self {
        Self {
            limit,
            began: Arc::new(Mutex::new(Some(Instant::now()))),
        }
    }

    /// Reports the first bytes of each head to this timer.
    pub(super) fn watch<I: AsyncRead + AsyncWrite + Unpin>(
        &self,
        io: I,
    ) -> impl AsyncRead + AsyncWrite + Unpin + use<I> {
        let timer = self.clone();
        InspectReader::new(io, move |_: &[u8]| {
            timer.update(|began| began.or_else(|| Some(Instant::now())));
        })
    }

    fn update(&self, change: impl FnOnce(Option<Instant>) -> Option<Instant>) -> Option<Instant> {
        // The critical section is one assignment, so a poisoned value is valid.
        let mut began = self.began.lock().unwrap_or_else(PoisonError::into_inner);
        *began = change(*began);
        *began
    }
}

impl Timer for HeadTimer {
    fn sleep(&self, duration: Duration) -> Pin<Box<dyn Sleep>> {
        self.sleep_until(Instant::now() + duration)
    }

    fn sleep_until(&self, idle: Instant) -> Pin<Box<dyn Sleep>> {
        Box::pin(HeadSleep {
            timer: self.clone(),
            sleep: Box::pin(time::sleep_until(idle.into())),
        })
    }

    /// hyper calls this when it waits for another head on an open connection.
    fn reset(&self, sleep: &mut Pin<Box<dyn Sleep>>, idle: Instant) {
        self.update(|_| None);
        *sleep = self.sleep_until(idle);
    }
}

struct HeadSleep {
    timer: HeadTimer,
    sleep: Pin<Box<time::Sleep>>,
}

impl Future for HeadSleep {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if let Some(began) = self.timer.update(|began| began) {
            let limit = time::Instant::from(began + self.timer.limit);
            if limit < self.sleep.deadline() {
                self.sleep.as_mut().reset(limit);
            }
        }
        self.sleep.as_mut().poll(cx)
    }
}

impl Sleep for HeadSleep {}
