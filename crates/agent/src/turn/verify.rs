//! The independent check of a goal and of /check (grok-build's verifier, made small): a separate call to the
//! Bot's model with only tools that look, given the goal, its criteria, the notes and a short record of the
//! turn, not the whole conversation. It answers a strict JSON verdict; the chat shows it as one line.

use anybot_provider::{Message, Part, Request, Role, Thinking, Tool as ToolDef};
use anybot_store::BotModel;
use serde_json::json;

use super::Turn;
use crate::error::Result;
use crate::goal::digest;
use crate::goal::verdict::{Ask, Verdict, parse};

/// Most calls the check makes: the last one gets no tools, so it has to answer.
const STEPS: usize = anybot_core::limits::VERIFY_LOOK_STEPS;

/// What the check came to.
pub(super) enum Checked {
    Verdict(Verdict),
    /// It gave no verdict (no JSON, or its model failed).
    Unclear,
    /// The user stopped the turn meanwhile.
    Stopped,
}

/// What the check is about, besides the goal's words: which kind, and its round.
pub(super) struct Scope {
    /// `goal` or `check`.
    pub kind: &'static str,
    pub round: u32,
}

impl Turn<'_> {
    /// Run the check of `ask` (its record and words filled in here) and write its verdict into the log.
    pub(super) async fn run_check(&mut self, scope: &Scope, ask: Ask<'_>) -> Result<Checked> {
        let events = self.agent.db().thread_history(self.thread.id).await?;
        let record = digest::record(&events, self.id);
        let said = self.step_text.clone();
        let ask = Ask {
            record: &record,
            said: &said,
            ..ask
        };
        let pictures = digest::pictures(&events, self.id);
        let got = self
            .verify(&crate::verify_words::input(&ask), &pictures)
            .await?;
        let mut body =
            json!({ "scope": scope.kind, "round": scope.round, "passed": false, "gaps": [] });
        match &got {
            Checked::Stopped => return Ok(got),
            Checked::Unclear => body["unclear"] = json!(true),
            Checked::Verdict(v) => {
                body["passed"] = json!(v.passed);
                body["gaps"] = json!(v.gaps);
                if v.needs_person {
                    body["needs_person"] = json!(true);
                }
            }
        }
        self.emit("goal.verdict", body).await?;
        Ok(got)
    }

    /// The model the check uses: the one in use, unless pictures are to be seen and it is known not to see
    /// (then the first of the Bot's models not known so). The `bool` says whether it sees pictures.
    async fn verifier(&self, pictures: bool) -> Result<Option<(BotModel, bool)>> {
        let db = self.agent.db();
        let Some(cur) = self.model().cloned() else {
            return Ok(None);
        };
        if !db.is_no_vision(cur.provider_id, &cur.model).await? {
            return Ok(Some((cur, true)));
        }
        if pictures {
            for m in &self.models {
                if !db.is_no_vision(m.provider_id, &m.model).await? {
                    return Ok(Some((m.clone(), true)));
                }
            }
        }
        Ok(Some((cur, false)))
    }

    /// The tools offered to the check: the Bot's tools that can look.
    fn look_defs(&self) -> Vec<ToolDef> {
        self.tool_defs()
            .into_iter()
            .filter(|t| anybot_core::can_look(&t.name))
            .collect()
    }

    /// Ask the check: up to [`STEPS`] calls, its looks run in between.
    async fn verify(&mut self, input: &str, pictures: &[String]) -> Result<Checked> {
        let Some((m, sees)) = self.verifier(!pictures.is_empty()).await? else {
            return Ok(Checked::Unclear);
        };
        let mut first = vec![Part::Text(input.to_owned())];
        if sees {
            for id in pictures {
                if let Some((bytes, mime)) = crate::prompt::shots::read(self.agent.db(), id).await?
                {
                    first.push(crate::prompt::shots::picture(id, &mime, bytes, false));
                }
            }
        }
        let mut messages = vec![
            Message::text(Role::System, crate::verify_words::SYSTEM),
            Message {
                role: Role::User,
                content: first,
            },
        ];
        let defs = self.look_defs();
        for i in 0..STEPS {
            let tools = if i + 1 < STEPS {
                defs.clone()
            } else {
                Vec::new()
            };
            let last = tools.is_empty();
            let req = Request {
                model: m.model.clone(),
                messages: messages.clone(),
                tools,
                thinking: Thinking::Fast,
                ..Request::ask(String::new(), String::new())
            };
            let meter = self.meter("verify");
            let mut stop = self.stop.clone();
            let got = tokio::select! {
                biased;
                _ = stop.wait_for(|v| *v) => return Ok(Checked::Stopped),
                r = meter.ask(m.provider_id, req, None) => r,
            };
            self.add_aux_usage(got.used);
            if got.failed.is_some() {
                return Ok(Checked::Unclear);
            }
            let (text, calls) = (got.text, got.calls);
            if calls.is_empty() || last {
                return Ok(parse(&text).map_or(Checked::Unclear, Checked::Verdict));
            }
            let mut asked: Vec<Part> = Vec::new();
            if !text.is_empty() {
                asked.push(Part::Text(text));
            }
            let mut results = Vec::new();
            for c in calls {
                let (content, is_error, picture) = self.look(&c, sees).await?;
                results.push(Part::ToolResult {
                    id: c.id.clone(),
                    content,
                    is_error,
                });
                results.extend(picture);
                asked.push(Part::ToolUse {
                    id: c.id,
                    name: c.name,
                    args_json: c.args_json,
                });
            }
            messages.push(Message {
                role: Role::Assistant,
                content: asked,
            });
            messages.push(Message {
                role: Role::User,
                content: results,
            });
        }
        Ok(Checked::Unclear)
    }
}
