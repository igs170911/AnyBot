//! Helpers (「分身」): in a project a Bot hands a part of its work to itself with `ask_bot`, in a new
//! conversation on the same project. One only finds things out (INV-help-1), or it works on a copy of
//! the project, and its changes come back when it is done (INV-help-2). Several work beside each other.

use std::path::Path;

use anybot_store::{Bot, Thread};
use anybot_tools::{LentCopy, ToolContext, ToolOutput, paths};
use serde_json::{Value, json};

use super::Asked;
use crate::agent::Agent;
use crate::code_words as words;
use crate::error::Result;

/// Helpers that work at once, of all conversations; the others wait for their turn.
pub(crate) const MAX_HELPERS: usize = 4;

/// Put what a helper can be told into the arguments of `ask_bot`.
pub(super) fn add_to(properties: &mut Value) {
    properties["bot"]["description"] = json!(words::ASK_BOT_OR_SELF);
    properties["work"] = json!({ "type": "boolean", "description": words::HELPER_WORK });
}

/// The Bot `me`, when `name` is its own name or the word for itself.
pub(super) fn named<'a>(bots: &'a [Bot], me: i64, name: &str) -> Option<&'a Bot> {
    let is = |n: &str| n.to_lowercase() == name.trim().to_lowercase();
    // a Bot that is called that comes first
    if is(words::SELF) && bots.iter().any(|b| b.id != me && is(&b.name)) {
        return None;
    }
    let me = bots.iter().find(|b| b.id == me)?;
    (is(&me.name) || is(words::SELF)).then_some(me)
}

/// Whether the message that began the turn in `thread` asks a helper only to find something out.
pub(crate) async fn looks_only(agent: &Agent, thread: i64) -> Result<bool> {
    let body = agent.db().last_user_body(thread).await?;
    Ok(body.is_some_and(|b| b["asked_by"]["helper"] == "look"))
}

/// Whether the message that began the turn in `thread` was the Bot's own, to a helper.
pub(crate) async fn is_helper(agent: &Agent, thread: i64) -> Result<bool> {
    let body = agent.db().last_user_body(thread).await?;
    Ok(body.is_some_and(|b| b["asked_by"]["helper"].is_string()))
}

impl Agent {
    /// Whether the Bot `who` may send helpers out in `thread`: it works in a project, and the person
    /// (not a Bot, nor itself) talks to it.
    pub(super) async fn may_have_helpers(&self, who: i64, thread: &Thread) -> Result<bool> {
        Ok(thread.project_dir.is_some() && self.chain_of(thread.id, who).await?.len() == 1)
    }

    /// Send a helper of `me` out with `question`, and wait for what it says.
    pub(super) async fn help(
        &self,
        me: &Bot,
        question: &str,
        args: &Value,
        chain: &[i64],
        ctx: &ToolContext,
    ) -> Result<ToolOutput> {
        let Some(dir) = paths::project_dir(self.db(), Some(ctx.thread_id)).await else {
            return Ok(ToolOutput::error(crate::words::ASK_SELF));
        };
        let _turn = self.inner.helpers.acquire().await;
        let work = args["work"].as_bool().unwrap_or(false);
        let lent = if work {
            match self.toolbox().copies().lend(&dir).await {
                Ok(l) => Some(l),
                Err(why) => return Ok(ToolOutput::error(words::helper_no_copy(&why))),
            }
        } else {
            None
        };
        let at = lent.as_ref().map_or(dir.as_path(), |l| l.dir());
        let thread = self.helper_thread(me.id, at, question).await?;
        let id = thread.id;
        let mut asked = Asked::new(me, thread, chain);
        let what = if work { "work" } else { "look" };
        asked.link["helper"] = json!(what);
        asked.by["helper"] = json!(what);
        let mut out = self
            .put_and_wait(&mut asked, &me.name, question, ctx)
            .await?;
        if let Some(lent) = lent {
            self.take_in(&*lent, id, &dir, &mut asked.link, &mut out)
                .await?;
        }
        // it is done: out of the list of conversations, still there to be read
        self.db().set_archived(id, true).await?;
        Ok(out.with_detail(asked.link))
    }

    /// The new conversation a helper works in, in the folder `at`.
    async fn helper_thread(&self, bot: i64, at: &Path, question: &str) -> Result<Thread> {
        let line = question.lines().next().unwrap_or_default().trim();
        let title: String = words::helper_title(line).chars().take(40).collect();
        let at = at.display().to_string();
        let made = self.db().create_project_thread(bot, at).await?;
        let made = made.ok_or(crate::error::Error::NotFound)?;
        self.db().rename_thread(made.id, &title).await?;
        Ok(made)
    }

    /// Bring what the helper changed back into the project `dir` when it finished; say where its copy
    /// is when it did not, or when its changes do not fit any more.
    async fn take_in(
        &self,
        lent: &dyn LentCopy,
        thread: i64,
        dir: &Path,
        link: &mut Value,
        out: &mut ToolOutput,
    ) -> Result<()> {
        let at = lent.dir().display().to_string();
        let done = link["delegation_status"] == "completed" || link["assessment"] == "unverified";
        let said = if done {
            match lent.bring_back(dir).await {
                Ok(files) => {
                    let all: Vec<String> = files.iter().map(|f| f.display().to_string()).collect();
                    let short: Vec<String> = files.iter().map(|f| paths::shown(dir, f)).collect();
                    link["brought"] = json!(all);
                    // the copy is gone: what is said there from now on is about the project
                    let dir = dir.display().to_string();
                    self.db().set_thread_project(thread, dir).await?;
                    words::helper_brought(&short)
                }
                Err(why) => {
                    out.is_error = true;
                    words::helper_clash(&at, &why)
                }
            }
        } else {
            words::helper_left(&at)
        };
        out.text.push_str(&said);
        Ok(())
    }
}
