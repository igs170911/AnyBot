//! When a turn is over, the pages the Bot opened for it are closed: the ones in the person's own browser on this
//! computer's screen here, everything on a hand by telling the hand. (AnyBot's own browser here sees to its tabs
//! itself.) A screen the person has in their hands is left as it is until they give it back.

use anybot_machine::Msg;
use anybot_store::HOST_ID;
use tokio::sync::broadcast::error::RecvError;

use crate::AppState;

/// Follow the events of the database for as long as the program runs.
pub(crate) async fn watch(state: AppState) {
    let mut news = state.db().subscribe();
    let mut seen = state.db().tail_seq().await.unwrap_or(0);
    // a lagging receiver only means several events arrived at once
    while news.recv().await != Err(RecvError::Closed) {
        while let Ok(events) = state.db().read_since(seen, 500).await {
            let Some(last) = events.last().map(|e| e.seq) else {
                break;
            };
            seen = last;
            for e in events.iter().filter(|e| e.data.kind == "turn.ended") {
                if let (Some(bot), Some(thread), Some(turn)) =
                    (e.data.bot_id, e.data.thread_id, e.data.turn_id)
                {
                    ended(&state, bot, thread, turn);
                }
            }
        }
    }
}

/// Close what turn `turn` left open, on every machine, without holding anything up.
fn ended(state: &AppState, bot_id: i64, thread_id: i64, turn_id: i64) {
    let (screen, hold) = (state.screen().clone(), state.screen_hold().clone());
    tokio::spawn(async move {
        hold.given_back(HOST_ID).await;
        screen.end_turn(thread_id, turn_id).await;
    });
    for machine in state.hub().online() {
        let (hub, hold) = (state.hub().clone(), state.screen_hold().clone());
        tokio::spawn(async move {
            hold.given_back(machine).await;
            let over = Msg::TurnEnded {
                bot_id,
                thread_id,
                turn_id,
            };
            hub.send_to(machine, over).await;
        });
    }
}

#[cfg(test)]
mod tests;
