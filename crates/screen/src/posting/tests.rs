use super::*;

// FR-br-16
#[test]
fn a_send_is_a_send_word_or_ctrl_enter() {
    for w in ["送出", " Reply ", "POST", "發布", "張貼"] {
        assert!(is_send_word(w), "{w}");
    }
    for w in ["Reply all", "取消", "", "Cancel"] {
        assert!(!is_send_word(w), "{w}");
    }
    for k in ["ctrl+Enter", "Ctrl+Return", "cmd+enter", "ctrl+shift+Enter"] {
        assert!(send_key(k), "{k}");
    }
    for k in ["Enter", "ctrl+s", "shift+Enter", "ctrl+a"] {
        assert!(!send_key(k), "{k}");
    }
}

// FR-br-17
#[test]
fn the_address_bar_becomes_the_key_the_browser_log_uses() {
    assert_eq!(
        post_key("https://www.Threads.net/@a/post/X1/?utm_source=q#c"),
        "threads.net/@a/post/X1"
    );
    assert_eq!(post_key("threads.net/@a/post/X1"), "threads.net/@a/post/X1");
    assert_eq!(
        post_key("localhost:8080/p?b=2&a=1&fbclid=z"),
        "localhost:8080/p?a=1&b=2"
    );
    assert_eq!(post_key("search words"), "");
    assert_eq!(post_key(""), "");
}

#[test]
fn a_page_with_elements_and_no_input_box_does_not_reuse_an_earlier_draft() {
    let shot = crate::backend::Shot {
        frame: crate::frame::Frame::new(10, 10, [0, 0, 0, 255]),
        front: crate::backend::App {
            program: "Google-chrome".to_owned(),
            title: "Webmail: inbox (1 封) - Google Chrome".to_owned(),
        },
        elements: vec![Element {
            key: "1".to_owned(),
            role: "push button".to_owned(),
            name: "回覆".to_owned(),
            value: String::new(),
            rect: crate::backend::Rect {
                x: 10,
                y: 10,
                w: 40,
                h: 20,
            },
            app: "Google-chrome".to_owned(),
            states: Vec::new(),
            whole: String::new(),
        }],
    };
    assert_eq!(words_in(&shot, Some("收到，謝謝".to_owned())), None);
}
