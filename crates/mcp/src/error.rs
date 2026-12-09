//! What can go wrong between AnyBot and an MCP server, as codes the web translates.

/// Everything that can go wrong with a connection to an MCP server.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The setup cannot be used (no command, no address, a bad header).
    #[error("bad setup: {0}")]
    BadConfig(String),
    /// A secret the setup refers to is gone or cannot be opened.
    #[error("secret {0} cannot be opened")]
    Secret(i64),
    /// The server could not be started or reached, or answered with an error.
    #[error("{0}")]
    Connect(String),
    /// The server did not answer in time.
    #[error("timed out")]
    Timeout,
}

impl Error {
    /// The `err.<code>` to show and its parameters.
    pub fn code(&self) -> (&'static str, Vec<(&'static str, String)>) {
        match self {
            Self::BadConfig(_) => ("mcp_bad_config", Vec::new()),
            Self::Secret(id) => ("mcp_secret_unreadable", vec![("id", id.to_string())]),
            Self::Connect(why) => ("mcp_connect_failed", vec![("why", why.clone())]),
            Self::Timeout => ("mcp_timeout", Vec::new()),
        }
    }
}

/// Result alias of this crate.
pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_error_has_a_code_the_web_knows() {
        assert_eq!(Error::Timeout.code().0, "mcp_timeout");
        assert_eq!(Error::Secret(4).code().1, vec![("id", "4".to_owned())]);
        let (code, params) = Error::Connect("refused".into()).code();
        assert_eq!(
            (code, params[0].1.as_str()),
            ("mcp_connect_failed", "refused")
        );
        assert_eq!(Error::BadConfig("x".into()).code().0, "mcp_bad_config");
    }
}
