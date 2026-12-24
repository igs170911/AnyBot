//! A workflow's picture: its cards, the lines between them and the notes
//! beside them, with the rules a line must keep (FR-wf-3, 4, 11, 13, 14).

mod order;
#[cfg(test)]
mod tests;
mod watch;

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::error::Invalid;
use crate::schedule::Rule;
pub use watch::Watch;

/// A card's number (unique among the cards and notes of one workflow).
pub type NodeId = u64;

/// What a workflow holds: the canvas.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Graph {
    /// The cards.
    #[serde(default)]
    pub nodes: Vec<Node>,
    /// The lines, from a card's way out to another card.
    #[serde(default)]
    pub edges: Vec<Edge>,
    /// What is drawn or written beside the cards; never run.
    #[serde(default)]
    pub notes: Vec<Note>,
}

/// One card. Where it sits never changes what runs (FR-wf-12).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    /// Its number.
    pub id: NodeId,
    /// Top-left corner on the canvas.
    #[serde(default)]
    pub x: f64,
    /// Top-left corner on the canvas.
    #[serde(default)]
    pub y: f64,
    /// What it does.
    #[serde(flatten)]
    pub kind: Kind,
}

/// What starts a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum On {
    /// Only the run button (or a Bot asked to run it).
    #[default]
    Manual,
    /// Its time rule comes round (FR-sch-1); the run button works too.
    Schedule,
    /// Its webhook is called (FR-wf-4); the run button works too.
    Webhook,
    /// A web page it looks at now and then has changed; the run button works too.
    Watch,
}

/// Who judges a condition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum Judge {
    /// A Bot, in a conversation of its own.
    Bot {
        /// The Bot.
        bot: i64,
    },
    /// A model asked directly.
    Model {
        /// The service.
        provider_id: i64,
        /// The model's name.
        model: String,
    },
}

/// The kinds of card, in the four groups of 「＋ 新增節點」 (FR-wf-3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Kind {
    /// Where a run starts; one per workflow, never removed (FR-wf-4).
    Trigger {
        /// What starts it.
        #[serde(default)]
        on: On,
        /// When, for a scheduled one (FR-sch-2); how often it looks, for one that watches a page.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rule: Option<Rule>,
        /// The page, for one that watches a page.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        watch: Option<Watch>,
    },
    /// Words handed on to the next step.
    Prompt {
        /// The words.
        #[serde(default)]
        text: String,
    },
    /// Files handed on to the next step.
    Material {
        /// Ids of files on the files page.
        #[serde(default)]
        files: Vec<String>,
    },
    /// A Bot does the task in a new conversation (FR-wf-5).
    Bot {
        /// The Bot.
        bot: i64,
        /// What it is asked to do.
        #[serde(default)]
        task: String,
        /// Whether it is told to hand files over.
        #[serde(default)]
        files: bool,
    },
    /// A model answers directly: no Bot, no tools (FR-wf-6).
    Model {
        /// The service.
        provider_id: i64,
        /// The model's name.
        model: String,
        /// The system prompt.
        #[serde(default)]
        system: String,
        /// What it is asked.
        #[serde(default)]
        prompt: String,
    },
    /// Yes or no about the last result, with two ways out (FR-wf-7).
    Check {
        /// Who decides.
        judge: Judge,
        /// What must hold.
        #[serde(default)]
        condition: String,
    },
    /// The run waits for the person (FR-wf-8).
    Approve {
        /// What the person is asked.
        #[serde(default)]
        prompt: String,
    },
    /// Where the result goes (FR-wf-9).
    Output {
        /// Into this Bot's chat.
        #[serde(default)]
        bot: Option<i64>,
        /// Tell the person.
        #[serde(default)]
        notify: bool,
        /// Keep it as a file.
        #[serde(default)]
        save: bool,
        /// The words; 「{結果}」 becomes the first line of the result.
        #[serde(default)]
        text: String,
    },
}

/// The way out of a condition a line leaves by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Port {
    /// 是.
    Yes,
    /// 否.
    No,
}

/// A line from one card to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edge {
    /// The card it leaves.
    pub from: NodeId,
    /// The card it enters.
    pub to: NodeId,
    /// Only out of a condition; none there means 是.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<Port>,
}

impl Edge {
    /// The way out it leaves by (only a condition has two).
    pub fn way(&self) -> Port {
        self.port.unwrap_or(Port::Yes)
    }
}

/// What a note is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteKind {
    /// A pen stroke.
    #[default]
    Pen,
    /// A sticky note.
    Sticky,
    /// A shape.
    Shape,
    /// Words.
    Text,
}

/// Something drawn or written on the canvas (FR-wf-14).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Note {
    /// Its number (shared with the cards).
    pub id: NodeId,
    /// What it is.
    #[serde(default)]
    pub kind: NoteKind,
    /// The box it sits in.
    #[serde(default)]
    pub x: f64,
    /// The box it sits in.
    #[serde(default)]
    pub y: f64,
    /// The box it sits in.
    #[serde(default)]
    pub w: f64,
    /// The box it sits in.
    #[serde(default)]
    pub h: f64,
    /// Its words.
    #[serde(default)]
    pub text: String,
    /// A colour name.
    #[serde(default)]
    pub color: String,
    /// Who put a sticky note there.
    #[serde(default)]
    pub author: String,
    /// A pen stroke's points, relative to x, y.
    #[serde(default)]
    pub points: Vec<[f64; 2]>,
}

