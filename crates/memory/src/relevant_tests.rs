//! Tests of which found chunks are told with a message: above the measured floor, by a name, or by many words.

use anybot_store::{ChunkHit, MemChunk};
use proptest::prelude::*;

use super::*;

fn found(title: &str, body: &str, matched: usize, cosine: Option<f64>, via: Option<&str>) -> Found {
    Found {
        hit: ChunkHit {
            chunk: MemChunk {
                id: 1,
                note_id: 1,
                idx: 0,
                heading: String::new(),
                body: body.into(),
                stale: false,
            },
            title: title.into(),
            kind: "topic".into(),
            scope: "bot".into(),
            pinned: false,
            updated_ms: 0,
            rank: 0.0,
        },
        score: 1.0,
        place: 1,
        why: Why {
            text_rank: Some(1),
            coverage: 1.0,
            vec_rank: None,
            similarity: 0.0,
            cosine,
            matched,
            fused: 1.0,
            via: via.map(str::to_owned),
            pinned: false,
            recent: false,
            stale: false,
        },
    }
}

fn titles(f: &[Found]) -> Vec<&str> {
    f.iter().map(|f| f.hit.title.as_str()).collect()
}

const FLOOR: Option<f32> = Some(0.45);

#[test]
fn a_word_in_passing_is_not_told_and_neither_is_what_it_links_to() {
    let all = vec![
        found("日誌", "使用者說可以", 1, Some(0.4), None),
        found("官網", "做購物車", 0, None, Some("日誌")),
        found("王小明", "電話 0912", 1, Some(0.6), None),
        found("A 公司", "客戶", 0, None, Some("王小明")),
    ];
    assert_eq!(titles(&about("可以", all, FLOOR)), ["王小明", "A 公司"]);
}

#[test]
fn a_name_is_told_however_little_the_model_makes_of_it() {
    let one = |body: &str| vec![found("t", body, 1, Some(0.2), None)];
    for (said, body) in [
        ("ldl", "膽固醇 LDL 145"),
        ("yubikey？", "備用的 YubiKey 放在保險箱"),
        ("rav4", "2021 年的 RAV4"),
    ] {
        assert_eq!(about(said, one(body), FLOOR).len(), 1, "{said}");
    }
    for (said, body) in [
        ("ok", "他說 OK"),
        ("next", "用 Next 做"),
        ("145", "LDL 145"),
        ("yubikey", "備用的 yubikey"),
    ] {
        assert!(about(said, one(body), FLOOR).is_empty(), "{said}");
    }
}

#[test]
fn a_word_of_the_title_is_told_and_the_same_word_in_the_text_is_not() {
    let all = vec![
        found("貓咪麻糬", "橘貓", 1, Some(0.3), None),
        found("日誌", "帶麻糬去打針", 1, Some(0.3), None),
        found("Nina Alvarez", "designer", 1, Some(0.3), None),
    ];
    assert_eq!(titles(&about("麻糬", all.clone(), FLOOR)), ["貓咪麻糬"]);
    assert_eq!(titles(&about("nina?", all, FLOOR)), ["Nina Alvarez"]);
}

proptest! {
    // INV-mem-9
    #[test]
    fn words_alone_decide_where_nothing_was_measured(
        cosine in proptest::option::of(-1.0f64..1.0), matched in 0usize..12, floor in 0.0f32..1.0,
    ) {
        let one = || vec![found("t", "可以", matched, cosine, None)];
        prop_assert_eq!(about("可以", one(), None).len(), 1, "a model nobody measured");
        let told = !about("可以", one(), Some(floor)).is_empty();
        let want = cosine.is_none_or(|c| c >= f64::from(floor)) || matched >= ENOUGH_WORDS;
        prop_assert_eq!(told, want);
    }
}
