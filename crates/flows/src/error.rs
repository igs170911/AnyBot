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
