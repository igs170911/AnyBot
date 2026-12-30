//! What a field shows. A rich text (the reply box of Threads) tells only a mark for each paragraph and link in it; their
//! words are read from its children, so that what stands in the box is known whole before it is sent (INV-post-2).

use std::sync::atomic::{AtomicUsize, Ordering};

use anybot_tools::BoxFuture;
use zbus::Connection;

use super::{Obj, call, children, name, property, role_name};
use crate::values::{THING, put_in, things};

/// The most text that is read of one node; a longer one ends in [`THING`], as something is not read.
const MAX_CHARS: i32 = 4000;
/// How deep, and through how many nodes, a rich text is read.
const DEEP: usize = 8;
const NODES: usize = 120;

/// What a field shows: its text, else its number (a slider, a spin button).
pub(crate) async fn shown(c: &Connection, o: &Obj) -> String {
    match own(c, o).await {
        // an empty box holds nothing: what it is called is no text in it
        Some(text) if text.is_empty() => text,
        Some(text) => put_together(c, o, text, DEEP, &AtomicUsize::new(NODES)).await,
        None => property(c, o, "org.a11y.atspi.Value", "CurrentValue")
            .await
            .and_then(|v| f64::try_from(v).ok())
            .map(|f| f.to_string())
            .unwrap_or_default(),
    }
}

/// The text a node itself tells; `None` when it has none to tell.
async fn own(c: &Connection, o: &Obj) -> Option<String> {
    let count = property(c, o, "org.a11y.atspi.Text", "CharacterCount").await?;
    let n = i32::try_from(count).ok()?;
    let range = (0i32, n.min(MAX_CHARS));
    let text: Option<String> = call(c, o, "org.a11y.atspi.Text", "GetText", &range).await;
    let mut text = text.unwrap_or_default();
    if n > MAX_CHARS {
        text.push(THING);
    }
    Some(text)
}

/// `text`, a node's own, with the words of what it only marks in their places; a picture (an emoji) is told by its name.
fn put_together<'a>(
    c: &'a Connection,
    o: &'a Obj,
    text: String,
    deep: usize,
    left: &'a AtomicUsize,
) -> BoxFuture<'a, String> {
    Box::pin(async move {
        let marks = text.chars().filter(|x| *x == THING).count();
        if marks == 0 || deep == 0 {
            return text;
        }
        let kids = children(c, o).await.unwrap_or_default();
        let taken = left.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |l| {
            l.checked_sub(kids.len())
        });
        if taken.is_err() {
            return text;
        }
        let mut roles = Vec::new();
        for k in &kids {
            roles.push(role_name(c, k).await);
        }
        let mut words = Vec::new();
        for i in things(&roles, marks).unwrap_or_default() {
            let kid = &kids[i];
            words.push(match own(c, kid).await.unwrap_or_default() {
                t if t.is_empty() => name(c, kid).await.unwrap_or_default(),
                t => put_together(c, kid, t, deep - 1, left).await,
            });
        }
        put_in(&text, &words)
    })
}
