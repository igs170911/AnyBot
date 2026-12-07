//! Where a step handed to the person is (#670): the Bot's own browser tab or the screen of a machine.
//! The card opens that picture for the person, and that place is watched until the step is done.

use anybot_store::{HOST_ID, parse_machine_ref};
use anybot_tools::ToolContext;
use serde_json::Value;

use crate::words;

/// Where the person does the step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    /// The Bot's own browser tab (on a Mac it has no window: only the live view shows it).
    Browser,
    /// The screen of this machine.
    Screen(i64),
}

impl Place {
    /// The id of the picture the card opens (the same ids `GET /api/threads/{id}/live` lists).
    pub(crate) fn show(self) -> String {
        match self {
            Self::Browser => "browser".to_owned(),
            Self::Screen(m) => format!("screen:{m}"),
        }
    }
}

/// Whether the step is in the browser: the place the Bot named, else where it acted last (the later of
/// its newest `browser` and `computer` calls), else the screen.
pub(crate) fn in_browser(named: Option<&str>, browser: Option<u64>, screen: Option<u64>) -> bool {
    match named {
        Some("browser") => true,
        Some("screen") => false,
        _ => match (browser, screen) {
            (Some(b), Some(s)) => b > s,
            (Some(_), None) => true,
            _ => false,
        },
    }
}

/// The place of this call: named in `args.where`, or read from the conversation's calls.
pub(crate) async fn place(args: &Value, ctx: &ToolContext) -> Place {
    let named = args.get("where").and_then(Value::as_str);
    let calls = ctx
        .db
        .last_calls(ctx.thread_id, &["browser", "computer"])
        .await
        .unwrap_or_default();
    let seq = |name: &str| calls.iter().find(|c| c.name == name).map(|c| c.seq);
    if in_browser(named, seq("browser"), seq("computer")) {
        return Place::Browser;
    }
    // the machine the Bot used the screen on, else the conversation's machine
    let used = calls
        .iter()
        .find(|c| c.name == "computer")
        .and_then(|c| serde_json::from_str::<Value>(&c.args).ok())
        .and_then(|a| a["machine"].as_str().and_then(parse_machine_ref));
    let machine = match used {
        Some(m) => m,
        None => ctx
            .db
            .machine_of_thread(ctx.thread_id, ctx.bot_id)
            .await
            .unwrap_or(HOST_ID),
    };
    Place::Screen(machine)
}

/// The ways a `done_when` says the place could look ("註冊完成或成功訊息"): any one of them is enough.
pub(crate) fn ways(want: &str) -> Vec<String> {
    std::iter::once(want.to_owned())
        .chain(
            want.split(words::DONE_WHEN_OR)
                .map(str::trim)
                .filter(|w| !w.is_empty())
                .map(str::to_owned),
        )
        .collect()
}

/// The first of `ways` the page's words contain, ignoring case.
pub(crate) fn on_page<'a>(page: &str, ways: &'a [String]) -> Option<&'a String> {
    let page = page.to_lowercase();
    ways.iter().find(|w| page.contains(&w.to_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_named_place_wins_else_where_the_bot_acted_last() {
        assert!(in_browser(Some("browser"), None, Some(9)));
        assert!(!in_browser(Some("screen"), Some(9), None));
        // a captcha met in the Bot's own browser after it last looked at the screen
        assert!(in_browser(None, Some(12), Some(3)));
        assert!(!in_browser(None, Some(3), Some(12)));
        assert!(in_browser(Some("nonsense"), Some(1), None));
        assert!(!in_browser(None, None, None));
    }

    #[test]
    fn the_card_names_the_picture_by_the_live_views_ids() {
        assert_eq!(Place::Browser.show(), "browser");
        assert_eq!(Place::Screen(3).show(), "screen:3");
    }

    #[test]
    fn any_one_way_on_the_page_is_enough() {
        let w = ways("註冊完成或Welcome");
        assert_eq!(
            on_page("Title\nwelcome back", &w).map(String::as_str),
            Some("Welcome")
        );
        assert_eq!(on_page("請輸入驗證碼", &w), None);
    }
}
