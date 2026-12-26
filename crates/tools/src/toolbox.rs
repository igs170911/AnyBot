//! The registered tools and the gate in front of them.

use std::sync::Arc;

use anybot_store::{Db, Vault, ViewCtx};
use serde_json::Value;

use crate::builtin::builtin_tools;
use crate::{Copies, Gate, Machines, NoCopies, NoGate, NoMachines, Questions, Tool, ToolSource};

#[derive(Clone)]
pub struct Toolbox {
    tools: Vec<Arc<dyn Tool>>,
    gate: Arc<dyn Gate>,
    vault: Option<Vault>,
    questions: Questions,
    machines: Arc<dyn Machines>,
    source: Option<Arc<dyn ToolSource>>,
    copies: Arc<dyn Copies>,
    review: Vec<Arc<dyn Tool>>,
}

impl std::fmt::Debug for Toolbox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<&str> = self.tools.iter().map(|t| t.name()).collect();
        f.debug_struct("Toolbox").field("tools", &names).finish()
    }
}

impl Default for Toolbox {
    /// The built-in tools (`now`, `wait`, `work_notes`, `ask_user`) behind a
    /// gate that refuses everything until [`Toolbox::with_gate`] puts the
    /// real one in front.
    fn default() -> Self {
        let mut b = Self::empty();
        for t in builtin_tools() {
            b.register(t);
        }
        let ask = b.questions.tool();
        b.register(ask);
        b
    }
}

impl Toolbox {
    /// No tools, and a gate that refuses everything.
    pub fn empty() -> Self {
        Self {
            tools: Vec::new(),
            gate: Arc::new(NoGate),
            vault: None,
            questions: Questions::default(),
            machines: Arc::new(NoMachines),
            source: None,
            copies: Arc::new(NoCopies),
            review: Vec::new(),
        }
    }

    /// The questions `ask_user` is waiting on; answers go in here.
    pub fn questions(&self) -> &Questions {
        &self.questions
    }

    /// Take the questions of another owner, so a tool outside the toolbox can put
    /// a card in front of the user through the same list `ask_user` uses.
    #[must_use]
    pub fn with_questions(mut self, questions: Questions) -> Self {
        self.questions = questions;
        let ask = self.questions.tool();
        self.register(ask);
        self
    }

    /// Add a tool; one with the same name is replaced.
    pub fn register(&mut self, tool: Arc<dyn Tool>) {
        self.tools.retain(|t| t.name() != tool.name());
        self.tools.push(tool);
    }

    /// Add every tool of `tools` (the file and command tools, for one).
    #[must_use]
    pub fn with_tools(mut self, tools: impl IntoIterator<Item = Arc<dyn Tool>>) -> Self {
        for t in tools {
            self.register(t);
        }
        self
    }

    /// Put `gate` in front of every tool run.
    #[must_use]
    pub fn with_gate(mut self, gate: Arc<dyn Gate>) -> Self {
        self.gate = gate;
        self
    }

    /// Run the calls that name another machine through `machines` (FR-mach-11).
    #[must_use]
    pub fn with_machines(mut self, machines: Arc<dyn Machines>) -> Self {
        self.machines = machines;
        self
    }

    /// Offer the tools of `source` too (the MCP servers a person connected).
    #[must_use]
    pub fn with_source(mut self, source: Arc<dyn ToolSource>) -> Self {
        self.source = Some(source);
        self
    }

    /// Have the helpers of a Bot that change files work in the copies `copies` lends.
    #[must_use]
    pub fn with_copies(mut self, copies: Arc<dyn Copies>) -> Self {
        self.copies = copies;
        self
    }

    /// The tools a turn that checks the changes of a project has besides (`/review`); no other turn
    /// is offered them.
    #[must_use]
    pub fn with_review(mut self, tools: Vec<Arc<dyn Tool>>) -> Self {
        self.review = tools;
        self
    }

    /// The tools of [`Self::with_review`].
    pub fn review(&self) -> &[Arc<dyn Tool>] {
        &self.review
    }

