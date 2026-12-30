//! The Bot's pages in the person's browser: every one of the Bot's closes, and none of the person's.

use std::sync::Arc;
use std::time::Duration;

use anybot_tools::test_support::{AcceptAll, AllowAll, Setup, setup};
use anybot_tools::{PermitCheck, Tool, ToolContext, ToolOutput};
use proptest::prelude::*;
use serde_json::{Value, json};

use crate::Screen;
use crate::test_support::FakeScreen;

pub(super) struct World {
    pub(super) fake: FakeScreen,
    screen: Screen,
    tool: Arc<dyn Tool>,
    setup: Setup,
}

pub(super) async fn world(name: &str, restores: &[&str]) -> World {
    let fake = FakeScreen::demo().with_browser(restores);
    let screen =
        Screen::new(Arc::new(fake.clone()), Arc::new(AllowAll)).with_settle(Duration::ZERO);
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let tool = screen.tools(&check).remove(0);
    let setup = setup(name, 0).await;
    World {
        fake,
        screen,
        tool,
        setup,
    }
}

impl World {
    fn ctx(&self, turn: i64) -> ToolContext {
        let (mut ctx, _stop) = self.setup.ctx("c1");
        ctx.turn_id = turn;
        ctx
    }

    pub(super) async fn open(&self, turn: i64, args: Value) -> ToolOutput {
        let mut call = json!({"action": "open_app"});
        if let (Some(c), Some(a)) = (call.as_object_mut(), args.as_object()) {
            c.extend(a.clone());
        }
        self.tool.run(call, self.ctx(turn)).await
    }

    pub(super) async fn end(&self, turn: i64) {
        self.tool
            .turn_ended(self.setup.bot, self.setup.thread, turn)
            .await;
    }

    pub(super) fn all(&self) -> Vec<String> {
        self.fake.pages().concat()
    }
}

pub(super) fn bots(n: usize) -> String {
    format!("https://bot.example/{n}")
}

// INV-screen-11
#[tokio::test]
async fn the_pages_of_a_turn_close_when_it_is_over_and_the_persons_stay() {
    let w = world("pages-close", &[]).await;
    w.fake.person_opens("mail", true);
    let first = w.open(1, json!({"file": bots(1)})).await;
    assert!(first.text.contains("回答完會自動關掉"), "{}", first.text);
    let second = w.open(1, json!({"file": bots(2)})).await;
    assert!(!second.text.contains("自動關掉"), "{}", second.text);
    // together in a window of the Bot's own, none of them among the person's tabs
    assert_eq!(
        w.fake.pages(),
        [vec!["mail".to_owned()], vec![bots(1), bots(2)]]
    );
    // another turn's end is not this one's
    w.end(7).await;
    assert_eq!(w.all().len(), 3);
    w.end(1).await;
    assert_eq!(w.all(), ["mail"]);
}

// INV-screen-11
#[tokio::test]
async fn a_browser_that_starts_with_the_persons_tabs_keeps_them() {
    let w = world("pages-restore", &["mail", "news"]).await;
    w.open(1, json!({"file": bots(1)})).await;
    assert_eq!(
        w.fake.pages(),
        [vec!["mail".to_owned(), "news".to_owned()], vec![bots(1)]]
    );
    w.end(1).await;
    assert_eq!(w.all(), ["mail", "news"]);
}

// INV-screen-11
#[tokio::test]
async fn a_page_for_the_person_stays_open() {
    let w = world("pages-keep", &[]).await;
    let kept = w.open(1, json!({"file": bots(1), "keep": true})).await;
    assert!(kept.text.contains("會留著"), "{}", kept.text);
    w.open(1, json!({"file": bots(2)})).await;
    w.end(1).await;
    assert_eq!(w.all(), [bots(1)]);
    // the Bot decides at the end that the person is to have what it opened
    let w = world("pages-keep-late", &[]).await;
    w.open(1, json!({"file": bots(3)})).await;
    let kept = w.open(1, json!({"app": bots(3), "keep": true})).await;
    assert!(kept.text.contains("會留著"), "{}", kept.text);
    w.end(1).await;
    assert_eq!(w.all(), [bots(3)]);
}

#[tokio::test]
async fn a_browser_opened_by_its_name_is_the_bots_too_and_a_later_turn_closes_what_was_left() {
    let w = world("pages-name", &["mail"]).await;
    w.open(1, json!({"app": "瀏覽器"})).await;
    assert_eq!(
        w.fake.pages(),
        [vec!["mail".to_owned()], vec!["about:blank".to_owned()]]
    );
    // nobody said that turn 1 was over (a hand that was offline)
    w.open(2, json!({"file": bots(1)})).await;
    assert_eq!(w.all(), ["mail".to_owned(), bots(1)]);
    // another program is opened as ever
    w.open(2, json!({"app": "calc"})).await;
    assert_eq!(w.all().len(), 2);
    w.screen.end_turn(w.setup.thread, 2).await;
    assert_eq!(w.all(), ["mail"]);
}

