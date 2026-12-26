//! Starting a turn: which Bot answers, with which models, tools and settings.

use std::collections::BTreeMap;
use std::time::Instant;

use anybot_provider::Usage;
use anybot_store::Thread;

use super::{Base, Outcome, Rescue, Turn};
use crate::agent::{Active, Agent};
use crate::error::Result;
use crate::goal::mode::{Mode, mode_of};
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
    let models = agent.ready_models(db.get_bot_models(who).await?);
    let set = LoopSettings::load(db, agent.tuning(), who)
        .await
        .for_model(models.first().map(|m| m.model.as_str()));
    let words_only = voice.is_some() || voice_chat;
    let (closed, project) = around(agent, thread, who, words_only).await;
    let replies = super::reply::Replies::load(db, who, thread.id).await?;
    let mode = mode_for(agent, thread, &replies.user, words_only).await?;
    let (tools, bots) = offered(agent, thread, who, words_only, mode).await?;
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
        zone: anybot_tools::zone(db).await,
        regenerates: crate::agent::lock(&active.regen).take(),
        who,
        base,
        skills,
        memory,
        bots,
        closed,
        project,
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
        summary: crate::agent::lock(&agent.inner.summaries).remove(&thread.id),
        sent: Vec::new(),
        prompt_dirty: true,
        summarized_at: None,
        rescue: Rescue::default(),
        strip: false,
        hints: Vec::new(),
        cut: (false, 0),
        go_on: 0,
        goal,
        forced: Vec::new(),
        early: Default::default(),
        mode,
        replies,
    };
    turn.reload().await?;
    let result = turn.go().await;
    turn.leave_summary();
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
    thread: &Thread,
    who: i64,
    in_group: bool,
    mode: Mode,
) -> Result<(Vec<std::sync::Arc<dyn anybot_tools::Tool>>, String)> {
    if in_group {
        return Ok((Vec::new(), String::new()));
    }
    let mut tools = agent.toolbox().offered(agent.db(), who).await;
    let mut bots = String::new();
    if matches!(mode, Mode::Look | Mode::Review) {
        tools.retain(|t| anybot_core::can_look(t.name()));
        if mode == Mode::Review {
            tools.extend(agent.toolbox().review().iter().cloned());
        }
        return Ok((tools, bots));
    }
    if let Some(ask) = agent.ask_bot_offer(who, thread).await? {
        tools.push(ask);
        bots = agent.askable_list(who).await?;
    }
    Ok((tools, bots))
}

/// The kind of turn the last message starts: what `user` says there, unless a helper is to look only.
async fn mode_for(agent: &Agent, thread: &Thread, user: &str, words_only: bool) -> Result<Mode> {
    if !words_only && crate::delegate::looks_only(agent, thread.id).await? {
        return Ok(Mode::Look);
    }
    let mode = mode_of(user, words_only);
    // without a project there are no changes to check: the skill says so
    let none = mode == Mode::Review && thread.project_dir.is_none();
    Ok(if none { Mode::Plain } else { mode })
}

/// What is switched off for the Bot, for its prompt; a turn of words only has no tools to miss.
async fn closed(agent: &Agent, who: i64, words_only: bool) -> String {
    if words_only {
        return String::new();
    }
    let off = agent.toolbox().switched_off(agent.db(), who).await;
    crate::words::switched_off_section(&off, who)
}

/// [`closed`], and the project the conversation works in; a turn of words only works on none.
async fn around(agent: &Agent, thread: &Thread, who: i64, words_only: bool) -> (String, String) {
    let project = if words_only {
        String::new()
    } else {
        crate::project::section(agent, thread, who).await
    };
    (closed(agent, who, words_only).await, project)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::lp::lp;
    use crate::test_support::scripted::{Probe, Reply};

    #[tokio::test]
    async fn a_bot_starts_with_its_tools_and_a_group_member_with_words_only() {
        let look = Probe::new("look", |_| anybot_tools::ToolOutput::ok("ok"));
        let l = lp("start-base", vec![look], None, |_| Reply::text("ok")).await;
        let thread = l.db.get_thread(l.thread).await.unwrap().unwrap();
        let (tools, _) = offered(&l.agent, &thread, l.bot, false, Mode::Plain)
            .await
            .unwrap();
        assert!(tools.iter().any(|t| t.name() == "look"));
        let (tools, bots) = offered(&l.agent, &thread, l.bot, true, Mode::Plain)
            .await
            .unwrap();
        assert!(tools.is_empty() && bots.is_empty());

        let member = l.db.get_bot(l.bot).await.unwrap().unwrap();
        let own = base_of(&l.agent, &thread, None, true).await.unwrap();
        assert!(matches!(own, Base::Bot(text, true) if text == member.instructions));
        let voice = Voice {
            names: vec![(member.id, member.name.clone())],
            member,
            group_name: "team".into(),
            nth: 1,
            total: 1,
        };
        let group = base_of(&l.agent, &thread, Some(&voice), false)
            .await
            .unwrap();
        assert!(
            matches!(group, Base::Group { instructions, me, .. } if me == l.bot && instructions.contains("team"))
        );
    }

    // INV-ability-1
    #[tokio::test]
    async fn the_prompt_names_what_is_switched_off_and_links_to_where_it_is_opened() {
        let files = Probe::in_category("read_file", "files");
        let l = lp("start-closed", vec![files], None, |_| Reply::text("ok")).await;
        let link = format!("(#/manage/bot/{}/can)", l.bot);
        let first = closed(&l.agent, l.bot, false).await;
        assert!(
            first.contains("檔案與指令") && first.contains(&link),
            "{first}"
        );
        assert_eq!(closed(&l.agent, l.bot, true).await, "");
        let on = l.db.set_setting(
            "bot.tools.files",
            anybot_store::Target::Bot(l.bot),
            serde_json::json!(true),
            "test",
        );
        on.await.unwrap();
        assert_eq!(closed(&l.agent, l.bot, false).await, "");
    }
}
