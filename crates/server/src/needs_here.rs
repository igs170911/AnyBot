//! What this computer has of the list of what AnyBot needs (FR-set-34): checked once at every start.

use anybot_tools::needs::{Probe, Report, check};

use crate::hand::has_screen;

/// Check this computer (the screen tool's driver is as the list leaves it; callers that know better put it in).
pub(crate) async fn report() -> Report {
    tokio::task::spawn_blocking(|| check(&Probe::here(has_screen())))
        .await
        .unwrap_or_default()
}

/// The line written to the log at start: what is missing, or nothing.
pub(crate) fn startup_line(report: &Report) -> Option<String> {
    let lacking = report.lacking();
    (!lacking.is_empty()).then(|| {
        format!(
            "this computer lacks: {} (Manage > System > This computer can install them)",
            lacking.join(", ")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use anybot_tools::needs::{Found, State};

    fn found(id: &str, state: State) -> Found {
        Found {
            id: id.into(),
            state,
            version: String::new(),
            at: String::new(),
        }
    }

    // FR-set-34
    #[test]
    fn the_start_names_what_is_missing_and_says_nothing_when_all_is_there() {
        let mut r = Report {
            items: vec![found("browser", State::Ok), found("python", State::Old)],
            manager: String::new(),
        };
        let line = startup_line(&r).unwrap();
        assert!(line.contains("python") && !line.contains("browser"));
        r.items[1].state = State::Ok;
        assert_eq!(startup_line(&r), None);
    }

    #[tokio::test]
    async fn this_computer_can_be_checked() {
        let r = report().await;
        assert!(r.items.iter().any(|f| f.id == "browser"));
    }
}
