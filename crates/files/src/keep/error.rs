//! What can keep a project from being kept, compared or put back.

/// Why a project could not be kept, compared or put back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeepError {
    /// The conversation works in no project, or its folder is gone.
    NoProject,
    /// There is no git on this computer.
    NoGit,
    /// More, or larger, files than a project has.
    TooBig,
    /// Nothing was kept at that point (or it is too old by now).
    NotKept,
    /// Putting this back would take a file along that was to stay.
    InTheWay(String),
    /// Something else, as git or the system said it.
    Failed(String),
}

impl KeepError {
    pub(super) fn io(e: impl std::fmt::Display) -> Self {
        Self::Failed(e.to_string())
    }

    /// The code the web page has words for.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoProject => "project_none",
            Self::NoGit => "project_no_git",
            Self::TooBig => "project_too_big",
            Self::NotKept => "project_not_kept",
            Self::InTheWay(_) => "project_in_the_way",
            Self::Failed(_) => "project_failed",
        }
    }

    /// What the words of [`Self::code`] are filled in with.
    pub fn why(&self) -> &str {
        match self {
            Self::InTheWay(s) | Self::Failed(s) => s,
            _ => "",
        }
    }
}

impl From<anybot_store::Error> for KeepError {
    fn from(e: anybot_store::Error) -> Self {
        Self::io(e)
    }
}
