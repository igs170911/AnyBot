//! Starting a turn: which Bot answers, with which models, tools and settings.

use std::collections::BTreeMap;
use std::time::Instant;

use anybot_provider::Usage;
use anybot_store::{BotModel, Thread};

use super::{Base, Outcome, Rescue, Turn};
use crate::agent::{Active, Agent};
use crate::error::Result;
use crate::group::Voice;
use crate::looping::{Estimator, LoopSettings, Tracker};

/// Run one turn of the thread to its end. In a group chat `voice` says which
/// member answers; the Bot's own instructions and models are used otherwise.
pub(crate) async fn run(
    agent: &Agent,
    thread: &Thread,
    active: &Active,
    voice: Option<&Voice>,
) -> Result<Outcome> {
    let db = agent.db();
    let id = db.next_turn_id(thread.id).await?;
    let who = voice.map_or(thread.bot_id, |v| v.member.id);
    let voice_chat = voice.is_none() && super::carry::latest_is_voice(agent, thread).await?;
    let base = base_of(agent, thread, voice, voice_chat).await?;
    let (skills, memory) =
        super::carry::sections(agent, thread, who, voice.is_some(), voice_chat).await?;
    let models = candidates(agent, db.get_bot_models(who).await?);
    let set = LoopSettings::load(db, agent.tuning(), who)
        .await
        .for_model(models.first().map(|m| m.model.as_str()));
    let (tools, bots) = offered(agent, who, voice.is_some() || voice_chat).await?;
    let replies = super::reply::Replies::load(db, who, thread.id).await?;
    let zone = anybot_tools::zone(db).await;
    let goal = super::goal_end::GoalRun::new(agent.work_notes(thread.id).await?);
    let mut turn = Turn {
        agent,
        thread,
        active,
        id,
        started: Instant::now(),
        messages: Vec::new(),
        stop: active.stop.subscribe(),
        text: String::new(),
        step_text: String::new(),
        step_calls: Vec::new(),
        step_think: Default::default(),
        output_started: false,
        usage: Usage::default(),
        total: Usage::default(),
        speaker: voice.map(|v| v.member.id),
        place: voice.map(|v| (v.nth, v.total)),
        outcome: Outcome::default(),
        awaiting: BTreeMap::new(),
        call_error: None,
        regenerates: crate::agent::lock(&active.regen).take(),
        who,
        base,
        skills,
        memory,
        bots,
        zone,
        tracker: Tracker::new(set.stuck_count),
        steps: std::sync::Mutex::new(super::step_log::StepLog::default()),
        allowed: set.max_steps,
        set,
        tools,
        models,
        cur: 0,
        step: 0,
        est: Estimator::default(),
        est_raw: 0,
        summary: None,
        sent: Vec::new(),
        prompt_dirty: true,
        summarized_at: 0,
        rescue: Rescue::default(),
        strip: false,
        hints: Vec::new(),
        cut: (false, 0),
        go_on: 0,
        goal,
        forced: Vec::new(),
        early: Default::default(),
        mode: crate::goal::mode::mode_of(&replies.user, voice.is_some() || voice_chat),
        replies,
    };
    turn.reload().await?;
    let result = turn.go().await;
    db.touch_thread(thread.id).await?;
    result?;
    turn.outcome.text = std::mem::take(&mut turn.text);
    Ok(turn.outcome)
}

/// Whose instructions the turn starts from: the group member's or the Bot's.
async fn base_of(
    agent: &Agent,
    thread: &Thread,
    voice: Option<&Voice>,
    voice_chat: bool,
) -> Result<Base> {
    Ok(match voice {
        Some(v) => Base::Group {
            instructions: v.instructions(),
            me: v.member.id,
            names: v.names.clone(),
        },
        None => {
            let bot = agent.db().get_bot(thread.bot_id).await?;
            Base::Bot(bot.map(|b| b.instructions).unwrap_or_default(), voice_chat)
        }
    })
}

/// The tools the Bot may call this turn and the Bots it may ask. A group
/// member answers with words only; its tools come later.
async fn offered(
    agent: &Agent,
    who: i64,
    in_group: bool,
) -> Result<(Vec<std::sync::Arc<dyn anybot_tools::Tool>>, String)> {
    if in_group {
        return Ok((Vec::new(), String::new()));
    }
    let mut tools = agent.toolbox().offered(agent.db(), who).await;
    let mut bots = String::new();
    if let Some(ask) = agent.ask_bot_offer(who).await? {
        tools.push(ask);
        bots = agent.askable_list(who).await?;
    }
    Ok((tools, bots))
}

/// Models in rank order, leaving out the ones resting after a failure
/// (unless all of them are).
fn candidates(agent: &Agent, models: Vec<BotModel>) -> Vec<BotModel> {
    let ready: Vec<BotModel> = models
        .iter()
        .filter(|m| !agent.inner.cooldown.is_cooling(m.provider_id, &m.model))
        .cloned()
        .collect();
    if ready.is_empty() { models } else { ready }
}

#[cfg(test)]
mod tests {
    use anybot_store::BotModel;

    use super::candidates;
    use crate::test_support::setup;

    fn m(provider_id: i64, model: &str) -> BotModel {
        BotModel {
            rank: 0,
            provider_id,
            model: model.into(),
            thinking: "auto".into(),
        }
    }

    #[tokio::test]
    async fn resting_models_are_left_out_unless_all_rest() {
        let s = setup("turn-candidates", 2).await;
        s.agent.inner.cooldown.put(1, "a");
        let got = candidates(&s.agent, vec![m(1, "a"), m(2, "b")]);
        assert_eq!(got, vec![m(2, "b")]);
        s.agent.inner.cooldown.put(2, "b");
        let got = candidates(&s.agent, vec![m(1, "a"), m(2, "b")]);
        assert_eq!(got.len(), 2);
    }
}
