//! The pictures a tool took (a screenshot of the screen or of a page) go to the model with the
//! result, as the old AnyBot did (#555): the model sees what it is working on instead of only a
//! list of elements. Only the newest few stay; older ones become a line, so a long piece of work
//! does not fill the context with pictures.

use anybot_provider::{Message, Part};
use anybot_store::{Db, Event};
use serde_json::Value;

use super::attach::Files;
use crate::error::Result;

/// How many of the newest pictures the model is given after a batch prune.
pub(crate) const KEEP: usize = 3;
/// High-water mark that triggers batch pruning (keeps prefix cache stable between prunes).
pub(crate) const PRUNE_AT: usize = KEEP + 3;

/// The name of a picture part that came from a tool (so only those are ever dropped).
const PREFIX: &str = "shot:";

/// Whether a picture part (by its name) is one a tool took.
pub(crate) fn is_from_tool(name: &str) -> bool {
    name.starts_with(PREFIX)
}

/// Ends the name of a tool picture that the words with it do not cover (few or no elements, or a zoom): a model that
/// cannot see is given a description of it by one that can (#586). Every other tool picture is left out.
const READ: &str = "#read";

/// Whether a tool picture (by its name) is one a description should stand in for.
pub(crate) fn needs_reading(name: &str) -> bool {
    name.ends_with(READ)
}

/// Fewest numbered elements a result must list for its words to stand in for the picture.
const ENOUGH_ELEMENTS: usize = 3;

/// How many lines of `text` begin with an element number like `[12]`.
fn numbered_lines(text: &str) -> usize {
    text.lines()
        .filter(|l| {
            l.trim_start().strip_prefix('[').is_some_and(|r| {
                r.split(']')
                    .next()
                    .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
                    && r.contains(']')
            })
        })
        .count()
}

/// Whether the words of a result (`text`) say too little of its picture: a zoom, or a list with few elements. The
/// picture after a step on the screen never is (#697): its words are the step's result, as a model that cannot see
/// has always been told, and describing it would ask another model on every step.
pub(crate) fn words_fall_short(text: &str, detail: &Value) -> bool {
    let name = detail["file"]["name"].as_str().unwrap_or("");
    if name.contains("-act.") {
        return false;
    }
    name.contains("-zoom.") || numbered_lines(text) < ENOUGH_ELEMENTS
}

/// The line that stands in for a picture that is no longer given.
pub(crate) const DROPPED: &str = "[這一步的截圖已省略：只留最新的幾張]";

/// The id of the picture file a tool result carries, if it carries one.
pub(crate) fn picture_id(detail: &Value) -> Option<&str> {
    // a tool with a screen (MCP Apps) keeps the picture of its result beside the screen's own detail
    let detail = match detail.get("kind").and_then(Value::as_str) {
        Some("mcp_app") => detail.get("picture")?,
        _ => detail,
    };
    let file = detail.get("file")?;
    let image = file
        .get("mime")
        .and_then(Value::as_str)
        .is_some_and(|m| m.starts_with("image/"));
    (detail.get("kind").and_then(Value::as_str) == Some("file") && image)
        .then(|| file.get("id").and_then(Value::as_str))
        .flatten()
}

fn detail_of(e: &Event) -> Option<Value> {
    let body: Value = serde_json::from_str(&e.data.body).ok()?;
    body.get("detail").cloned()
}

/// The key of a result's picture among the loaded files: by the result's place in the log, so
/// the same picture file shown twice is only given where it is among the newest.
pub(crate) fn key(seq: u64) -> String {
    format!("shot@{seq}")
}

/// The newest `KEEP` tool results of `events` that carry a picture: (key, picture file id).
pub(crate) fn newest(events: &[Event]) -> Vec<(String, String)> {
    events
        .iter()
        .rev()
        .filter(|e| e.data.kind == "tool.finished")
        .filter_map(|e| {
            let d = detail_of(e)?;
            Some((key(e.seq), picture_id(&d)?.to_owned()))
        })
        .take(KEEP)
        .collect()
}

/// The bytes and type of a picture file a tool stored.
pub(crate) async fn read(db: &Db, id: &str) -> Result<Option<(Vec<u8>, String)>> {
    let Some(row) = db.get_file(id).await? else {
        return Ok(None);
    };
    let path = db.file_path(&row);
    Ok(tokio::fs::read(path).await.ok().map(|b| (b, row.mime)))
}

/// Add the newest pictures of `events` to `files` (by their file id).
pub(crate) async fn load(db: &Db, events: &[Event], files: &mut Files) -> Result<()> {
    for (key, id) in newest(events) {
        if let Some((bytes, _)) = read(db, &id).await? {
            files.insert(key, bytes);
        }
    }
    Ok(())
}

/// The picture part for the `detail` of the result at `seq`: the picture when its bytes are in
/// `files`, a line saying it was left out when not, nothing when the result has no picture.
pub(crate) fn part_for(seq: u64, detail: &Value, text: &str, files: &Files) -> Option<Part> {
    let id = picture_id(detail)?;
    let mime = detail["file"]["mime"].as_str().unwrap_or("image/png");
    Some(match files.get(&key(seq)) {
        Some(bytes) => picture(id, mime, bytes.clone(), words_fall_short(text, detail)),
        None => Part::Text(DROPPED.to_owned()),
    })
}

/// A picture part from a tool.
pub(crate) fn picture(id: &str, mime: &str, data: Vec<u8>, read: bool) -> Part {
    let tail = if read { READ } else { "" };
    Part::Image {
        name: format!("{PREFIX}{id}{tail}"),
        mime: mime.to_owned(),
        data,
    }
}

