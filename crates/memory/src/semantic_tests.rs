//! Tests of search by meaning: vectors made in the background, kept up to date, found, and words only before the model is ready.

use std::sync::Mutex;

use anybot_store::Db;
use anybot_tools::{BoxFuture, EmbedState, Embedder};

use super::*;
use crate::notes::{NoteWrite, save};
use crate::search::{Ask, search};

/// Words that point the same way: a stand-in for a real model.
const AXES: [&[&str]; 4] = [
    &["電話", "手機", "聯絡", "0912"],
    &["咖啡", "手沖", "烘焙"],
    &["貓", "麻糬", "疫苗", "打針"],
    &["預算", "財報", "營收"],
];

pub(crate) struct Fake {
    name: Mutex<String>,
    ready: Mutex<bool>,
    pub(crate) calls: Mutex<usize>,
}

impl Fake {
    pub(crate) fn new(name: &str) -> Arc<Self> {
        Arc::new(Self {
            name: Mutex::new(name.into()),
            ready: Mutex::new(false),
            calls: Mutex::new(0),
        })
    }

    fn rename(&self, name: &str) {
        *self.name.lock().unwrap() = name.into();
    }
}

fn vector(text: &str) -> Vec<f32> {
    let mut v: Vec<f32> = AXES
        .iter()
        .map(|words| words.iter().filter(|w| text.contains(*w)).count() as f32)
        .collect();
    v.push(0.05);
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    v.iter().map(|x| x / n).collect()
}

impl Embedder for Fake {
    fn model(&self) -> &str {
        // the name lives as long as the fake; tests rename it only between syncs
        Box::leak(self.name.lock().unwrap().clone().into_boxed_str())
    }

    fn state(&self) -> EmbedState {
        if *self.ready.lock().unwrap() {
            EmbedState::Ready
        } else {
            EmbedState::Missing
        }
    }

    fn prepare(&self) -> BoxFuture<'_, std::result::Result<(), String>> {
        *self.ready.lock().unwrap() = true;
        Box::pin(async { Ok(()) })
    }

    fn embed(
        &self,
        texts: Vec<String>,
        _query: bool,
    ) -> BoxFuture<'_, std::result::Result<Vec<Vec<f32>>, String>> {
        *self.calls.lock().unwrap() += texts.len();
        Box::pin(async move { Ok(texts.iter().map(|t| vector(t)).collect()) })
    }
}

fn db(name: &str) -> Db {
    Db::open(&anybot_store::scratch::path("memory-tests", name)).unwrap()
}

pub(crate) async fn note(db: &Db, title: &str, body: &str) -> i64 {
    save(
        db,
        NoteWrite {
            title: Some(title.into()),
            body: body.into(),
            scope: Some("all".into()),
            made_by: "user".into(),
            author: "user".into(),
            ..NoteWrite::default()
        },
    )
    .await
    .unwrap()
    .id
}

fn ask() -> Ask {
    Ask {
        bot: Some(1),
        limit: 5,
        now_ms: crate::now_ms(),
    }
}

// FR-mem-10, FR-mem-14
#[tokio::test]
async fn words_only_until_the_model_is_ready_then_meaning_finds_a_paraphrase() {
    let db = db("meaning");
    note(&db, "王小明", "大學同學，手機 0912-345-678").await;
    note(&db, "咖啡", "早上喝手沖，淺焙").await;
    let fake = Fake::new("fake-1");
    let sem = Semantic::new(db.clone(), fake.clone());
    assert_eq!(sem.status(), Status::Waiting);
    // before: the question shares no words with the note
    let before = search(&db, Some(&sem), "電話幾號", ask()).await.unwrap();
    assert!(before.is_empty());
    sem.sync().await.unwrap();
    assert_eq!(sem.status(), Status::Ready { chunks: 2 });
    let after = search(&db, Some(&sem), "電話幾號", ask()).await.unwrap();
    assert_eq!(after[0].hit.title, "王小明");
    assert_eq!(after[0].why.vec_rank, Some(1));
    assert!(after[0].why.similarity > 0.9);
    assert_eq!(after[0].why.text_rank, None);
    assert!(
        after.iter().all(|f| f.hit.title != "咖啡"),
        "far meaning does not count"
    );
}

// FR-mem-10, NFR-mem-6
#[tokio::test]
async fn only_new_chunks_are_embedded_and_a_new_model_makes_them_all_again() {
    let db = db("meaning-sync");
    note(&db, "A", "咖啡").await;
    note(&db, "B", "貓").await;
    let fake = Fake::new("m1");
    let sem = Semantic::new(db.clone(), fake.clone());
    sem.sync().await.unwrap();
    assert_eq!(*fake.calls.lock().unwrap(), 2);
    let c = note(&db, "C", "手機").await;
    sem.changed();
    sem.sync().await.unwrap();
    assert_eq!(*fake.calls.lock().unwrap(), 3, "only the new chunk");
    assert!(sem.ready());
    // a deleted note leaves the copy in memory
    db.memory_delete(c).await.unwrap();
    sem.sync().await.unwrap();
    assert!(sem.find("電話", 5).await.iter().all(|(_, s)| *s < 0.5));
    fake.rename("m2");
    sem.sync().await.unwrap();
    // 3 so far, 1 for the question above, 2 again for the new model
    assert_eq!(
        *fake.calls.lock().unwrap(),
        6,
        "every chunk again for the new model"
    );
    assert_eq!(sem.status(), Status::Ready { chunks: 2 });
}

// FR-mem-32
#[tokio::test]
async fn the_notes_most_alike_come_by_meaning() {
    let db = db("meaning-similar");
    let a = note(&db, "季度財報", "營收成長 12%").await;
    let b = note(&db, "年度預算", "預算 120 萬").await;
    note(&db, "麻糬", "貓的疫苗").await;
    let sem = Semantic::new(db.clone(), Fake::new("m"));
    sem.sync().await.unwrap();
    let near = sem.similar_notes(a, 5);
    assert_eq!(near[0].0, b);
    assert!(near.iter().all(|(n, _)| *n != a));
    assert!(sem.similar_notes(999, 5).is_empty());
}

#[test]
fn vectors_go_to_bytes_and_back() {
    let v = vec![0.5f32, -0.25, 1.0];
    assert_eq!(decode(&encode(&v)), v);
    let (q, s) = quantize(&[0.0, 0.0]);
    assert_eq!((q, s), (vec![0, 0], 0.0));
}
