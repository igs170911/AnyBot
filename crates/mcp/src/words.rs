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

/// What the model is told about where the tool comes from.
pub(crate) fn via(description: &str, server: &str) -> String {
    if description.is_empty() {
        format!("A tool of the MCP server {server}.")
    } else {
        format!("{description} (MCP server {server})")
    }
}
