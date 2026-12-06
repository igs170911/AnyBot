//! Finds the Chromium-family browser installed on this machine (FR-br-1), by the one list of what AnyBot needs (FR-set-32).

use std::path::PathBuf;

use anybot_tools::needs::{Probe, find_program};

/// The browser to start, if this machine has one: Chromium before Chrome before Edge.
pub fn find_browser() -> Option<PathBuf> {
    find_program("browser", &Probe::here(false))
}