/// Keep tool pictures in batches to preserve the prompt prefix cache: nothing is rewritten until
/// at least [`PRUNE_AT`] tool pictures accumulate, then older ones are dropped down to [`KEEP`].
/// Pictures the person sent stay.
pub(crate) fn prune(messages: &mut [Message]) {
    let total = messages
        .iter()
        .flat_map(|m| &m.content)
        .filter(|p| matches!(p, Part::Image { name, .. } if name.starts_with(PREFIX)))
        .count();
    if total < PRUNE_AT {
        return;
    }
    let mut seen = 0;
    for m in messages.iter_mut().rev() {
        for p in m.content.iter_mut().rev() {
            if let Part::Image { name, .. } = p
                && name.starts_with(PREFIX)
            {
                seen += 1;
                if seen > KEEP {
                    *p = Part::Text(DROPPED.to_owned());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anybot_provider::Role;
    use anybot_store::NewEvent;
    use serde_json::json;

    fn shot(id: &str) -> Value {
        json!({"kind": "file", "file": {"id": id, "mime": "image/jpeg", "name": "screen.jpg"}})
    }

    fn finished(seq: u64, detail: &Value) -> Event {
        let body = json!({"id": format!("c{seq}"), "detail": detail});
        Event {
            seq,
            at_ms: 0,
            data: NewEvent::new("tool.finished", "bot", body.to_string()),
        }
    }

    // FR-scr-1
    #[test]
    fn only_a_picture_file_counts_and_the_newest_three_are_picked() {
        assert_eq!(picture_id(&shot("a")), Some("a"));
        let text = json!({"kind": "file", "file": {"id": "t", "mime": "text/plain"}});
        assert_eq!(picture_id(&text), None);
        assert_eq!(picture_id(&json!({"raw": 1})), None);
        // the picture of a result shown on an MCP App's screen still reaches the model
        let app = json!({"kind": "mcp_app", "picture": shot("p")});
        assert_eq!(picture_id(&app), Some("p"));
        assert_eq!(picture_id(&json!({"kind": "mcp_app"})), None);
        let events: Vec<Event> = ["a", "b", "c", "d"]
            .iter()
            .enumerate()
            .map(|(i, id)| finished(i as u64, &shot(id)))
            .chain([finished(9, &text)])
            .collect();
        let ids: Vec<String> = newest(&events).into_iter().map(|(_, id)| id).collect();
        assert_eq!(ids, ["d", "c", "b"]);
        assert_eq!(newest(&events)[0].0, key(3));
    }

    // FR-scr-1
    #[test]
    fn a_picture_not_loaded_becomes_a_line_and_one_loaded_goes_as_it_is() {
        let mut files = Files::new();
        files.insert(key(7), vec![1, 2]);
        assert!(
            matches!(part_for(7, &shot("a"), "", &files), Some(Part::Image { ref data, .. }) if data == &[1, 2])
        );
        assert!(
            matches!(part_for(6, &shot("a"), "", &files), Some(Part::Text(ref t)) if t == DROPPED)
        );
        assert!(part_for(7, &json!({"raw": 1}), "", &files).is_none());
    }

    #[test]
    fn a_zoom_or_a_thin_list_falls_short_and_a_full_list_does_not() {
        let full = "[1] button\n[2] field\n[3] link";
        assert!(!words_fall_short(full, &shot("a")));
        assert!(words_fall_short("[1] button\nsome words", &shot("a")));
        assert!(words_fall_short("", &shot("a")));
        let zoom = json!({"kind": "file", "file": {"id": "z", "mime": "image/png", "name": "screen-c1-zoom.jpg"}});
        assert!(words_fall_short(full, &zoom));
        // the picture after a step is never described for a model that cannot see it (#697)
        let act = json!({"kind": "file", "file": {"id": "a", "mime": "image/jpeg", "name": "screen-c1-act.jpg"}});
        assert!(!words_fall_short("", &act));
        assert!(needs_reading(&format!("shot:a{READ}")));
        assert!(!needs_reading("shot:a"));
    }

    // FR-scr-1
    #[test]
    fn older_tool_pictures_are_dropped_in_batches_and_the_persons_stay() {
        let person = Part::Image {
            name: "photo.png".into(),
            mime: "image/png".into(),
            data: vec![0],
        };
        let mut messages: Vec<Message> = (0..PRUNE_AT)
            .map(|i| Message {
                role: Role::User,
                content: vec![picture(&i.to_string(), "image/png", vec![0], false)],
            })
            .collect();
        messages[0].content.push(person);
        // below the high-water mark, nothing in the prefix is rewritten (protects prompt cache)
        let mut few = messages[..PRUNE_AT - 1].to_vec();
        prune(&mut few);
        assert!(
            few.iter()
                .all(|m| matches!(m.content[0], Part::Image { .. }))
        );

        // once PRUNE_AT is reached, older tool shots collapse down to KEEP while person's image stays
        prune(&mut messages);
        let kept: Vec<bool> = messages
            .iter()
            .map(|m| matches!(m.content[0], Part::Image { .. }))
            .collect();
        let expected: Vec<bool> = (0..PRUNE_AT).map(|i| i >= PRUNE_AT - KEEP).collect();
        assert_eq!(kept, expected);
        assert!(matches!(&messages[0].content[1], Part::Image { name, .. } if name == "photo.png"));
    }
}
