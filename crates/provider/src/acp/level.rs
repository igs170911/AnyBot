//! What an external agent can do with AnyBot's help (wiki 04): the level
//! shown on its card.

use serde_json::Value;

/// How much of AnyBot an agent can use.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Level {
    /// Its own file and terminal work is done by AnyBot, and it can use
    /// AnyBot's tools. (Not turned on yet: AnyBot offers no `fs`/`terminal`.)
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
    }
}
