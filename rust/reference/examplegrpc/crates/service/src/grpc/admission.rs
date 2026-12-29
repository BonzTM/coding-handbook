//! A limit on open connections, which `tonic` does not offer.

use std::{
    io,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll, ready},
    time::Duration,
};

use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::{TcpListener, TcpStream},
    sync::{OwnedSemaphorePermit, Semaphore},
    time::{Sleep, sleep},
};
use tokio_stream::{Stream, StreamExt};
use tonic::transport::server::{Connected, TcpConnectInfo, TcpIncoming};

// The HTTP/2 handshake has no limit of its own. A client that connects and stays
// silent would hold its slot.
const FIRST_BYTES: Duration = Duration::from_secs(10);

/// Accepts at most `limit` connections at a time.
///
/// One more client can be accepted and then waits for a slot. The others queue
/// in the kernel backlog.
pub(super) fn admit(
    listener: TcpListener,
    limit: usize,
) -> impl Stream<Item = io::Result<Admitted>> {
    let slots = Arc::new(Semaphore::new(limit));
    // Small frames must not wait for the acknowledgement of earlier ones.
    let incoming = TcpIncoming::from(listener).with_nodelay(Some(true));
    incoming.then(move |accepted| {
        let slots = Arc::clone(&slots);
        async move {
            let stream = accepted?;
            let slot = slots.acquire_owned().await.map_err(io::Error::other)?;
            Ok(Admitted {
                stream,
                silence: Some(Box::pin(sleep(FIRST_BYTES))),
                _slot: slot,
            })
        }
    })
}

/// A connection that gives its slot back when it closes.
#[derive(Debug)]
pub(super) struct Admitted {
    stream: TcpStream,
    /// Runs until the client sends its first bytes.
    silence: Option<Pin<Box<Sleep>>>,
    _slot: OwnedSemaphorePermit,
}

impl Connected for Admitted {
    type ConnectInfo = TcpConnectInfo;

    fn connect_info(&self) -> TcpConnectInfo {
        self.stream.connect_info()
    }
}

impl AsyncRead for Admitted {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let read = Pin::new(&mut self.stream).poll_read(cx, buffer);
        if read.is_ready() {
            self.silence = None;
        } else if let Some(silence) = &mut self.silence {
            ready!(silence.as_mut().poll(cx));
            return Poll::Ready(Err(io::ErrorKind::TimedOut.into()));
        }
        read
    }
}

impl AsyncWrite for Admitted {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.stream).poll_write(cx, bytes)
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        parts: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.stream).poll_write_vectored(cx, parts)
    }

    fn is_write_vectored(&self) -> bool {
        self.stream.is_write_vectored()
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        time::timeout,
    };

    use super::*;

    async fn connect() -> (TcpStream, Admitted) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let mut incoming = Box::pin(admit(listener, 1));
        let (client, server) = tokio::join!(TcpStream::connect(addr), incoming.next());
        (client.unwrap(), server.unwrap().unwrap())
    }

    #[tokio::test(start_paused = true)]
    async fn silent_clients_are_disconnected() {
        let (_silent, mut server) = connect().await;
        let read = timeout(FIRST_BYTES * 2, server.read_u8()).await;
        let error = read.expect("the limit must end the read").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    }

    /// Keep-alive pings find a client that is silent later.
    #[tokio::test(start_paused = true)]
    async fn a_client_that_has_spoken_may_pause() {
        let (mut client, mut server) = connect().await;
        client.write_u8(1).await.unwrap();
        server.read_u8().await.unwrap();
        let read = timeout(FIRST_BYTES * 2, server.read_u8()).await;
        assert!(read.is_err(), "the connection must stay open");
    }
}
