//! Two ends of one D-Bus line for the tests: what a desktop would serve, and who asks it.

use zbus::{Connection, Guid, connection::Builder};

pub(crate) struct Pair {
    /// The desktop's end: tests put what it serves on it.
    pub served: Connection,
    /// The end that asks.
    pub asks: Connection,
}

pub(crate) async fn pair() -> Pair {
    let (a, b) = tokio::net::UnixStream::pair().unwrap();
    let guid = Guid::generate();
    let served = Builder::unix_stream(a).server(guid).unwrap().p2p().build();
    let asks = Builder::unix_stream(b).p2p().build();
    let (served, asks) = tokio::join!(served, asks);
    Pair {
        served: served.unwrap(),
        asks: asks.unwrap(),
    }
}