    /// Who lends copies of a project.
    pub fn copies(&self) -> &Arc<dyn Copies> {
        &self.copies
    }

    /// The machines other than the host.
    pub fn machines(&self) -> &Arc<dyn Machines> {
        &self.machines
    }

    /// Hide every secret of `vault` in what any tool returns, before the
    /// model or the steps list sees it (FR-sec-11).
    #[must_use]
    pub fn with_vault(mut self, vault: Vault) -> Self {
        self.vault = Some(vault);
        self
    }

    /// A tool's result (`text`, and `detail` for the steps list) with every
    /// secret masked. When the secrets cannot be opened to look for them, the
    /// result is withheld instead of sent as it is.
    pub async fn redact(
        &self,
        db: &Db,
        text: &str,
        detail: Option<Value>,
    ) -> (String, Option<Value>) {
        let Some(vault) = &self.vault else {
            return (text.to_owned(), detail);
        };
        match vault.redactor(db).await {
            Ok(r) => (r.redact(text), detail.map(|d| r.redact_json(&d))),
            Err(_) => (crate::words::WITHHELD.to_owned(), None),
        }
    }

    /// The gate in front of the tools.
    pub fn gate(&self) -> &Arc<dyn Gate> {
        &self.gate
    }

    /// The tool called `name`, if registered.
    pub fn find(&self, name: &str) -> Option<Arc<dyn Tool>> {
        let own = self.tools.iter().find(|t| t.name() == name).cloned();
        own.or_else(|| self.source.as_ref().and_then(|s| s.find(name)))
    }

    /// The tools this Bot may be shown: its switches allow them and the gate
    /// does not hide them (FR-loop-2). Each description carries the notes
    /// whose tools are in this list too.
    pub async fn offered(&self, db: &Db, bot_id: i64) -> Vec<Arc<dyn Tool>> {
        let mut out = Vec::new();
        self.gate.refresh(bot_id).await;
        // switching machines is pointless while the host is the only one
        let alone = db.list_machines().await.map_or(true, |m| m.len() < 2);
        for t in &self.tools {
            // a tool this computer cannot run (no browser installed) is not offered, unless a hand may have it (FR-set-35)
            let unready = alone && !t.ready();
            if self.gate.hides(bot_id, t.name())
                || unready
                || (alone && t.name() == crate::USE_MACHINE)
            {
                continue;
            }
            if let Some(cat) = t.category()
                && switch(db, bot_id, cat).await != Some(true)
            {
                continue;
            }
            out.push(t.clone());
        }
        if let Some(source) = &self.source {
            let more = source.tools_for(db, bot_id).await;
            out.extend(
                more.into_iter()
                    .filter(|t| !self.gate.hides(bot_id, t.name())),
            );
        }
        crate::describe::for_offered(out)
    }

    /// The categories of 「能做什麼」 that are switched off for this Bot though this computer
    /// could do them: the Bot tells the person which one to open instead of only refusing.
    /// Managing AnyBot is left out: a Bot does not ask for that.
    pub async fn switched_off(&self, db: &Db, bot_id: i64) -> Vec<&'static str> {
        let mut out = Vec::new();
        for cat in ["files", "browser", "screen"] {
            let able = |t: &Arc<dyn Tool>| t.category() == Some(cat) && t.ready();
            if self.tools.iter().any(able) && switch(db, bot_id, cat).await == Some(false) {
                out.push(cat);
            }
        }
        out
    }
}

/// Whether the switch `bot.tools.<cat>` is on for this Bot; `None` when it cannot be read.
async fn switch(db: &Db, bot_id: i64, cat: &str) -> Option<bool> {
    let ctx = ViewCtx {
        bot: Some(bot_id),
        device: None,
    };
    let read = db.get_setting(&format!("bot.tools.{cat}"), ctx).await;
    read.ok().and_then(|(v, _)| v.as_bool())
}

#[cfg(test)]
#[path = "toolbox_tests.rs"]
mod tests;
