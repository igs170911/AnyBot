//! The end of a turn closes the Bot's pages here and is told to the hands, but not while the person has the screen.

use std::sync::Arc;
use std::time::Duration;

use anybot_machine::Msg;
use anybot_screen::Screen;
use anybot_screen::test_support::FakeScreen;
use anybot_store::{HOST_ID, NewEvent};
use anybot_tools::PermitCheck;
use anybot_tools::test_support::{AcceptAll, AllowAll, Setup, setup};
use serde_json::json;

use crate::AppState;
use crate::test_support::hand::{FakeHand, caps, paired};
use crate::test_support::vault_of;

const TURN: i64 = 41;
/// Long enough for a message that must not come to have come.
const QUIET: Duration = Duration::from_millis(200);

/// A server on `s` with a browser on its screen, where the person has a page and the Bot opened one in turn [`TURN`].
async fn browsing(s: &Setup) -> (AppState, FakeScreen) {
    let fake = FakeScreen::demo().with_browser(&[]);
    fake.person_opens("mail", true);
    let screen = Screen::new(Arc::new(fake.clone()), Arc::new(AllowAll));
    let state = AppState::new(s.db.clone(), vault_of(&s.db))
        .with_screen(screen.with_settle(Duration::ZERO));
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let (mut ctx, _stop) = s.ctx("c1");
    ctx.turn_id = TURN;
    let open = json!({"action": "open_app", "file": "https://bot.example/"});
    let out = state.screen().tools(&check).remove(0).run(open, ctx).await;
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(fake.pages().len(), 2);
    tokio::spawn(super::watch(state.clone()));
    tokio::task::yield_now().await;
    (state, fake)
}

async fn turn_ends(s: &Setup) {
    let mut e = NewEvent::new("turn.ended", "bot", r#"{"reason":"done","usage":{}}"#);
    e.bot_id = Some(s.bot);
    e.thread_id = Some(s.thread);
    e.turn_id = Some(TURN);
    assert!(s.db.append(e).await.is_ok());
}

async fn only_the_persons_page_is_left(fake: &FakeScreen) {
    for _ in 0..500 {
        if fake.pages() == [["mail"]] {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(fake.pages(), [["mail"]]);
}

/// The turn's end as the hand hears it, if it comes within `wait`.
async fn told(hand: &mut FakeHand, wait: Duration) -> Option<Msg> {
    let heard = tokio::time::timeout(wait, async {
        while let Some(text) = hand.0.rx.recv().await {
            if let Some(m @ Msg::TurnEnded { .. }) = Msg::parse(&text) {
                return Some(m);
            }
        }
        None
    });
    heard.await.ok().flatten()
}

// INV-screen-11
#[tokio::test]
async fn the_end_of_a_turn_closes_the_bots_pages_and_is_told_to_the_hands() {
    let s = setup("turn-ends", 0).await;
    let (state, fake) = browsing(&s).await;
    let id = paired(&state, &caps()).await;
    let mut hand = FakeHand::connect(&state, id, caps()).await;
    turn_ends(&s).await;
    only_the_persons_page_is_left(&fake).await;
    let want = Msg::TurnEnded {
        bot_id: s.bot,
        thread_id: s.thread,
        turn_id: TURN,
    };
    assert_eq!(told(&mut hand, Duration::from_secs(5)).await, Some(want));
}

// INV-screen-11
#[tokio::test]
async fn a_screen_in_the_persons_hands_is_left_as_it_is_until_it_is_given_back() {
    let s = setup("turn-ends-taken", 0).await;
    let (state, fake) = browsing(&s).await;
    let id = paired(&state, &caps()).await;
    let mut hand = FakeHand::connect(&state, id, caps()).await;
    for machine in [HOST_ID, id] {
        state.screen_hold().set_taken(machine, true);
    }
    turn_ends(&s).await;
    assert_eq!(told(&mut hand, QUIET).await, None);
    assert_eq!(fake.pages().len(), 2);
    for machine in [HOST_ID, id] {
        state.screen_hold().set_taken(machine, false);
    }
    only_the_persons_page_is_left(&fake).await;
    assert!(told(&mut hand, Duration::from_secs(5)).await.is_some());
}
