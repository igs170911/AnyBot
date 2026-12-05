//! Why a workflow's picture breaks a rule; each has a code the web translates.

use crate::graph::NodeId;

/// A rule the picture breaks.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Invalid {
    /// There is no trigger.
    #[error("the workflow has no trigger")]
    NoTrigger,
    /// There is more than one trigger.
    #[error("the workflow has more than one trigger")]
    TwoTriggers,
    /// The trigger cannot be removed.
    #[error("the trigger cannot be removed")]
    TriggerStays,
    /// Two cards or notes have the same number.
    #[error("number {0} is used twice")]
    SameNumber(NodeId),
    /// A line names a card that is not there.
    #[error("there is no card {0}")]
    NoSuchCard(NodeId),
    /// A line from a card to itself.
    #[error("a card cannot lead to itself")]
    ToItself,
    /// The same line twice.
    #[error("the line is there already")]
    Twice,
    /// A line into the trigger.
    #[error("nothing can lead into the trigger")]
    IntoTrigger,
    /// A line that closes a circle.
    #[error("the line would close a circle")]
    Circle,
    /// A 是／否 way out of a card that is not a condition.
    #[error("only a condition has yes and no")]
    PortNotCheck,
}

impl Invalid {
    /// The code the web translates (`err.<code>`).
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoTrigger => "flow_no_trigger",
            Self::TwoTriggers => "flow_two_triggers",
            Self::TriggerStays => "flow_trigger_stays",
            Self::SameNumber(_) => "flow_same_number",
            Self::NoSuchCard(_) => "flow_no_such_card",
            Self::ToItself => "flow_line_to_itself",
            Self::Twice => "flow_line_twice",
            Self::IntoTrigger => "flow_line_into_trigger",
            Self::Circle => "flow_line_circle",
            Self::PortNotCheck => "flow_port_not_check",
        }
    }
}

/// Why the engine did not do what it was asked.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The database failed.
    #[error(transparent)]
    Store(#[from] anybot_store::Error),
    /// A stored picture is not readable.
    #[error("the workflow's picture is not readable: {0}")]
    Unreadable(#[from] serde_json::Error),
    /// The picture breaks a rule.
    #[error(transparent)]
    Invalid(#[from] Invalid),
    /// No such workflow.
    #[error("there is no such workflow")]
    NoFlow,
    /// No such run.
    #[error("there is no such run")]
    NoRun,
    /// Nothing comes after the trigger.
    #[error("the workflow has no steps yet")]
    NoSteps,
    /// A run of it is going (asked by hand).
    #[error("the workflow is running already")]
    AlreadyRunning,
    /// Ten runs wait already.
    #[error("the queue of the workflow is full")]
    QueueFull,
    /// The run is not in a state that allows this.
    #[error("the run is {0}")]
    Wrong(String),
    /// Only a Bot, model or condition card can be tried on its own.
    #[error("this card cannot be tried on its own")]
    CannotTry,
    /// A card tried on its own failed.
    #[error("the card failed: {0}")]
    Failed(String),
}

impl Error {
    /// The code the web translates (`err.<code>`).
    pub fn code(&self) -> &'static str {
        match self {
            Self::Store(_) | Self::Unreadable(_) => "internal",
            Self::Invalid(i) => i.code(),
            Self::NoFlow => "flow_not_found",
            Self::NoRun => "flow_run_not_found",
            Self::NoSteps => "flow_no_steps",
            Self::AlreadyRunning => "flow_already_running",
            Self::QueueFull => "flow_queue_full",
            Self::Wrong(_) => "flow_run_wrong_state",
            Self::CannotTry => "flow_cannot_try",
            Self::Failed(_) => "flow_try_failed",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_refusal_has_a_code_for_the_web() {
        assert_eq!(Error::from(Invalid::Circle).code(), "flow_line_circle");
        for (e, code) in [
            (Error::NoFlow, "flow_not_found"),
            (Error::NoRun, "flow_run_not_found"),
            (Error::NoSteps, "flow_no_steps"),
            (Error::AlreadyRunning, "flow_already_running"),
            (Error::QueueFull, "flow_queue_full"),
            (Error::Wrong("done".into()), "flow_run_wrong_state"),
            (Error::CannotTry, "flow_cannot_try"),
            (Error::Failed("x".into()), "flow_try_failed"),
        ] {
            assert_eq!(e.code(), code);
        }
        let all = [
            Invalid::NoTrigger,
            Invalid::TwoTriggers,
            Invalid::TriggerStays,
            Invalid::SameNumber(1),
            Invalid::NoSuchCard(1),
            Invalid::ToItself,
            Invalid::Twice,
            Invalid::IntoTrigger,
            Invalid::Circle,
            Invalid::PortNotCheck,
        ];
        let codes: std::collections::BTreeSet<&str> = all.iter().map(Invalid::code).collect();
        assert_eq!(codes.len(), all.len());
    }
}
