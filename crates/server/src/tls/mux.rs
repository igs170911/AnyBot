//! One port for both protocols: look at the first byte of each connection, 0x16 is TLS.

use std::io;
use std::net::SocketAddr;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use axum::extract::connect_info::Connected;
use axum::serve::{IncomingStream, Listener};
use rustls::server::Acceptor;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio_rustls::LazyConfigAcceptor;
use tokio_rustls::server::TlsStream;

use super::Tls;

/// First byte of a TLS handshake record.
const TLS_HANDSHAKE: u8 = 0x16;
/// How long a new connection may stay silent before it is dropped.
const FIRST_BYTE_WAIT: Duration = Duration::from_secs(10);

/// Who is on the other end and whether the connection is encrypted.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Peer {
    pub addr: SocketAddr,
    pub secure: bool,
}

/// An accepted connection, plain or TLS.
pub(crate) enum MuxIo {
    Plain(TcpStream),
    Secure(Box<TlsStream<TcpStream>>),
}

impl AsyncRead for MuxIo {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_read(cx, buf),
            Self::Secure(s) => Pin::new(s).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for MuxIo {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_write(cx, buf),
            Self::Secure(s) => Pin::new(s).poll_write(cx, buf),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_flush(cx),
            Self::Secure(s) => Pin::new(s).poll_flush(cx),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_shutdown(cx),
            Self::Secure(s) => Pin::new(s).poll_shutdown(cx),
        }
    }
}

/// A listener that hands out plain and TLS connections from one socket.
pub(crate) struct Mux {
    rx: mpsc::Receiver<(MuxIo, Peer)>,
    local: SocketAddr,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Mux {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Mux {
    /// Start accepting on `listener`; TLS connections use whatever certificate `tls` has now.
    pub(crate) fn new(listener: TcpListener, tls: Tls) -> io::Result<Self> {
        let local = listener.local_addr()?;
        let (tx, rx) = mpsc::channel(64);
        let task = tokio::spawn(accept_loop(listener, tls, tx));
        Ok(Self { rx, local, task })
    }
}

async fn accept_loop(listener: TcpListener, tls: Tls, tx: mpsc::Sender<(MuxIo, Peer)>) {
    loop {
        match listener.accept().await {
            Ok((stream, addr)) => {
                let (tls, tx) = (tls.clone(), tx.clone());
                tokio::spawn(async move {
                    if let Some(found) = sort_out(stream, addr, &tls).await {
                        let _ = tx.send(found).await;
                    }
                });
            }
            Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
        }
    }
}

/// Peek at the first byte; for TLS finish the handshake. `None` drops the connection.
async fn sort_out(stream: TcpStream, addr: SocketAddr, tls: &Tls) -> Option<(MuxIo, Peer)> {
    let mut first = [0u8; 1];
    let seen = tokio::time::timeout(FIRST_BYTE_WAIT, stream.peek(&mut first))
        .await
        .ok()?
        .ok()?;
    if seen == 0 {
        return None;
    }
    if first[0] != TLS_HANDSHAKE {
        return Some((
            MuxIo::Plain(stream),
            Peer {
                addr,
                secure: false,
            },
        ));
    }
    let start = tokio::time::timeout(
        FIRST_BYTE_WAIT,
        LazyConfigAcceptor::new(Acceptor::default(), stream),
    )
    .await
    .ok()?
    .ok()?;
    // a hand says so in its hello and is answered with the certificate made for hands
    let from_hand = start
        .client_hello()
        .alpn()
        .is_some_and(|mut a| a.any(|p| p == anybot_machine::pin::ALPN));
    let config = if from_hand {
        tls.machine_config()?
    } else {
        tls.config()?
    };
    let done = tokio::time::timeout(FIRST_BYTE_WAIT, start.into_stream(config))
        .await
        .ok()?
        .ok()?;
    Some((MuxIo::Secure(Box::new(done)), Peer { addr, secure: true }))
}

impl Listener for Mux {
    type Io = MuxIo;
    type Addr = Peer;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        match self.rx.recv().await {
            Some(found) => found,
            // The accept task only ends when the Mux is dropped.
            None => std::future::pending().await,
        }
    }

    fn local_addr(&self) -> io::Result<Self::Addr> {
        Ok(Peer {
            addr: self.local,
            secure: false,
        })
    }
}

impl Connected<IncomingStream<'_, Mux>> for Peer {
    fn connect_info(stream: IncomingStream<'_, Mux>) -> Self {
        *stream.remote_addr()
    }
}

#[cfg(test)]
#[path = "mux_tests.rs"]
mod tests;