// INV-screen-11: a desktop may leave a new window behind the one in use; the Bot goes on in its own all the same
#[tokio::test]
async fn a_window_that_opens_behind_is_brought_to_the_front() {
    let w = world("pages-behind", &[]).await;
    w.fake.person_opens("mail", true);
    w.fake.opens_behind();
    w.open(1, json!({"file": bots(1)})).await;
    assert_eq!(w.fake.front_pages(), [bots(1)]);
    assert_eq!(w.fake.pages(), [vec!["mail".to_owned()], vec![bots(1)]]);
    w.end(1).await;
    assert_eq!(w.all(), ["mail"]);
}

// INV-screen-15
#[tokio::test]
async fn a_page_is_opened_in_the_profile_that_is_called_as_the_bot_is() {
    let w = world("pages-profile", &[]).await;
    w.open(1, json!({"file": bots(1)})).await;
    let asked = w.fake.acts().into_iter().find_map(|a| match a {
        crate::Act::OpenApp { profile, .. } => Some(profile),
        _ => None,
    });
    assert_eq!(asked, Some(Some("測試".to_owned())));
}

#[derive(Debug, Clone)]
enum Step {
    Bot { keep: bool, by_name: bool },
    Person { new_window: bool },
    End,
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let step = prop_oneof![
        6 => (prop::bool::weighted(0.15), prop::bool::weighted(0.2))
            .prop_map(|(keep, by_name)| Step::Bot { keep, by_name }),
        2 => any::<bool>().prop_map(|new_window| Step::Person { new_window }),
        1 => Just(Step::End),
    ];
    prop::collection::vec(step, 1..24)
}

/// Do `steps`, and say what does not hold of the pages that are left.
async fn run(
    steps: Vec<Step>,
    restores: usize,
    (closes, behind): (bool, bool),
) -> Result<(), String> {
    let had: Vec<String> = (0..restores).map(|n| format!("had {n}")).collect();
    let had: Vec<&str> = had.iter().map(String::as_str).collect();
    let w = world("pages-prop", &had).await;
    if closes {
        w.fake.closes_windows();
    }
    if behind {
        w.fake.opens_behind();
    }
    let (mut turn, mut persons, mut kept) = (1, Vec::new(), Vec::new());
    for (n, step) in steps.into_iter().enumerate() {
        match step {
            Step::Bot { keep, by_name } => {
                let page = if by_name {
                    "about:blank".to_owned()
                } else {
                    bots(n)
                };
                let mut args = json!({"app": "chrome", "keep": keep});
                if !by_name {
                    args["file"] = json!(page);
                }
                w.open(turn, args).await;
                // by its name the window the Bot is at is kept, with what it opened there
                if keep {
                    kept.extend(w.fake.front_pages());
                }
            }
            // a person who opens a tab does it in a window of theirs
            Step::Person { new_window } => {
                let page = format!("person {n}");
                w.fake.person_opens(&page, true);
                persons.push(page);
                if !new_window {
                    let more = format!("person {n} more");
                    w.fake.person_opens(&more, false);
                    persons.push(more);
                }
            }
            Step::End => {
                w.end(turn).await;
                turn += 1;
            }
        }
        let open = w.all();
        let bot = open
            .iter()
            .filter(|p| p.starts_with("https://bot") && !kept.contains(p));
        if bot.count() > 6 {
            return Err(format!("too many at once: {open:?}"));
        }
        if let Some(lost) = persons.iter().chain(&kept).find(|p| !open.contains(p)) {
            return Err(format!("lost {lost}: {open:?}"));
        }
    }
    w.end(turn).await;
    let open = w.all();
    let left = open
        .iter()
        .find(|p| p.starts_with("https://bot") && !kept.contains(p));
    match left {
        Some(page) => Err(format!("left open {page}: {open:?}")),
        None => Ok(()),
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: ProptestConfig::default().cases.min(32), ..ProptestConfig::default() })]
    // INV-screen-11
    #[test]
    fn whatever_is_opened_only_the_bots_own_pages_close(steps in steps(), restores in 0usize..3, desktop in any::<(bool, bool)>()) {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| TestCaseError::fail(e.to_string()))?;
        let got = rt.block_on(run(steps, restores, desktop));
        prop_assert!(got.is_ok(), "{got:?}");
    }
}
