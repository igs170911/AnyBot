//! The templates a new Bot can start from.

use crate::catalog::Lang;
use crate::face::Face;

/// Longest Bot name, in characters (FR-bot-14).
pub const NAME_MAX: usize = 60;
/// Longest one-line description.
pub const DESCRIPTION_MAX: usize = 200;
/// Longest instructions text.
pub const INSTRUCTIONS_MAX: usize = 20_000;

/// The thinking levels a model can be set to.
pub const THINKING_LEVELS: [&str; 4] = ["auto", "fast", "balanced", "deep"];

/// Check one model entry of a Bot; the error is the `err.<code>` to show.
pub fn check_model_entry(model: &str, thinking: &str) -> Result<(), &'static str> {
    if model.trim().is_empty() {
        return Err("pick_model");
    }
    if !THINKING_LEVELS.contains(&thinking) {
        return Err("bad_thinking");
    }
    Ok(())
}

/// Check the text fields of a Bot; the error is the `err.<code>` to show.
pub fn check_bot_text(
    name: &str,
    description: &str,
    instructions: &str,
) -> Result<(), &'static str> {
    let n = name.trim().chars().count();
    if n == 0 || n > NAME_MAX {
        return Err("bot_name_length");
    }
    if description.chars().count() > DESCRIPTION_MAX {
        return Err("desc_long");
    }
    if instructions.chars().count() > INSTRUCTIONS_MAX {
        return Err("instructions_long");
    }
    Ok(())
}

/// A starting point for a new Bot.
#[derive(Debug, Clone, Copy)]
pub struct BotTemplate {
    /// Stable identifier.
    pub id: &'static str,
    /// Face of the tile; new Bots keep it unless the name decides otherwise.
    pub face: (&'static str, Option<&'static str>, &'static str),
    /// Whether the Bot may use files, the browser, the screen.
    pub tools: (bool, bool, bool),
}

impl BotTemplate {
    /// Name shown on the tile.
    pub fn label(&self, lang: Lang) -> &'static str {
        self.text(lang, "label")
    }

    /// One short line.
    pub fn description(&self, lang: Lang) -> &'static str {
        self.text(lang, "description")
    }

    /// Starting instructions.
    pub fn instructions(&self, lang: Lang) -> &'static str {
        self.text(lang, "instructions")
    }

    fn text(&self, lang: Lang, field: &str) -> &'static str {
        crate::catalog::lookup(lang, &format!("template.{}.{field}", self.id)).unwrap_or("")
    }

    /// The tile's face.
    pub fn face(&self) -> Face {
        Face::plain(self.face.0, self.face.1, self.face.2)
    }
}

/// All templates; the first is the blank one.
pub static TEMPLATES: &[BotTemplate] = &[
    BotTemplate {
        id: "blank",
        face: ("squircle", None, "#f2c14e"),
        tools: (false, false, false),
    },
    BotTemplate {
        id: "research",
        face: ("cat", Some("glasses"), "#7fc8ff"),
        tools: (false, true, false),
    },
    BotTemplate {
        id: "writing",
        face: ("ghost", Some("bow"), "#ff9fb2"),
        tools: (false, false, false),
    },
    BotTemplate {
        id: "computer",
        face: ("hex", Some("antenna"), "#9be3a6"),
        tools: (true, true, true),
    },
    BotTemplate {
        id: "support",
        face: ("blob", Some("headphones"), "#ffb27a"),
        tools: (false, false, false),
    },
    BotTemplate {
        id: "dev",
        face: ("capsule", Some("cap"), "#c3a6ff"),
        tools: (true, false, false),
    },
];

/// Look a template up by id.
pub fn template(id: &str) -> Option<&'static BotTemplate> {
    TEMPLATES.iter().find(|t| t.id == id)
}

#[cfg(test)]
mod bug_props_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_have_valid_faces() {
        for t in TEMPLATES {
            assert_eq!(t.face().validate(), Ok(()), "{}", t.id);
        }
    }
}
