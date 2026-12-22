//! Tests of what a Bot has with it every turn, and of what does not fit.

use proptest::prelude::*;

use super::*;
use crate::context::found_text;
use crate::notes::{self, NoteWrite};

fn write(title: &str, body: &str, scope: &str, pinned: bool) -> NoteWrite {
    NoteWrite {
        title: Some(title.into()),
        body: body.into(),
        owner_bot: Some(1),
        scope: Some(scope.into()),
        pinned: Some(pinned),
        made_by: "user".into(),
        author: "user".into(),
        ..NoteWrite::default()
    }
}

fn db(name: &str) -> Db {
    Db::open(&anybot_store::scratch::path("memory-tests", name)).unwrap()
}

// INV-mem-7
#[tokio::test]
async fn what_does_not_fit_is_named_in_the_prompt_and_found_by_search() {
    let db = db("always-left");
    let long = "很長的規定".repeat(300);
    for (title, body, pinned) in [
        ("舊合約", format!("解約金三萬元。\n\n{long}"), true),
        ("新合約", long.clone(), true),
        ("習慣", "早上喝咖啡".to_owned(), true),
    ] {
        notes::save(&db, write(title, &body, "bot", pinned))
            .await
            .unwrap();
    }
    let a = Always::of(&db, 1).await;
    let titles = |n: &[MemNote]| n.iter().map(|n| n.title.clone()).collect::<Vec<_>>();
    assert_eq!(titles(&a.told), ["習慣", "新合約"]);
    assert_eq!(titles(&a.left), ["舊合約"]);
    let text = a.text();
    assert!(!text.contains("解約金") && text.contains("〔舊合約〕"));
    assert!(tokens(&text) < BUDGET + 60);
    let found = found_text(&db, None, 1, "解約金多少", crate::now_ms()).await;
    assert!(found.text().contains("解約金三萬元"));
    assert_eq!(left_out(&db, Some(1)).await, HashSet::from([a.left[0].id]));
    assert!(left_out(&db, Some(2)).await.is_empty());
}

#[tokio::test]
async fn a_pin_goes_before_what_all_bots_share() {
    let db = db("always-pin");
    let half = "字".repeat(1_200);
    notes::save(&db, write("釘著", &half, "bot", true))
        .await
        .unwrap();
    notes::save(&db, write("關於你", &half, "all", false))
        .await
        .unwrap();
    let a = Always::of(&db, 1).await;
    assert_eq!(a.told[0].title, "釘著");
    assert_eq!(a.left[0].title, "關於你");
    assert_eq!(Always::of(&db, 0).await.told[0].title, "關於你");
}

async fn holds(sizes: &[(usize, bool)]) {
    let db = db("always-prop");
    for (i, (size, pinned)) in sizes.iter().enumerate() {
        let scope = if *pinned { "bot" } else { "all" };
        let note = write(&format!("筆記{i}"), &"字".repeat(*size), scope, *pinned);
        notes::save(&db, note).await.unwrap();
    }
    let a = Always::of(&db, 1).await;
    let told: usize = a.told.iter().map(cost).sum();
    assert!(told <= BUDGET);
    assert_eq!(a.told.len() + a.left.len(), sizes.len());
    assert_eq!(a.left.is_empty(), a.wanted() <= BUDGET);
    let pins: usize = a.told.iter().filter(|n| n.pinned).map(cost).sum();
    for n in &a.left {
        let room = if n.pinned { pins } else { told };
        assert!(room + cost(n) > BUDGET, "{} would have fitted", n.title);
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]
    // INV-mem-7
    #[test]
    fn the_notes_of_every_turn_never_take_more_than_the_budget(
        sizes in proptest::collection::vec((1usize..1_500, any::<bool>()), 0..7),
    ) {
        tokio::runtime::Runtime::new().unwrap().block_on(holds(&sizes));
    }
}
