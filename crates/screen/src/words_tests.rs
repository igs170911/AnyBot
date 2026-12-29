//! The sentences the screen tool writes for the model.

use super::*;
use serde_json::json;

// FR-scr-16
#[test]
fn the_notes_teach_the_bot_to_ask_the_person_to_take_over_with_a_question_card() {
    assert!(NOTE_HANDOFF.contains("hand_over_computer") && NOTE_HANDOFF.contains("done_when"));
    assert!(given_back().contains("screenshot"));
    // #700: system permission and password dialogs are the person's to answer
    assert!(NOTE_HANDOFF.contains("權限") && NOTE_HANDOFF.contains("不要替他按"));
    // #700: a shortcut goes to the program in front, which may have changed
    assert!(NOTE_KEYS.contains("ctrl+w") && NOTE_KEYS.contains("最前面"));
}

// #696 sent web pages to the browser tool; 12-12 the user: with a desktop, only the person's own browser on it (one
// place to log in), the browser tool only where there is none. Never by guessed points of a screenshot.
#[test]
fn web_pages_go_to_the_browser_tool_when_there_is_one_else_to_the_persons_own_browser() {
    assert!(DESC.contains("有 browser 工具時網頁上的事用 browser"));
    assert!(DESC.contains("用使用者自己的瀏覽器做"));
    assert!(DESC.contains("不要看截圖猜座標"));
    for text in [NOTE_OPEN, HAND_DESC] {
        assert!(!text.contains("使用者平常的瀏覽器"), "{text}");
    }
}

#[test]
fn every_reason_the_screen_is_not_ready_has_a_sentence_with_its_details() {
    let say = |code: &str, params: Value| not_ready(&NotReady::with(code, params));
    assert!(say("download_failed", json!({"why": "連不上"})).contains("連不上"));
    let mac = say(
        "mac_permission",
        json!({"missing": ["screen_recording"], "app": "AnyBot"}),
    );
    assert!(
        mac.contains("「AnyBot」") && mac.contains("打開權限設定"),
        "{mac}"
    );
    let unknown = say("mac_permission", json!({"missing": ["accessibility"]}));
    assert!(unknown.contains("啟動 AnyBot 的程式"), "{unknown}");
    assert!(say("permission", json!({"which": "輔助使用"})).contains("輔助使用"));
    for code in [
        "no_driver",
        "no_adapter",
        "no_desktop",
        "bad_checksum",
        "no_background",
        "portal_declined",
        "portal_no_answer",
        "portal_missing",
        "screen_asleep",
    ] {
        assert!(
            say(code, Value::Null).starts_with("螢幕操作還沒準備好："),
            "{code}"
        );
    }
    assert!(say("something_new", Value::Null).contains("something_new"));
}

#[test]
fn the_short_sentences_carry_their_arguments() {
    assert!(header("Writer", "", 10, 20).contains("10×20"));
    assert!(header("Writer", "doc", 10, 20).contains("（doc）"));
    assert!(front_changed("A", "B").contains('A') && front_changed("A", "B").contains('B'));
    assert!(bad_steps(40).contains("40"));
    assert!(
        queue_gave_up("小幫手", 10).contains("小幫手") && queue_gave_up("a", 10).contains("10")
    );
    assert!(own_desk("小幫手", ":91").contains(":91") && queue_stopped().contains("排隊"));
    assert!(stopped().contains("停止"));
    assert!(opened("Writer").contains("Writer"));
    assert!(opened_not_front("Writer", "Term", 20).contains("20 秒內最前面的還是 Term"));
}

#[test]
fn a_screen_that_is_not_ready_says_which_way_it_is_not() {
    // INV-live-13
    let stop = not_ready(&NotReady::new("stops_sharing"));
    assert!(stop.contains("停止分享螢幕") && stop.contains("不要再按"));
    let own = not_ready(&NotReady::new("own_window"));
    assert_eq!(own, OWN_WINDOW);
    let adapter = not_ready(&NotReady::new("no_adapter"));
    let driver = not_ready(&NotReady::new("no_driver"));
    assert!(!adapter.is_empty() && adapter != driver);
    let bare = not_ready(&NotReady::new("no_desktop"));
    let tried = not_ready(&NotReady::with(
        "no_desktop",
        serde_json::json!({"tried": "wayland-0, :0"}),
    ));
    assert!(tried.contains("wayland-0, :0") && !bare.contains("wayland-0"));
    assert!(tried.len() > bare.len());
}

#[test]
fn what_was_done_names_how_and_to_what() {
    assert!(front_now("gedit", "notes.txt").contains("notes.txt"));
    assert_eq!(front_now("gedit", ""), app_is("gedit"));
    let (plain, right, twice) = (
        clicked("OK", false, false),
        clicked("OK", true, true),
        clicked("OK", false, true),
    );
    assert!(plain != right && plain != twice && right != twice);
    assert!([&plain, &right, &twice].iter().all(|s| s.contains("OK")));
    assert!(not_fillable("wifi").contains("wifi"));
    assert!(bad_fill_field("cvv").contains("cvv"));
    assert!(fill_refused("not this site").contains("not this site"));
}

// #699
#[test]
fn a_menu_or_a_program_not_found_names_what_there_is_to_choose() {
    let path = ["檔案".to_owned(), "另存新檔".to_owned()];
    assert!(menu_done(&path).contains("檔案 → 另存新檔"));
    let miss = menu_missing("匯出", &path[..1], &["開啟".to_owned(), "結束".to_owned()]);
    assert!(miss.contains("匯出") && miss.contains("已點：檔案") && miss.contains("開啟、結束"));
    assert!(!menu_missing("x", &[], &[]).contains("已點"));
    let names = ["Alacritty".to_owned(), "foot".to_owned()];
    assert!(apps_to_choose("terminal", &names).contains("Alacritty、foot"));
    assert!(no_such_app("photoshop", &names).contains("photoshop"));
    assert!(NOTE_OPEN.contains("計算機") && NOTE_ORDER.contains("menu"));
    // a button with words on it is named, not numbered: husky pressed [17]「0」 for「4」 (#699)
    assert!(NOTE_ORDER.contains("有字的按鈕用 name"));
}
