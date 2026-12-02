//! The registered tools and the gate in front of them.

use std::sync::Arc;

use anybot_store::{Db, ViewCtx};

use crate::builtin::builtin_tools;
use crate::{Gate, NoGate, Tool};

#[derive(Clone)]
pub struct Toolbox {
    tools: Vec<Arc<dyn Tool>>,
    gate: Arc<dyn Gate>,
}

impl std::fmt::Debug for Toolbox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<&str> = self.tools.iter().map(|t| t.name()).collect();
        f.debug_struct("Toolbox").field("tools", &names).finish()
    }
}

impl Default for Toolbox {
    /// The built-in tools (`now`, `wait`) behind a gate that refuses
    /// everything until [`Toolbox::with_gate`] puts the real one in front.
    fn default() -> Self {
        let mut b = Self::empty();
        for t in builtin_tools() {
            b.register(t);
        }
        b
    }
}

impl Toolbox {
    /// No tools, and a gate that refuses everything.
    pub fn empty() -> Self {
        Self {
            tools: Vec::new(),
            gate: Arc::new(NoGate),
        }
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

    /// The gate in front of the tools.
    pub fn gate(&self) -> &Arc<dyn Gate> {
        &self.gate
    }

    /// The tool called `name`, if registered.
    pub fn find(&self, name: &str) -> Option<Arc<dyn Tool>> {
        self.tools.iter().find(|t| t.name() == name).cloned()
    }

    /// The tools this Bot may be shown: its switches allow them and the gate
    /// does not hide them (FR-loop-2).
    pub async fn offered(&self, db: &Db, bot_id: i64) -> Vec<Arc<dyn Tool>> {
        let mut out = Vec::new();
        self.gate.refresh(bot_id).await;
        for t in &self.tools {
            if self.gate.hides(bot_id, t.name()) {
                continue;
            }
            if let Some(cat) = t.category() {
                let ctx = ViewCtx {
                    bot: Some(bot_id),
                    device: None,
                };
                let on = db.get_setting(&format!("bot.tools.{cat}"), ctx).await;
                if !on.is_ok_and(|(v, _)| v.as_bool() == Some(true)) {
                    continue;
                }
            }
            out.push(t.clone());
        }
        out
    }
}
