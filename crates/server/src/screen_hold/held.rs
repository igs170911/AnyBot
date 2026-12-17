//! The computer tool, on this computer and on a hand, behind the host's hold on the screen. A Bot that finds
//! another conversation on the screen waits in line — or, where the computer can make one (Linux with Xvfb),
//! works on a desktop of its own from then on.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use anybot_browser::Browser;
use anybot_machine::Caps;
use anybot_screen::Screen;
use anybot_store::HOST_ID;
use anybot_tools::needs::State;
use anybot_tools::{BoxFuture, Machines, Note, PermitCheck, Tool, ToolContext, ToolOutput};
use serde_json::Value;

use super::{Pass, ScreenHold, bot_name};

/// A tool that asks the hold of the host's own screen before it acts.
pub(crate) struct HeldComputer {
    inner: Arc<dyn Tool>,
    hold: ScreenHold,
    /// The host's screen, with the desktops of their own when it can make them.
    screen: Screen,
    check: Arc<dyn PermitCheck>,
}

impl HeldComputer {
    /// `inner` (the computer tool of `screen`) behind `hold`.
    pub(crate) fn wrap(
        inner: Arc<dyn Tool>,
        hold: &ScreenHold,
        screen: &Screen,
        check: &Arc<dyn PermitCheck>,
    ) -> Arc<dyn Tool> {
        Arc::new(Self {
            inner,
            hold: hold.clone(),
            screen: screen.clone(),
            check: check.clone(),
        })
    }

    async fn held(&self, args: Value, ctx: ToolContext) -> ToolOutput {
        // a Bot that works on a desktop of its own stays there
        let mine = self
            .screen
            .run_on_desk(args.clone(), ctx.clone(), &self.check, None)
            .await;
        if let Ok(Some(out)) = mine {
            return out;
        }
        let elsewhere = self.screen.desks().is_some();
        let mut pass = self.hold.pass(HOST_ID, &args, &ctx, elsewhere).await;
        if let Pass::Busy(bot) = pass {
            let name = bot_name(&ctx, bot).await;
            let own = self
                .screen
                .run_on_desk(args.clone(), ctx.clone(), &self.check, Some(&name))
                .await;
            match own {
                Ok(Some(out)) => return out,
                // no desktop of its own after all: wait in line
                _ => pass = self.hold.pass(HOST_ID, &args, &ctx, false).await,
            }
        }
        match pass {
            Pass::Go | Pass::Busy(_) => self.inner.run(args, ctx).await,
            Pass::Refused(why) => ToolOutput::error(why),
            Pass::GaveBack => ToolOutput::ok(anybot_screen::given_back()),
        }
    }
}

impl Tool for HeldComputer {
    fn name(&self) -> &str {
        self.inner.name()
    }
    fn description(&self) -> &str {
        self.inner.description()
    }
    fn notes(&self) -> &[Note] {
        self.inner.notes()
    }
    fn schema(&self) -> Value {
        self.inner.schema()
    }
    fn category(&self) -> Option<&str> {
        self.inner.category()
    }
    fn kind(&self) -> Option<&'static str> {
        self.inner.kind()
    }
    fn ready(&self) -> bool {
        self.inner.ready()
    }
    fn one_at_a_time(&self) -> bool {
        self.inner.one_at_a_time()
    }
    fn items_field(&self, args: &Value) -> Option<&'static str> {
        self.inner.items_field(args)
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(self.held(args, ctx))
    }
}

/// The hands (`M` is the hub; tests put another [`Machines`] there), with the computer tool of a hand behind the hold the host keeps for its screen,
/// and the browser tool of a hand waiting while the person drives the tab (the host keeps that, too).
pub(crate) struct HeldMachines<M> {
    inner: M,
    hold: ScreenHold,
    browser: Browser,
    /// The Bots working on a desktop of their own on a hand (machine, Bot): the Bot using that hand's screen
    /// then, and when they last did.
    desks: Mutex<HashMap<(i64, i64), (String, Instant)>>,
}

/// Whether the hand described by `caps_json` can give a Bot a desktop of its own: Linux with Xvfb.
fn makes_desks(caps_json: &str) -> bool {
    Caps::from_json(caps_json).is_some_and(|c| {
        c.os == "linux"
            && c.needs.is_some_and(|n| {
                n.items
                    .iter()
                    .any(|i| i.id == "own_desktop" && i.state == State::Ok)
            })
    })
}

impl<M> HeldMachines<M> {
    /// `inner` (the hub) behind `hold` and the person's hands on the tab of `browser`.
    pub(crate) fn new(inner: M, hold: &ScreenHold, browser: &Browser) -> Self {
        Self {
            inner,
            hold: hold.clone(),
            browser: browser.clone(),
            desks: Mutex::default(),
        }
    }

    /// The Bot using the hand's screen when this Bot got its own desktop there, while that desktop is still open.
    fn desk_of(&self, machine: i64, bot: i64) -> Option<String> {
        let mut desks = self.desks.lock().unwrap_or_else(PoisonError::into_inner);
        desks.retain(|_, (_, at)| at.elapsed() < anybot_screen::DESK_IDLE);
        let (holder, at) = desks.get_mut(&(machine, bot))?;
        *at = Instant::now();
        Some(holder.clone())
    }

    fn set_desk(&self, machine: i64, bot: i64, holder: String) {
        let mut desks = self.desks.lock().unwrap_or_else(PoisonError::into_inner);
        desks.insert((machine, bot), (holder, Instant::now()));
    }

    /// Where a hand's computer call goes: `Ok(Some(holder))` to the Bot's own desktop there (the host sends `desk`),
    /// `Ok(None)` to the hand's screen, `Err` for what to tell the Bot instead.
    async fn route(
        &self,
        machine: i64,
        args: &Value,
        ctx: &ToolContext,
    ) -> Result<Option<String>, ToolOutput> {
        if let Some(holder) = self.desk_of(machine, ctx.bot_id) {
            return Ok(Some(holder));
        }
        let elsewhere = match ctx.db.get_machine(machine).await {
            Ok(Some(m)) => makes_desks(&m.caps_json),
            _ => false,
        };
        match self.hold.pass(machine, args, ctx, elsewhere).await {
            Pass::Go => Ok(None),
            Pass::Busy(bot) => {
                let name = bot_name(ctx, bot).await;
                self.set_desk(machine, ctx.bot_id, name.clone());
                Ok(Some(name))
            }
            Pass::Refused(why) => Err(ToolOutput::error(why)),
            Pass::GaveBack => Err(ToolOutput::ok(anybot_screen::given_back())),
        }
    }
}

impl<M: Machines> Machines for HeldMachines<M> {
    fn remote(&self, tool: &str) -> bool {
        self.inner.remote(tool)
    }

    fn run<'a>(
        &'a self,
        machine: i64,
        tool: &'a str,
        args: Value,
        ctx: ToolContext,
    ) -> BoxFuture<'a, ToolOutput> {
        Box::pin(async move {
            let mut args = args;
            if tool == "browser" {
                self.browser.wait_released(&ctx).await;
            }
            if tool == "computer" {
                match self.route(machine, &args, &ctx).await {
                    Ok(None) => {}
                    // the hand runs it on the Bot's own desktop there (`desk` names who has its screen)
                    Ok(Some(holder)) => {
                        if let Some(o) = args.as_object_mut() {
                            o.insert("desk".to_owned(), Value::String(holder));
                        }
                    }
                    Err(out) => return out,
                }
            }
            self.inner.run(machine, tool, args, ctx).await
        })
    }
}

#[cfg(test)]
mod desk_tests;
#[cfg(test)]
mod tests;
