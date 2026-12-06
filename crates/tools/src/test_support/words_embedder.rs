//! A stand-in embedding model for tests: words of one group point the same way.

use std::sync::Mutex;

use crate::{BoxFuture, EmbedState, Embedder};

/// Groups of words that mean the same to [`WordsEmbedder`].
pub const AXES: [&[&str]; 4] = [
    &["電話", "手機", "聯絡", "0912"],
    &["咖啡", "手沖", "烘焙"],
    &["貓", "麻糬", "疫苗", "打針"],
    &["預算", "財報", "營收"],
];

/// An [`Embedder`] whose vector of a text counts the words of each group in
/// [`AXES`]: 「電話」 and 「手機」 are near, 「咖啡」 is far.
#[derive(Debug)]
pub struct WordsEmbedder {
    name: Mutex<&'static str>,
    ready: Mutex<bool>,
    calls: Mutex<usize>,
}

impl WordsEmbedder {
    /// A model called `name`, not ready until prepared.
    pub fn new(name: &'static str) -> Self {
        Self {
            name: Mutex::new(name),
            ready: Mutex::new(false),
            calls: Mutex::new(0),
        }
    }

    /// Call it another model from now on.
    pub fn rename(&self, name: &'static str) {
        if let Ok(mut n) = self.name.lock() {
            *n = name;
        }
    }

    /// Texts embedded so far.
    pub fn calls(&self) -> usize {
        self.calls.lock().map_or(0, |c| *c)
    }

    /// The vector of `text`.
    pub fn vector(text: &str) -> Vec<f32> {
        let mut v: Vec<f32> = AXES
            .iter()
            .map(|words| words.iter().filter(|w| text.contains(*w)).count() as f32)
            .collect();
        v.push(0.05);
        let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        v.iter().map(|x| x / n).collect()
    }
}

impl Embedder for WordsEmbedder {
    fn model(&self) -> &str {
        self.name.lock().map_or("", |n| *n)
    }

    fn state(&self) -> EmbedState {
        if self.ready.lock().is_ok_and(|r| *r) {
            EmbedState::Ready
        } else {
            EmbedState::Missing
        }
    }

    fn prepare(&self) -> BoxFuture<'_, Result<(), String>> {
        if let Ok(mut r) = self.ready.lock() {
            *r = true;
        }
        Box::pin(async { Ok(()) })
    }

    fn embed(
        &self,
        texts: Vec<String>,
        _query: bool,
    ) -> BoxFuture<'_, Result<Vec<Vec<f32>>, String>> {
        if let Ok(mut c) = self.calls.lock() {
            *c += texts.len();
        }
        Box::pin(async move { Ok(texts.iter().map(|t| Self::vector(t)).collect()) })
    }
}
