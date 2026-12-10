//! The context the screens of MCP Apps left for the model: only the newest of each app since the person's last
//! message goes with the next one, so earlier messages never change and the prompt stays cacheable.

use std::collections::BTreeMap;

use anybot_provider::Part;
use anybot_store::Event;
use serde_json::Value;

/// Contexts left since the last message of the person, newest per app (server and tool).
#[derive(Default)]
pub(super) struct Screens(BTreeMap<(i64, String), (String, String)>);

impl Screens {
    /// Keep an `mcp.app_context` event; a newer one of the same app replaces it.
    pub(super) fn note(&mut self, e: &Event) {
        let Ok(v) = serde_json::from_str::<Value>(&e.data.body) else {
            return;
        };
        let (Some(id), Some(tool)) = (v["server_id"].as_i64(), v["tool"].as_str()) else {
            return;
        };
        let server = v["server"].as_str().unwrap_or_default().to_owned();
        let text = v["text"].as_str().unwrap_or_default().to_owned();
        self.0.insert((id, tool.to_owned()), (server, text));
    }

    /// The parts that go with the person's message now; the rest wait for the next screen update.
    pub(super) fn take(&mut self) -> Vec<Part> {
        std::mem::take(&mut self.0)
            .into_iter()
            .filter(|(_, (_, text))| !text.trim().is_empty())
            .map(|((_, tool), (server, text))| {
                Part::Text(crate::words::app_context(&server, &tool, &text))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use anybot_store::NewEvent;
    use serde_json::json;

    use super::*;

    fn ev(server_id: i64, tool: &str, text: &str) -> Event {
        let body = json!({"server_id": server_id, "server": "fake", "tool": tool, "text": text});
        Event {
            seq: 1,
            at_ms: 0,
            data: NewEvent::new("mcp.app_context", "user", body.to_string()),
        }
    }

    #[test]
    fn only_the_newest_context_of_each_app_goes_and_then_it_is_gone() {
        let mut s = Screens::default();
        s.note(&ev(1, "show", "count 1"));
        s.note(&ev(1, "show", "count 2"));
        s.note(&ev(2, "map", ""));
        s.note(&Event {
            seq: 2,
            at_ms: 0,
            data: NewEvent::new("mcp.app_context", "user", "not json"),
        });
        let parts = s.take();
        assert_eq!(parts.len(), 1);
        let Part::Text(t) = &parts[0] else {
            unreachable!("a text part")
        };
        assert!(t.contains("count 2") && !t.contains("count 1") && t.contains("show"));
        assert!(s.take().is_empty());
    }
}
