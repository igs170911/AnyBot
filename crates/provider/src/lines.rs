//! Cutting a byte stream into the `data:` payloads of server-sent events.

/// Splits bytes into `data:` payloads, however the network cut them.
#[derive(Debug, Default)]
pub struct Lines {
    buf: Vec<u8>,
}

impl Lines {
    /// Add bytes; returns the payload of every complete `data:` line.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<String> {
        self.buf.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(end) = self.buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=end).collect();
            let text = String::from_utf8_lossy(&line);
            let text = text.trim_end_matches(['\n', '\r']);
            if let Some(rest) = text.strip_prefix("data:") {
                out.push(rest.strip_prefix(' ').unwrap_or(rest).to_owned());
            }
        }
        out
    }
}
