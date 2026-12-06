//! The exam of the search (NFR-mem-2): 50 questions, each with the note that
//! answers it, among realistic notes and many look-alike ones. Run it again
//! after every change to the search.

use std::sync::Arc;

use anybot_embed::LocalEmbedder;
use anybot_memory::notes::{NoteWrite, save};
use anybot_memory::search::{Ask, Found, search_all};
use anybot_memory::semantic::Semantic;
use anybot_store::Db;
use serde_json::Value;

const NAMES: [&str; 8] = [
    "吳建國",
    "黃淑芬",
    "鄭宇翔",
    "許雅婷",
    "Tom Lee",
    "Emily Chen",
    "劉怡君",
    "郭家豪",
];
const TOPICS: [&str; 8] = [
    "年度預算",
    "新官網設計",
    "供應鏈延遲",
    "員工旅遊",
    "資安稽核",
    "招募計畫",
    "API rate limit",
    "database migration",
];
const PLACES: [&str; 6] = ["台中", "高雄", "板橋", "桃園", "Singapore", "Tokyo"];

/// Look-alike notes: meetings, contacts and trips with made-up names.
fn filler(i: usize) -> (String, String) {
    let p = |a: &[&'static str], k: usize| a[(i * 7 + k * 13) % a.len()];
    match i % 3 {
        0 => (
            format!("會議紀錄 {} {i}", p(&TOPICS, 1)),
            format!(
                "和{}、{}討論{}，下次在{}開會。",
                p(&NAMES, 2),
                p(&NAMES, 3),
                p(&TOPICS, 4),
                p(&PLACES, 5)
            ),
        ),
        1 => (
            format!("{} 的聯絡資料 {i}", p(&NAMES, 1)),
            format!(
                "在{}分公司負責{}，平常用 Email 聯絡。",
                p(&PLACES, 2),
                p(&TOPICS, 3)
            ),
        ),
        _ => (
            format!("{} 出差 {i}", p(&PLACES, 1)),
            format!(
                "去{}拜訪客戶，討論{}，同行的是{}。",
                p(&PLACES, 2),
                p(&TOPICS, 3),
                p(&NAMES, 4)
            ),
        ),
    }
}

async fn write(db: &Db, title: &str, kind: &str, body: &str) -> anybot_memory::notes::Result<()> {
    save(
        db,
        NoteWrite {
            title: Some(title.into()),
            kind: Some(kind.into()),
            scope: Some("all".into()),
            body: body.into(),
            made_by: "user".into(),
            author: "user".into(),
            ..NoteWrite::default()
        },
    )
    .await
    .map(|_| ())
}

fn hit(found: &[Found], want: &str) -> bool {
    let mut notes: Vec<&str> = Vec::new();
    for f in found {
        if !notes.contains(&f.hit.title.as_str()) {
            notes.push(&f.hit.title);
        }
    }
    notes.iter().take(5).any(|t| *t == want)
}

// NFR-mem-2, FR-mem-14: the real built-in model (downloaded the first time)
#[tokio::test(flavor = "multi_thread")]
#[ignore = "downloads and runs the real model; make check-all runs it"]
async fn real_exam_finds_the_right_note_in_the_first_five() {
    let exam: Value = serde_json::from_str(include_str!("fixtures/exam.json")).unwrap();
    let db = Db::open(&anybot_store::scratch::path("memory-tests", "exam")).unwrap();
    for n in exam["notes"].as_array().unwrap() {
        let s = |k: &str| n[k].as_str().unwrap().to_owned();
        write(&db, &s("title"), &s("kind"), &s("body"))
            .await
            .unwrap();
    }
    for i in 0..600 {
        let (t, b) = filler(i);
        write(&db, &t, "topic", &b).await.unwrap();
    }
    let models =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/embed-real");
    let sem = Semantic::new(db.clone(), Arc::new(LocalEmbedder::new(&models)));
    sem.sync().await.unwrap();
    let ask = Ask {
        bot: None,
        limit: 30,
        now_ms: anybot_memory::now_ms(),
    };
    let (mut words, mut both) = (0, 0);
    let questions = exam["questions"].as_array().unwrap();
    for q in questions {
        let (text, want) = (q["q"].as_str().unwrap(), q["note"].as_str().unwrap());
        words += usize::from(hit(&search_all(&db, None, text, ask).await.unwrap(), want));
        let found = search_all(&db, Some(&sem), text, ask).await.unwrap();
        let ok = hit(&found, want);
        both += usize::from(ok);
        if !ok {
            eprintln!("miss: {text} -> {want}");
        }
    }
    eprintln!(
        "words only {words}/{}, words and meaning {both}/{}",
        questions.len(),
        questions.len()
    );
    assert!(
        both * 100 >= questions.len() * 85,
        "{both}/{}",
        questions.len()
    );
    assert!(both >= words);
}
