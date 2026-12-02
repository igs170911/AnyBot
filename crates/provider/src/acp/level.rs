//! What an external agent can do with AnyBot's help (wiki 04): the level
//! shown on its card.

use serde_json::Value;

/// How much of AnyBot an agent can use.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Level {
    /// Its own file and terminal work is done by AnyBot (it used the `fs` and
    /// `terminal` methods we offered), and it can use AnyBot's tools.
    A,
    /// It can use AnyBot's tools over MCP; its own tools ask permission.
    B,
    /// Chat only.
    #[default]
    C,
}

impl Level {
    /// `A`, `B` or `C`.
    pub fn letter(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
        }
    }

    /// An agent that takes MCP and was seen using the `fs`/`terminal` methods
    /// offered to it is level A; anything else stays as it was.
    pub(super) fn measured(self, client_used: bool) -> Self {
        if self == Self::B && client_used {
            Self::A
        } else {
            self
        }
    }

    /// The level from the `initialize` answer: B when the agent takes MCP
    /// servers over http (AnyBot always offers its own).
    pub(super) fn read(init: &Value) -> Self {
        let http = init
            .pointer("/agentCapabilities/mcpCapabilities/http")
            .and_then(Value::as_bool)
            == Some(true);
        if http { Self::B } else { Self::C }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::Level;

    #[test]
    fn http_mcp_makes_level_b() {
        let b =
            json!({ "agentCapabilities": { "mcpCapabilities": { "http": true, "sse": false } } });
        assert_eq!(Level::read(&b), Level::B);
        let c = json!({ "agentCapabilities": { "mcpCapabilities": { "http": false } } });
        assert_eq!(Level::read(&c), Level::C);
        assert_eq!(Level::read(&json!({})), Level::C);
        assert_eq!(Level::B.measured(true), Level::A);
        assert_eq!(Level::B.measured(false), Level::B);
        assert_eq!(Level::C.measured(true), Level::C);
    }
}
