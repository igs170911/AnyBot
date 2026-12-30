use proptest::prelude::*;

use super::*;

const WHOLE: &str = "https://s.shopee.tw/6AmGasI06z";

fn known() -> Vec<String> {
    [
        WHOLE,
        "https://s.shopee.tw/W7lvyhJg2",
        "https://www.threads.com/@a/post/D1",
    ]
    .map(str::to_owned)
    .to_vec()
}

#[test]
fn links_are_found_in_chinese_text_and_without_what_the_sentence_adds() {
    let text = "防踢被：https://s.shopee.tw/6AmGasI06z\n看(https://a.tw/b)。或https://a.tw/c，http://d.tw/e.";
    assert_eq!(
        links(text),
        [WHOLE, "https://a.tw/b", "https://a.tw/c", "http://d.tw/e"]
    );
    assert_eq!(
        links("https://a.tw/bhttps://a.tw/c"),
        ["https://a.tw/b", "https://a.tw/c"]
    );
    assert!(links("沒有連結 http 和 a.tw/b").is_empty());
}

#[test]
fn a_link_with_chinese_in_it_and_a_title_stay_in_one_piece() {
    let text = "買 https://shopee.tw/寶寶-i.12.34，見 [[瀏覽器 規定]] 和 [[沒有結尾";
    let kept: Vec<&str> = whole_spans(text).into_iter().map(|r| &text[r]).collect();
    assert_eq!(kept, ["https://shopee.tw/寶寶-i.12.34", "[[瀏覽器 規定]]"]);
}

// INV-post-1
#[test]
fn a_link_cut_short_is_told_with_the_whole_one() {
    let known = known();
    for cut in [
        "https://s.shopee.tw/6AmG",
        "看這個 s.shopee.tw/6AmGasI 很好用",
        "S.shopee.tw/6",
    ] {
        assert_eq!(cut_link(cut, &known).map(|(_, w)| w), Some(WHOLE), "{cut}");
    }
}

#[test]
fn a_whole_link_another_page_and_a_link_nobody_knows_are_not_cut() {
    let known = known();
    for fine in [
        WHOLE,
        "s.shopee.tw/6AmGasI06z",
        "https://s.shopee.tw/6AmGasI06z/",
        "https://s.shopee.tw/other",
        "https://www.threads.com/@a",
        "https://www.threads.com/",
        "s.shopee.tw",
        "1/2 杯水",
        "",
    ] {
        assert_eq!(cut_link(fine, &known), None, "{fine}");
    }
    // a page that is known itself is not a piece of the next one
    let two = ["https://a.tw/1".to_owned(), "https://a.tw/12".to_owned()];
    assert_eq!(cut_link("https://a.tw/1", &two), None);
}

proptest! {
    // INV-post-1: wherever a link is cut inside its last word, it is found
    #[test]
    fn every_cut_inside_the_code_of_a_short_link_is_found(
        code in "[A-Za-z0-9]{2,12}", at in 1usize..12, before in "[ \n]?[\u{4e00}-\u{4e20}]{0,5}[ \n]?",
    ) {
        let whole = format!("https://s.shopee.tw/{code}");
        let at = at.min(code.len() - 1);
        let text = format!("{before}https://s.shopee.tw/{} 好用", &code[..at]);
        let known = [whole.clone()];
        prop_assert_eq!(cut_link(&text, &known).map(|(_, w)| w), Some(whole.as_str()));
        prop_assert_eq!(cut_link(&format!("{before}{whole} 好用"), &known), None);
    }

    #[test]
    fn spans_are_in_the_text_in_order_and_links_never_fail(text in ".{0,80}") {
        let mut last = 0;
        for r in whole_spans(&text) {
            prop_assert!(r.start >= last && r.end <= text.len());
            last = r.start;
            prop_assert!(!text[r].is_empty());
        }
        let _ = (links(&text), cut_link(&text, &[]));
    }
}
