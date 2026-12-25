//! The person shows a job once and the Bot learns it: each press and each text, as words of the page and not
//! as places on it, written down while they do it (what goes into a password field never is), then made
//! into a draft of a skill by the Bot's own model.

use anybot_store::Db;
use anybot_tools::{Field, ModelAsk, Spot};
use serde_json::{Value, json};

use crate::learn::{Draft, parse};
use crate::pack::Incoming;
use crate::{Result, index, pending, save, words};

/// The most steps of one showing.
pub const MAX_STEPS: usize = 150;
/// The longest text of a step kept, in characters.
const TEXT: usize = 500;

/// One thing the person did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Step {
    /// `click`, `double_click`, `right_click`, `drag`, `type`, `key`, `open`, `back`, `forward`, `reload`, `tab` or `close_tab`.
    pub act: String,
    pub role: String,
    /// What it was done to, as the page calls it; the key, or the address.
    pub name: String,
    /// Where a drag ended.
    pub to: String,
    pub place: String,
    /// What was typed; `None` when nothing was, or it is not written down.
    pub text: Option<String>,
    /// Something was typed that is not written down.
    pub hidden: bool,
}

impl Step {
    /// The step as the API sends it.
    pub fn to_json(&self) -> Value {
        json!({
            "act": self.act, "role": self.role, "name": self.name, "to": self.to,
            "place": self.place, "text": self.text, "hidden": self.hidden,
        })
    }
}

/// What the person has shown so far.
#[derive(Debug, Clone, Default)]
pub struct Show {
    steps: Vec<Step>,
    /// The field being typed into, while nothing else was done since.
    typing: Option<Spot>,
    full: bool,
}

/// Whether what goes into `spot` may be written down.
fn open(spot: &Spot) -> bool {
    spot.field == Field::Open && !words::secret_name(&spot.name) && !words::secret_name(&spot.hint)
}

fn cut(text: &str) -> String {
    text.chars().take(TEXT).collect()
}

impl Show {
    /// The steps, oldest first.
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// Whether there was more than [`MAX_STEPS`].
    pub fn full(&self) -> bool {
        self.full
    }

    fn add(&mut self, step: Step) {
        self.typing = None;
        if self.steps.len() < MAX_STEPS {
            self.steps.push(step);
        } else {
            self.full = true;
        }
    }

    /// A button of the mouse went down on `spot`, for the `count`th time in a row.
    pub fn pressed(&mut self, spot: &Spot, right: bool, count: u64) {
        if count == 2
            && let Some(last) = self.steps.last_mut().filter(|s| s.act == "click")
        {
            "double_click".clone_into(&mut last.act);
            return;
        }
        if count > 2 {
            return;
        }
        self.add(Step {
            act: if right { "right_click" } else { "click" }.to_owned(),
            role: spot.role.clone(),
            name: spot.name.clone(),
            place: spot.place.clone(),
            ..Step::default()
        });
    }

    /// The button came up somewhere else, on `spot`: the last press was the start of a drag.
    pub fn dragged(&mut self, spot: &Spot) {
        if let Some(last) = self.steps.last_mut().filter(|s| s.act == "click") {
            "drag".clone_into(&mut last.act);
            last.to.clone_from(&spot.name);
        }
    }

    /// `text` was typed into `spot`.
    pub fn typed(&mut self, spot: &Spot, text: &str) {
        let known = open(spot);
        if !self.typing.as_ref().is_some_and(|t| t.same(spot)) {
            let had = self.steps.len();
            self.add(Step {
                act: "type".to_owned(),
                role: spot.role.clone(),
                name: spot.name.clone(),
                place: spot.place.clone(),
                text: known.then(String::new),
                hidden: !known,
                ..Step::default()
            });
            if self.steps.len() == had {
                return;
            }
            self.typing = Some(spot.clone());
        }
        if let Some(kept) = self.steps.last_mut().and_then(|s| s.text.as_mut()) {
            *kept = cut(&format!("{kept}{text}"));
        }
    }

    /// Some of the text of the last step may have gone elsewhere than into `spot`: none of it is kept.
    pub fn hide(&mut self, spot: &Spot) {
        if self.typing.as_ref().is_some_and(|t| t.same(spot))
            && let Some(last) = self.steps.last_mut()
        {
            last.text = None;
            last.hidden = true;
        }
    }

