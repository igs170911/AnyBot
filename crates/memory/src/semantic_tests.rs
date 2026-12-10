//! Tests of search by meaning: vectors made in the background, kept up to date, found, and words only before the model is ready.

use anybot_store::Db;
use anybot_tools::test_support::WordsEmbedder;

use super::*;
use crate::notes::{NoteWrite, save};
use crate::search::{Ask, search};

fn fake(name: &'static str) -> Arc<WordsEmbedder> {
    Arc::new(WordsEmbedder::new(name))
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
    let fake = fake("fake-1");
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
    let fake = fake("m1");
    let sem = Semantic::new(db.clone(), fake.clone());
    sem.sync().await.unwrap();
    assert_eq!(fake.calls(), 2);
    let c = note(&db, "C", "手機").await;
    sem.changed();
    sem.sync().await.unwrap();
    assert_eq!(fake.calls(), 3, "only the new chunk");
    assert!(sem.ready());
    // a deleted note leaves the copy in memory
    db.memory_delete(c).await.unwrap();
    sem.sync().await.unwrap();
    assert!(sem.find("電話", 5).await.iter().all(|(_, s)| *s < 0.5));
    fake.rename("m2");
    sem.sync().await.unwrap();
    // 3 so far, 1 for the question above, 2 again for the new model
    assert_eq!(fake.calls(), 6, "every chunk again for the new model");
    assert_eq!(sem.status(), Status::Ready { chunks: 2 });
}

// FR-mem-32
#[tokio::test]
async fn the_notes_most_alike_come_by_meaning() {
    let db = db("meaning-similar");
    let a = note(&db, "季度財報", "營收成長 12%").await;
    let b = note(&db, "年度預算", "預算 120 萬").await;
    note(&db, "麻糬", "貓的疫苗").await;
    let sem = Semantic::new(db.clone(), fake("m"));
    sem.sync().await.unwrap();
    let near = sem.similar_notes(a, 5);
    assert_eq!(near[0].0, b);
    assert!(near.iter().all(|(n, _)| *n != a));
    assert!(sem.similar_notes(999, 5).is_empty());
}

// FR-mem-36
#[tokio::test]
async fn the_lists_are_kept_and_the_map_gets_each_pair_once() {
    let db = db("meaning-pairs");
    let a = note(&db, "季度財報", "營收成長 12%").await;
    let b = note(&db, "年度預算", "預算 120 萬").await;
    note(&db, "麻糬", "貓的疫苗").await;
    let sem = Semantic::new(db.clone(), fake("m"));
    sem.sync().await.unwrap();
    let pairs = sem.similar_pairs(0.9);
    assert_eq!(pairs.len(), 1);
    assert_eq!((pairs[0].0, pairs[0].1), (a.min(b), a.max(b)));
    assert!(sem.similar_pairs(-1.0).len() >= 3);
    assert_eq!(db.memory_similar_lists().await.unwrap().len(), 6);
    // after a restart the kept lists are read back, not worked out again
    let again = Semantic::new(db.clone(), fake("m"));
    again.sync().await.unwrap();
    assert_eq!(again.similar_notes(a, 1)[0].0, b);
    // a deleted note leaves the lists
    db.memory_delete(b).await.unwrap();
    again.sync().await.unwrap();
    assert!(again.similar_notes(b, 5).is_empty());
    assert!(again.similar_notes(a, 5).iter().all(|(n, _)| *n != b));
}

/// With the model already on disk it is ready before the first sync: that is still "indexing", not "ready".
#[tokio::test]
async fn a_model_ready_before_the_first_count_is_not_reported_as_ready() {
    let db = db("meaning-early");
    note(&db, "A", "咖啡").await;
    let fake = fake("early");
    fake.prepare().await.unwrap();
    let sem = Semantic::new(db.clone(), fake.clone());
    assert!(matches!(sem.status(), Status::Indexing { .. }));
    sem.sync().await.unwrap();
    assert_eq!(sem.status(), Status::Ready { chunks: 1 });
}

/// Ready, then notes are written: not 「就緒」 (and the old counts are not trusted) until a sync has given them vectors, then found.
// FR-mem-10
#[tokio::test]
async fn new_notes_after_ready_are_not_ready_until_embedded_then_found() {
    let db = db("meaning-after-ready");
    note(&db, "咖啡", "早上喝手沖，淺焙").await;
    let sem = Semantic::new(db.clone(), fake("after"));
    sem.sync().await.unwrap();
    assert_eq!(sem.status(), Status::Ready { chunks: 1 });
    note(&db, "王小明", "大學同學，手機 0912-345-678").await;
    assert!(
        matches!(sem.status(), Status::Indexing { .. }),
        "a new note has no vector yet: {:?}",
        sem.status()
    );
    sem.sync().await.unwrap();
    assert_eq!(sem.status(), Status::Ready { chunks: 2 });
    let found = search(&db, Some(&sem), "電話幾號", ask()).await.unwrap();
    assert_eq!(found[0].hit.title, "王小明");
}

