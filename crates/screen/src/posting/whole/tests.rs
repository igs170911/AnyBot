use proptest::prelude::*;

use super::*;

const LINK: &str = "https://s.shopee.tw/6AmGasI06z";
const COMMENT: &str = "我家寶寶也是這樣，後來換這件就好了\n防踢被：https://s.shopee.tw/6AmGasI06z\n童裝：https://s.shopee.tw/W7lvyhJg2";

fn el(key: &str, role: &str, name: &str) -> Element {
    Element {
        key: key.into(),
        role: role.into(),
        name: name.into(),
        ..Element::default()
    }
}

fn reply() -> Element {
    el("box", "entry", "回覆")
}

/// What is told of the box after `did`, when it shows `shown`.
fn told(shown: &str, did: impl FnOnce(&Whole)) -> Option<String> {
    let w = Whole::default();
    did(&w);
    w.with(1, |p| lacking(shown, Some("box"), &p.pieces))
}

// INV-post-2: 12-27, only the last line of the comment reached the box
#[test]
fn a_box_with_only_the_last_line_or_half_a_link_is_not_whole() {
    let typed = |w: &Whole| {
        w.put(1, COMMENT, None, false);
    };
    assert_eq!(told(COMMENT, typed), None);
    let first = COMMENT.lines().next().unwrap();
    assert_eq!(
        told("童裝：https://s.shopee.tw/W7lvyhJg2", typed).as_deref(),
        Some(first)
    );
    let half = COMMENT.replace("6AmGasI06z", "6AmG");
    assert_eq!(told(&half, typed).as_deref(), COMMENT.lines().nth(1));
    assert_eq!(told("", typed).as_deref(), Some(first));
    // what the box shows in its own way is whole: paragraphs, spaces, a mention's full name
    assert_eq!(told(&COMMENT.replace('\n', "\n\n "), typed), None);
    let mention = |w: &Whole| {
        w.put(1, "@ann 謝謝你的分享，我也想試試看這個", None, false);
    };
    assert_eq!(
        told("@ann_lee.tw 謝謝你的分享，我也想試試看這個", mention),
        None
    );
}

#[test]
fn a_piece_lost_whole_is_missed_even_when_the_next_one_arrived() {
    let lines: Vec<&str> = COMMENT.lines().collect();
    let two = |w: &Whole| {
        w.clicked(1, Some(&reply()), false);
        w.put(1, lines[0], None, false);
        w.pressed(1, "shift+Return");
        // the box is clicked again: still the same box
        w.clicked(1, Some(&reply()), false);
        w.put(1, lines[2], None, false);
    };
    assert_eq!(told(lines[2], two).as_deref(), Some(lines[0]));
    assert_eq!(told(&[lines[0], lines[2]].join("\n"), two), None);
}

#[test]
fn what_was_meant_for_something_else_or_taken_out_again_is_not_missed() {
    // an address, a search, and a draft on another page that has the same link
    let elsewhere = |w: &Whole| {
        w.pressed(1, "ctrl+l");
        w.put(1, "https://www.threads.com/search?q=1", None, false);
        w.pressed(1, "Return");
        w.put(1, "尿布", Some(&el("s", "search box", "搜尋")), true);
        w.put(1, &format!("上一篇的草稿寫到一半\n{LINK}"), None, false);
        w.clicked(1, Some(&el("b", "button", "回覆")), false);
        w.put(1, &format!("這一篇\n{LINK}"), None, false);
    };
    assert_eq!(told(&format!("這一篇\n{LINK}"), elsewhere), None);
    for key in ["ctrl+a", "ctrl+z", "BackSpace", "alt+Left"] {
        let again = |w: &Whole| {
            w.put(1, "打錯的字", None, false);
            w.pressed(1, key);
            w.put(1, "好", None, false);
        };
        assert_eq!(told("好", again), None, "{key}");
    }
    let replaced = |w: &Whole| {
        w.put(1, "舊的", Some(&reply()), true);
        w.put(1, "新的", Some(&reply()), true);
    };
    assert_eq!(told("新的", replaced), None);
    assert!(paste_key("ctrl+v") && paste_key("ctrl+shift+v") && !paste_key("v"));
}

proptest! {
    // INV-post-5: 12-31, the link went into the middle of the line before it, and nothing in the box was missing
    #[test]
    fn a_line_that_went_into_another_one_is_not_whole(
        line in "[\u{4e00}-\u{4e40}]{2,40}", first in "[\u{4e41}-\u{4e80}]{1,12}",
        code in "[A-Za-z0-9]{6,10}", at in any::<prop::sample::Index>(), named in any::<bool>(),
    ) {
        let link = format!("https://s.shopee.tw/{code}");
        let typed = |w: &Whole| {
            let into = reply();
            w.put(1, &first, Some(&into), true);
            for more in [&line, &link] {
                w.pressed(1, "shift+Return");
                w.put(1, more, named.then_some(&into), false);
            }
        };
        prop_assert_eq!(told(&format!("{first}\n{line}\n{link}"), typed), None);
        let letters: Vec<char> = line.chars().collect();
        let (a, b) = letters.split_at(1 + at.index(letters.len() - 1));
        let (a, b): (String, String) = (a.iter().collect(), b.iter().collect());
        prop_assert_eq!(told(&format!("{first}\n{a}{link}{b}"), typed), Some(line.clone()));
    }

    // INV-post-2: whatever part is lost, from one letter up, wherever it is
    #[test]
    fn any_lost_part_is_found_and_the_whole_text_is_not_refused(
        lines in proptest::collection::vec("[\u{4e00}-\u{4e40}]{1,12}", 1..5),
        code in "[A-Za-z0-9]{6,10}", from in any::<prop::sample::Index>(), some in 1usize..40,
    ) {
        let text = format!("{}\nhttps://s.shopee.tw/{code}", lines.join("\n"));
        let typed = |w: &Whole| {
            w.put(1, &text, Some(&reply()), true);
        };
        prop_assert_eq!(told(&text, typed), None);
        let mut shown: Vec<char> = text.chars().collect();
        let from = from.index(shown.len());
        let lost: Vec<char> = shown.drain(from..(from + some).min(shown.len())).collect();
        prop_assume!(lost.iter().any(|c| c.is_alphanumeric()));
        let shown: String = shown.into_iter().collect();
        prop_assert!(told(&shown, typed).is_some(), "{shown:?} was let through");
    }
}
