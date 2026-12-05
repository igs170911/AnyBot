//! The pictures a tool took (a screenshot of the screen or of a page) go to the model with the
//! result, as the old AnyBot did (#555): the model sees what it is working on instead of only a
//! list of elements. Only the newest few stay; older ones become a line, so a long piece of work
//! does not fill the context with pictures.

use anybot_provider::{Message, Part};
use anybot_store::{Db, Event};
use serde_json::Value;

use super::attach::Files;
use crate::error::Result;

/// How many of the newest pictures the model is given.
pub(crate) const KEEP: usize = 3;

/// The name of a picture part that came from a tool (so only those are ever dropped).
const PREFIX: &str = "shot:";

/// Whether a picture part (by its name) is one a tool took.
pub(crate) fn is_from_tool(name: &str) -> bool {
    name.starts_with(PREFIX)
}

/// The line that stands in for a picture that is no longer given.
pub(crate) const DROPPED: &str = "[這一步的截圖已省略：只留最新的幾張]";

/// The id of the picture file a tool result carries, if it carries one.
pub(crate) fn picture_id(detail: &Value) -> Option<&str> {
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
pub(crate) fn part_for(seq: u64, detail: &Value, files: &Files) -> Option<Part> {
    let id = picture_id(detail)?;
    let mime = detail["file"]["mime"].as_str().unwrap_or("image/png");
    Some(match files.get(&key(seq)) {
        Some(bytes) => picture(id, mime, bytes.clone()),
        None => Part::Text(DROPPED.to_owned()),
    })
}

/// A picture part from a tool.
pub(crate) fn picture(id: &str, mime: &str, data: Vec<u8>) -> Part {
    Part::Image {
        name: format!("{PREFIX}{id}"),
        mime: mime.to_owned(),
        data,
    }
}

/// Keep only the newest `KEEP` tool pictures of `messages`; the older ones become a line.
/// Pictures the person sent stay.
pub(crate) fn prune(messages: &mut [Message]) {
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
            matches!(part_for(7, &shot("a"), &files), Some(Part::Image { ref data, .. }) if data == &[1, 2])
        );
        assert!(matches!(part_for(6, &shot("a"), &files), Some(Part::Text(ref t)) if t == DROPPED));
        assert!(part_for(7, &json!({"raw": 1}), &files).is_none());
    }

    // FR-scr-1
    #[test]
    fn older_tool_pictures_are_dropped_and_the_persons_stay() {
        let person = Part::Image {
            name: "photo.png".into(),
            mime: "image/png".into(),
            data: vec![0],
        };
        let mut messages: Vec<Message> = (0..5)
            .map(|i| Message {
                role: Role::User,
                content: vec![picture(&i.to_string(), "image/png", vec![0])],
            })
            .collect();
        messages[0].content.push(person);
        prune(&mut messages);
        let kept: Vec<bool> = messages
            .iter()
            .map(|m| matches!(m.content[0], Part::Image { .. }))
            .collect();
        assert_eq!(kept, [false, false, true, true, true]);
        assert!(matches!(&messages[0].content[1], Part::Image { name, .. } if name == "photo.png"));
    }
}
