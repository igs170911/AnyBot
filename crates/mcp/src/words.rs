//! The texts a Bot reads in the result of an MCP tool.

/// An MCP server said a tool failed and gave no text.
pub(crate) const FAILED_NO_TEXT: &str = "The tool reported an error and gave no details.";
/// A tool returned nothing at all.
pub(crate) const EMPTY: &str = "The tool ran and returned nothing.";

/// A picture that was stored as a file.
pub(crate) fn image_saved(name: &str) -> String {
    format!("[image saved as the file {name}]")
}

/// A picture that could not be stored or read.
pub(crate) fn image_lost(why: &str) -> String {
    format!("[an image came back but could not be used: {why}]")
}

/// More pictures than the one that is shown.
pub(crate) fn images_left_out(n: usize) -> String {
    format!("[{n} more image(s) left out]")
}

/// An audio part, which a Bot cannot use.
pub(crate) fn audio_left_out(mime: &str) -> String {
    format!("[audio ({mime}) left out]")
}

/// A resource the tool pointed to.
pub(crate) fn resource_link(uri: &str, name: &str) -> String {
    if name.is_empty() {
        format!("[resource {uri}]")
    } else {
        format!("[resource {name}: {uri}]")
    }
}

/// A resource embedded in the result that is not text.
pub(crate) fn resource_blob(uri: &str, mime: &str) -> String {
    format!("[resource {uri} ({mime}), binary data left out]")
}

/// A tool's own description, without what [`via`] added for the model (for the person's screen).
pub fn own_description(description: &str, server: &str) -> String {
    if description == format!("A tool of the MCP server {server}.") {
        return String::new();
    }
    let tail = format!(" (MCP server {server})");
    description
        .strip_suffix(&tail)
        .unwrap_or(description)
        .to_owned()
}

/// What the model is told about where the tool comes from.
pub(crate) fn via(description: &str, server: &str) -> String {
    if description.is_empty() {
        format!("A tool of the MCP server {server}.")
    } else {
        format!("{description} (MCP server {server})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_gets_the_tools_own_description_back() {
        assert_eq!(
            own_description(&via("Say it back", "gh"), "gh"),
            "Say it back"
        );
        assert_eq!(own_description(&via("", "gh"), "gh"), "");
        assert_eq!(
            own_description("Other (MCP server x)", "gh"),
            "Other (MCP server x)"
        );
    }
}
