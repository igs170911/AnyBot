//! Property tests for the fixed agent working-folder bug (#689).

use std::path::PathBuf;

use super::{Acp, AcpPool, AgentSpec};
use crate::Timeouts;
use proptest::prelude::*;

fn spec() -> AgentSpec {
    AgentSpec {
        key: "k".into(),
        name: "n".into(),
        command: "true".into(),
        login: String::new(),
        kind: "claude".into(),
    }
}

proptest! {
    // bug: a585f6df
    #[test]
    fn the_working_folder_an_agent_is_given_is_always_absolute(
        parts in proptest::collection::vec(prop_oneof!["[a-z]{1,5}", Just("..".to_owned()), Just(".".to_owned())], 1..5),
        absolute in any::<bool>(),
    ) {
        let rel: PathBuf = parts.iter().collect();
        let dir = if absolute { PathBuf::from("/").join(&rel) } else { rel };
        let a = Acp::new(spec(), dir.clone(), AcpPool::default(), Timeouts::default());
        prop_assert!(a.dir.is_absolute(), "{:?}", a.dir);
        if absolute {
            prop_assert_eq!(a.dir, dir);
        }
    }
}