/// The background is woken by the write itself, well before its next look.
// FR-mem-10
#[tokio::test]
async fn a_written_note_wakes_the_background_at_once() {
    let db = db("meaning-wake");
    note(&db, "咖啡", "早上喝手沖，淺焙").await;
    let sem = Semantic::new(db.clone(), fake("wake"));
    sem.start();
    let ready = |want: i64| {
        let sem = sem.clone();
        async move {
            while sem.status() != (Status::Ready { chunks: want }) {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(3), ready(1))
        .await
        .unwrap();
    note(&db, "王小明", "大學同學，手機 0912-345-678").await;
    tokio::time::timeout(LOOK_EVERY / 2, ready(2))
        .await
        .expect("embedded without waiting for the next look");
    assert!(!sem.find("電話幾號", 5).await.is_empty());
}

// FR-mem-10: switching the model never mixes vectors of two models in one search
#[tokio::test]
async fn switching_the_model_drops_the_old_vectors_from_search_and_makes_them_again() {
    let db = db("meaning-switch");
    note(&db, "王小明", "大學同學，手機 0912-345-678").await;
    note(&db, "咖啡", "早上喝手沖，淺焙").await;
    let sem = Semantic::new(db.clone(), fake("old"));
    sem.sync().await.unwrap();
    assert_eq!(sem.status(), Status::Ready { chunks: 2 });
    assert!(!sem.find("電話幾號", 5).await.is_empty());
    assert_eq!(
        db.memory_vector_models().await.unwrap(),
        vec![("old".to_owned(), 2)]
    );

    let next = fake("new");
    sem.set_embedder(next.clone());
    // until the new model has made vectors: words only, never the old model's vectors
    assert!(!sem.ready());
    assert!(sem.find("電話幾號", 5).await.is_empty());
    let found = search(&db, Some(&sem), "電話幾號", ask()).await.unwrap();
    assert!(found.is_empty(), "no shared words, and no vectors to use");
    assert_eq!(next.calls(), 0);

    sem.sync().await.unwrap();
    assert_eq!(next.calls(), 2, "every chunk again");
    assert_eq!(sem.status(), Status::Ready { chunks: 2 });
    assert_eq!(
        db.memory_vector_models().await.unwrap(),
        vec![("new".to_owned(), 2)]
    );
    let found = search(&db, Some(&sem), "電話幾號", ask()).await.unwrap();
    assert_eq!(found[0].hit.title, "王小明");
}

/// A model that notes how far the memory says the vectors are each time it is asked for some.
#[derive(Debug)]
struct Spy {
    inner: Arc<WordsEmbedder>,
    sem: std::sync::OnceLock<Arc<Semantic>>,
    seen: Mutex<Vec<Status>>,
}

impl Embedder for Spy {
    fn model(&self) -> &str {
        self.inner.model()
    }
    fn state(&self) -> EmbedState {
        self.inner.state()
    }
    fn prepare(&self) -> anybot_tools::BoxFuture<'_, std::result::Result<(), String>> {
        self.inner.prepare()
    }
    fn embed(
        &self,
        texts: Vec<String>,
        query: bool,
    ) -> anybot_tools::BoxFuture<'_, std::result::Result<Vec<Vec<f32>>, String>> {
        if let (Some(sem), Ok(mut seen)) = (self.sem.get(), self.seen.lock()) {
            seen.push(sem.status());
        }
        self.inner.embed(texts, query)
    }
}

#[tokio::test]
async fn the_rebuild_shows_its_progress_batch_by_batch() {
    let db = db("meaning-progress");
    let all = BATCH + 3;
    for i in 0..all {
        note(&db, &format!("n{i}"), "咖啡").await;
    }
    let sem = Semantic::new(db.clone(), fake("a"));
    sem.sync().await.unwrap();
    let spy = Arc::new(Spy {
        inner: fake("b"),
        sem: std::sync::OnceLock::new(),
        seen: Mutex::new(Vec::new()),
    });
    assert!(spy.sem.set(sem.clone()).is_ok());
    sem.set_embedder(spy.clone());
    sem.sync().await.unwrap();
    let total = all as i64;
    let seen = spy.seen.lock().unwrap().clone();
    assert_eq!(seen[0], Status::Indexing { done: 0, total });
    assert_eq!(
        seen[1],
        Status::Indexing {
            done: BATCH as i64,
            total
        }
    );
    assert_eq!(sem.status(), Status::Ready { chunks: total });
}
