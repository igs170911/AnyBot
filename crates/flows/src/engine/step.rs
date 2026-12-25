//! Doing one card: each kind of card, through [`Hands`] (FR-wf-5 to 9).

use std::sync::Arc;

#[cfg(test)]
#[path = "step_tests.rs"]
mod tests;

use anybot_store::Db;
use serde_json::json;

use super::record::{coded, step};
use crate::graph::{Graph, Judge, Kind, Node, Port};
use crate::hands::{BotAsk, Fail, Hands, OutputAsk};
use crate::words;

/// Most characters of a card's result kept with it.
pub(crate) const STORED: usize = 20_000;

/// What a card handed on.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Done {
    pub output: String,
    pub files: Vec<String>,
    pub port: Option<Port>,
    pub thread: Option<i64>,
    /// The reason the run stops here: a condition said no and nothing hangs
    /// on its 「否」, so the branch ends and the run is stopped, not failed
    /// (FR-wf-7).
    pub stop: Option<String>,
    /// The judge's reason, kept with the step (shown in the run log).
    pub reason: Option<String>,
}

/// Everything one card needs to run.
pub(crate) struct Card {
    pub hands: Arc<dyn Hands>,
    /// The database and run to note a Bot's conversation in (none when tried on its own).
    pub log: Option<(Db, i64)>,
    pub graph: Arc<Graph>,
    pub node: Node,
    pub flow: String,
    /// The workflow's number.
    pub flow_id: i64,
    pub step: usize,
    pub input: String,
    pub files: Vec<String>,
    /// The conversation a Bot already worked in (going on after a restart).
    pub thread: Option<i64>,
    /// Whose file an output keeps when its card names no Bot.
    pub last_bot: Option<i64>,
}

impl Card {
    fn passed(&self, output: String) -> Done {
        Done {
            output,
            files: self.files.clone(),
            ..Done::default()
        }
    }

    /// The message's id: one per card of a run; a card tried on its own is
    /// new every time.
    fn key(&self) -> String {
        match &self.log {
            Some((_, run)) => format!("flow-{run}-{}", self.node.id),
            None => {
                let nanos = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_nanos());
                format!("flow-try-{}-{nanos}", self.node.id)
            }
        }
    }

    /// A Bot's turn in its own conversation; its answer.
    async fn bot_turn(&self, bot: i64, text: String) -> Result<(String, Vec<String>, i64), Fail> {
        let thread = match self.thread {
            Some(t) => t,
            None => {
                let ask = BotAsk {
                    bot,
                    flow: self.flow.clone(),
                    step: self.step,
                    text,
                    files: self.files.clone(),
                    key: self.key(),
                    scheduled: self.graph.schedule().is_some(),
                    repair: false,
                };
                let t = self.hands.start_bot(ask).await?;
                if let Some((db, run)) = &self.log {
                    step(db, *run, self.node.id, "running", json!({ "thread_id": t }))
                        .await
                        .map_err(|e| Fail(e.to_string()))?;
                }
                t
            }
        };
        let a = self.hands.bot_answer(thread).await?;
        Ok((a.text, a.files, thread))
    }

    async fn check(&self, judge: &Judge, condition: &str) -> Result<Done, Fail> {
        let msg = words::check_message(condition, &self.input);
        let (answer, thread) = match judge {
            Judge::Bot { bot } => {
                let (t, _, th) = self.bot_turn(*bot, msg).await?;
                (t, Some(th))
            }
            Judge::Model { provider_id, model } => {
                let a = self
                    .hands
                    .ask_model(*provider_id, model.clone(), String::new(), msg)
                    .await?;
                (a, None)
            }
        };
        let Some((port, why)) = words::read_check(&answer) else {
            let said = words::clip(answer.trim(), 300);
            return Err(Fail(coded("flow_check_unclear", &json!({ "words": said }))));
        };
        let no_way = self
            .graph
            .lines_out(self.node.id)
            .iter()
            .any(|e| e.way() == Port::No);
        let stop =
            (port == Port::No && !no_way).then(|| coded("flow_check_no", &json!({ "why": why })));
        Ok(Done {
            output: words::after_check(&self.input, port, &why),
            files: self.files.clone(),
            port: Some(port),
            thread,
            stop,
            reason: Some(why.trim().to_owned()).filter(|w| !w.is_empty()),
        })
    }

    async fn output(
        &self,
        bot: Option<i64>,
        notify: bool,
        save: bool,
        text: &str,
    ) -> Result<Done, Fail> {
        let save_as = if save {
            let owner = bot.or(self.last_bot);
            if owner.is_none() {
                return Err(Fail(coded("flow_output_no_owner", &json!({}))));
            }
            owner
        } else {
            None
        };
        let out = OutputAsk {
            flow: self.flow.clone(),
            flow_id: self.flow_id,
            bot,
            notify,
            save_as,
            text: words::output_text(text, &self.input),
            result: words::output_body(text, &self.input),
            files: self.files.clone(),
        };
        self.hands.output(out).await?;
        Ok(self.passed(self.input.clone()))
    }

    /// Do the card.
    pub(crate) async fn run(self) -> Result<Done, Fail> {
        match self.node.kind.clone() {
            Kind::Trigger { .. } | Kind::Approve { .. } => Ok(self.passed(self.input.clone())),
            Kind::Prompt { text } => Ok(self.passed(text)),
            Kind::Material { files } => {
                let mut done = self.passed(self.input.clone());
                for f in files {
                    if !done.files.contains(&f) {
                        done.files.push(f);
                    }
                }
                Ok(done)
            }
            Kind::Bot { bot, task, files } => {
                let msg = words::bot_message(&task, &self.input, files);
                let (text, files, thread) = self.bot_turn(bot, msg).await?;
                Ok(Done {
                    output: words::clip(text.trim(), STORED),
                    files,
                    port: None,
                    thread: Some(thread),
                    stop: None,
                    reason: None,
                })
            }
            Kind::Model {
                provider_id,
                model,
                system,
                prompt,
            } => {
                let msg = words::model_message(&prompt, &self.input);
                let a = self
                    .hands
                    .ask_model(provider_id, model, system, msg)
                    .await?;
                Ok(self.passed(words::clip(a.trim(), STORED)))
            }
            Kind::Check { judge, condition } => self.check(&judge, &condition).await,
            Kind::Output {
                bot,
                notify,
                save,
                text,
            } => self.output(bot, notify, save, &text).await,
        }
    }
}
