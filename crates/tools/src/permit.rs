//! The permit (NFR-gate-1) as a tool is run with it. The gate signs and
//! checks it (`anybot-gate`); here it is only what travels in a [`ToolContext`](crate::ToolContext).

/// A permit to run one call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permit {
    token: String,
}

impl Permit {
    /// A permit holding `token`, signed by the gate that gives it out.
    pub fn signed(token: String) -> Self {
        Self { token }
    }

    /// The signed text, for handing to another machine.
    pub fn token(&self) -> &str {
        &self.token
    }

    /// A permit nobody signed: what the open gate (no rules at all, tests)
    /// hands out. It never verifies.
    pub fn unchecked() -> Self {
        Self {
            token: String::new(),
        }
    }
}
