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
    /// The server wants the person to sign in, or to sign in again.
    #[error("the person has to sign in first (Manage > Skills > Connected apps)")]
    SignIn,
    /// The server says nothing about how to sign in.
    #[error("no sign-in offered")]
    NoSignIn,
    /// The service refused the sign-in, or it broke on the way.
    #[error("sign-in failed: {0}")]
    SignInFailed(String),
    /// The person came back from a sign-in this AnyBot did not start, or started too long ago.
    #[error("no such sign-in")]
    SignInLost,
    /// A screen asked for a tool that is not one of this server's tools a screen may call.
    #[error("the tool {0} may not be called by a screen")]
    NotForScreen(String),
    /// A screen asked for a tool that changes things, and the person has not said yes yet.
    #[error("the tool {0} needs the person's confirmation")]
    Confirm(String),
    /// The address of a screen's page is not a `ui://` one.
    #[error("not a ui:// address: {0}")]
    BadUri(String),
    /// The server gave no HTML page for the address.
    #[error("no page at {0}")]
    NoPage(String),
}

impl Error {
    /// The `err.<code>` to show and its parameters.
    pub fn code(&self) -> (&'static str, Vec<(&'static str, String)>) {
        match self {
            Self::BadConfig(_) => ("mcp_bad_config", Vec::new()),
            Self::Secret(id) => ("mcp_secret_unreadable", vec![("id", id.to_string())]),
            Self::Connect(why) => ("mcp_connect_failed", vec![("why", why.clone())]),
            Self::Timeout => ("mcp_timeout", Vec::new()),
            Self::SignIn => ("mcp_sign_in", Vec::new()),
            Self::NoSignIn => ("mcp_no_sign_in", Vec::new()),
            Self::SignInFailed(why) => ("mcp_sign_in_failed", vec![("why", why.clone())]),
            Self::SignInLost => ("mcp_sign_in_lost", Vec::new()),
            Self::NotForScreen(tool) => ("mcp_app_tool_refused", vec![("tool", tool.clone())]),
            Self::Confirm(tool) => ("mcp_app_confirm", vec![("tool", tool.clone())]),
            Self::BadUri(uri) => ("mcp_app_bad_uri", vec![("uri", uri.clone())]),
            Self::NoPage(uri) => ("mcp_app_no_page", vec![("uri", uri.clone())]),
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
        assert_eq!(Error::Confirm("bump".into()).code().0, "mcp_app_confirm");
        assert_eq!(Error::NotForScreen("t".into()).code().1[0].1, "t");
        assert_eq!(Error::BadUri("x".into()).code().0, "mcp_app_bad_uri");
        assert_eq!(Error::SignIn.code().0, "mcp_sign_in");
        assert_eq!(Error::NoSignIn.code().0, "mcp_no_sign_in");
        assert_eq!(Error::SignInLost.code().0, "mcp_sign_in_lost");
        assert_eq!(Error::SignInFailed("no".into()).code().1[0].1, "no");
        assert_eq!(Error::NoPage("ui://a".into()).code().0, "mcp_app_no_page");
    }
}
