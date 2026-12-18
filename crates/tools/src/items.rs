//! The items of a tool's array argument as the model writes them, one by one (a tool that can start before the call is complete).

use std::sync::Arc;

use serde_json::Value;
use tokio::sync::{Mutex, mpsc};

mod scan;

pub use scan::{Follow, ItemScan};

/// The side that hands over each finished item.
#[derive(Debug, Clone)]
pub struct ItemSender(mpsc::UnboundedSender<Value>);

impl ItemSender {
    /// Hand over one more item; `false` when nobody takes them any more.
    pub fn send(&self, item: Value) -> bool {
        self.0.send(item).is_ok()
    }
}

/// The items of the array a tool declared in [`crate::Tool::items_field`], in the order the model wrote them: `next` waits for the next finished one and gives `None` once the sending side is dropped (the call is complete).
#[derive(Debug, Clone)]
pub struct Items {
    rx: Arc<Mutex<mpsc::UnboundedReceiver<Value>>>,
}

impl Items {
    /// The next finished item, waiting for it; `None` when there are no more.
    pub async fn next(&self) -> Option<Value> {
        self.rx.lock().await.recv().await
    }
}

/// A sender and the [`Items`] that receive what it sends.
pub fn channel() -> (ItemSender, Items) {
    let (tx, rx) = mpsc::unbounded_channel();
    (
        ItemSender(tx),
        Items {
            rx: Arc::new(Mutex::new(rx)),
        },
    )
}

#[cfg(test)]
mod scan_tests;
#[cfg(test)]
mod tests;