    /// What the field being typed into holds now, when `spot` is still that field: better than the keys.
    pub fn holds(&mut self, spot: &Spot) {
        let same = self.typing.as_ref().is_some_and(|t| t.same(spot));
        if let (true, true, Some(value)) = (same, open(spot), &spot.value)
            && let Some(kept) = self.steps.last_mut().and_then(|s| s.text.as_mut())
            && !value.is_empty()
        {
            *kept = cut(value);
        }
    }

    /// The key `key` with `mods` was pressed in `spot`. One that only changes the text of a field is no step.
    pub fn key(&mut self, spot: &Spot, key: &str, mods: &[String]) {
        let editing = spot.field != Field::None;
        if editing && key == "Backspace" && mods.is_empty() {
            if self.typing.as_ref().is_some_and(|t| t.same(spot))
                && let Some(kept) = self.steps.last_mut().and_then(|s| s.text.as_mut())
            {
                kept.pop();
            }
            return;
        }
        let moves =
            key.starts_with("Arrow") || matches!(key, "Backspace" | "Delete" | "Home" | "End");
        let edits = mods.iter().any(|m| m == "ctrl" || m == "meta")
            && matches!(key.to_lowercase().as_str(), "a" | "c" | "x" | "z" | "y");
        if editing && (moves || edits) {
            return;
        }
        let mut combo = mods.to_vec();
        // a single character could be one of a secret
        let plain = key.chars().count() == 1 && mods.iter().all(|m| m == "shift");
        if plain {
            return self.typed(spot, key);
        }
        combo.push(key.to_owned());
        self.add(Step {
            act: "key".to_owned(),
            name: combo.join("+"),
            place: spot.place.clone(),
            ..Step::default()
        });
    }

    /// The person used the toolbar: `act` with what it was given.
    pub fn went(&mut self, act: &str, to: &str) {
        self.add(Step {
            act: act.to_owned(),
            name: to.to_owned(),
            ..Step::default()
        });
    }
}

/// The sites and programs the steps were done in, once each.
fn places(steps: &[Step]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in steps {
        // `title host/path` in the browser, `program title` on a screen
        let mut words = s.place.split_whitespace();
        let (program, last) = (words.next(), words.next_back());
        let site = last
            .or(program)
            .and_then(|w| w.split_once('/'))
            .map(|(host, _)| host);
        let url = url::Url::parse(&s.name).ok();
        let opened = url.as_ref().and_then(url::Url::host_str);
        for p in [site.or(program), opened].into_iter().flatten() {
            let p = p.trim_start_matches("www.");
            // a short word would be in any skill
            if p.chars().count() > 3 && !out.iter().any(|o| o == p) {
                out.push(p.to_owned());
            }
        }
    }
    out
}

/// Why nothing came of a showing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Nothing {
    /// None of the Bot's models answered, and why.
    NoModel(String),
    /// What the model answered is no skill.
    NoDraft,
}

/// Write the steps of a showing of `goal` as a skill waiting for the person's yes, with the model of `bot`.
pub async fn draft(
    db: &Db,
    ask: &dyn ModelAsk,
    bot: i64,
    goal: &str,
    steps: &[Step],
) -> Result<std::result::Result<i64, Nothing>> {
    let known = index::offered(db, bot).await;
    let near = index::near(db, &known, &places(steps), &[goal.to_owned()]).await;
    let input = words::show_input(
        goal,
        &steps.iter().map(words::show_step).collect::<Vec<_>>(),
        &index::index_of(&known),
        &near,
    );
    let answer = match ask.ask(bot, words::SHOW_SYSTEM, &input).await {
        Ok(a) => a,
        Err(why) => return Ok(Err(Nothing::NoModel(why))),
    };
    let Some(Draft {
        name,
        description,
        instructions,
        ..
    }) = parse(&answer)
    else {
        return Ok(Err(Nothing::NoDraft));
    };
    let md = save::skill_md(&name, &description, &instructions);
    let files = vec![Incoming::new("SKILL.md", md)];
    pending::stage(db, "bot", &bot.to_string(), None, files)
        .await
        .map(Ok)
}

#[cfg(test)]
mod tests;