impl Graph {
    /// A new workflow: only its trigger.
    pub fn new() -> Self {
        Self {
            nodes: vec![Node {
                id: 1,
                x: 0.0,
                y: 0.0,
                kind: Kind::Trigger {
                    on: On::Manual,
                    rule: None,
                    watch: None,
                },
            }],
            ..Self::default()
        }
    }

    /// The card numbered `id`.
    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    /// The trigger card.
    pub fn trigger(&self) -> Option<&Node> {
        self.nodes
            .iter()
            .find(|n| matches!(n.kind, Kind::Trigger { .. }))
    }

    /// The time rule, when the trigger is a scheduled one.
    pub fn schedule(&self) -> Option<&Rule> {
        match self.trigger().map(|n| &n.kind) {
            Some(Kind::Trigger {
                on: On::Schedule,
                rule: Some(r),
                ..
            }) => Some(r),
            _ => None,
        }
    }

    /// What is wrong with a scheduled trigger's rule (FR-sch-3).
    fn schedule_problem(&self) -> Option<Invalid> {
        match self.trigger().map(|n| &n.kind) {
            Some(Kind::Trigger {
                on: On::Schedule,
                rule,
                ..
            }) => match rule {
                Some(r) => r.problem(),
                None => Some(Invalid::RuleMissing),
            },
            Some(Kind::Trigger {
                on: On::Watch,
                rule,
                ..
            }) => watch::rule_problem(rule.as_ref()),
            _ => None,
        }
    }

    /// A number no card or note has.
    pub fn next_id(&self) -> NodeId {
        let cards = self.nodes.iter().map(|n| n.id);
        cards
            .chain(self.notes.iter().map(|n| n.id))
            .max()
            .unwrap_or(0)
            + 1
    }

    /// Whether `from` leads to `to` along the lines.
    pub(crate) fn reaches(&self, from: NodeId, to: NodeId) -> bool {
        let mut seen = vec![from];
        let mut i = 0;
        while let Some(&at) = seen.get(i) {
            if at == to {
                return true;
            }
            for e in self.edges.iter().filter(|e| e.from == at) {
                if !seen.contains(&e.to) {
                    seen.push(e.to);
                }
            }
            i += 1;
        }
        false
    }

    /// Why a line from `from` to `to` cannot be drawn, if it cannot (FR-wf-11).
    pub fn line_problem(&self, from: NodeId, to: NodeId, port: Option<Port>) -> Option<Invalid> {
        let (Some(a), Some(b)) = (self.node(from), self.node(to)) else {
            return Some(Invalid::NoSuchCard(if self.node(from).is_none() {
                from
            } else {
                to
            }));
        };
        if from == to {
            return Some(Invalid::ToItself);
        }
        if matches!(b.kind, Kind::Trigger { .. }) {
            return Some(Invalid::IntoTrigger);
        }
        if self.edges.iter().any(|e| e.from == from && e.to == to) {
            return Some(Invalid::Twice);
        }
        if port.is_some() && !matches!(a.kind, Kind::Check { .. }) {
            return Some(Invalid::PortNotCheck);
        }
        if self.reaches(to, from) {
            return Some(Invalid::Circle);
        }
        None
    }

    /// Draw a line, unless it breaks a rule (FR-wf-11).
    pub fn connect(&mut self, from: NodeId, to: NodeId, port: Option<Port>) -> Result<(), Invalid> {
        if let Some(why) = self.line_problem(from, to, port) {
            return Err(why);
        }
        self.edges.push(Edge { from, to, port });
        Ok(())
    }

    /// Take a card or a note away with its lines; the trigger stays (FR-wf-4).
    pub fn remove(&mut self, id: NodeId) -> Result<(), Invalid> {
        if self
            .node(id)
            .is_some_and(|n| matches!(n.kind, Kind::Trigger { .. }))
        {
            return Err(Invalid::TriggerStays);
        }
        self.nodes.retain(|n| n.id != id);
        self.notes.retain(|n| n.id != id);
        self.edges.retain(|e| e.from != id && e.to != id);
        Ok(())
    }

    /// Whether the whole picture keeps the rules: one trigger, numbers used
    /// once, and every line one that [`Graph::connect`] would draw.
    pub fn check(&self) -> Result<(), Invalid> {
        match self
            .nodes
            .iter()
            .filter(|n| matches!(n.kind, Kind::Trigger { .. }))
            .count()
        {
            0 => return Err(Invalid::NoTrigger),
            1 => {}
            _ => return Err(Invalid::TwoTriggers),
        }
        if let Some(why) = self.schedule_problem() {
            return Err(why);
        }
        let mut ids = BTreeSet::new();
        for id in self
            .nodes
            .iter()
            .map(|n| n.id)
            .chain(self.notes.iter().map(|n| n.id))
        {
            if !ids.insert(id) {
                return Err(Invalid::SameNumber(id));
            }
        }
        let mut drawn = Self {
            nodes: self.nodes.clone(),
            ..Self::default()
        };
        for e in &self.edges {
            drawn.connect(e.from, e.to, e.port)?;
        }
        Ok(())
    }
}
