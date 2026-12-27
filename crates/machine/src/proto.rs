//! The messages between the host and a hand: one JSON object per WebSocket text frame.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Caps;

/// The `kind` of a [`Msg::Stream`] that carries the output so far of a command.
pub const PROGRESS: &str = "progress";

/// The `kind` of a [`Msg::Stream`] that forwards a background job event (`job.started` or `job.ended`) from a hand to the host.
pub const JOB_EVENT: &str = "job";

/// The `id` of the [`Msg::Stream`] frames of a tab being watched (followed by a colon and the conversation).
pub const LIVE_STREAM: &str = "live";
/// The first byte of a binary frame that carries one H.264 access unit of the screen's video.
pub const VIDEO: u8 = 1;
/// The `kind` of the frames of a tab being watched (`id` is [`LIVE_STREAM`], a colon and the conversation);
/// `data` is the JSON text of one event of the tab, `{"event": "state" | "frame", "body": …}`.
pub const LIVE_BROWSER: &str = "browser";

/// The first byte of a binary frame that says why the hand cannot send its screen's video (the rest is the reason as text).
pub const VIDEO_ERROR: u8 = 2;

/// A binary frame telling the host why the video cannot be sent.
pub fn video_error_frame(why: &str) -> Vec<u8> {
    let mut out = vec![VIDEO_ERROR];
    out.extend_from_slice(why.as_bytes());
    out
}

/// The reason in a [`video_error_frame`]; `None` for any other frame.
pub fn parse_video_error(frame: &[u8]) -> Option<String> {
    match frame {
        [VIDEO_ERROR, why @ ..] => Some(String::from_utf8_lossy(why).into_owned()),
        _ => None,
    }
}

/// A binary video frame: [`VIDEO`], whether it is a key picture, then the access unit (Annex B).
pub fn video_frame(key: bool, unit: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(unit.len() + 2);
    out.push(VIDEO);
    out.push(u8::from(key));
    out.extend_from_slice(unit);
    out
}

/// What a binary frame carries: whether it is a key picture and the access unit; `None` for anything else.
pub fn parse_video(frame: &[u8]) -> Option<(bool, &[u8])> {
    match frame {
        [VIDEO, key, unit @ ..] if !unit.is_empty() => Some((*key == 1, unit)),
        _ => None,
    }
}

/// The first byte of a binary frame that carries one piece of the program of an update (FR-set-27).
pub const UPDATE_BYTES: u8 = 3;

/// A binary frame with one piece of an update's program.
pub fn update_frame(piece: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(piece.len() + 1);
    out.push(UPDATE_BYTES);
    out.extend_from_slice(piece);
    out
}

/// The piece of an update's program in a binary frame; `None` for any other frame.
pub fn parse_update_piece(frame: &[u8]) -> Option<&[u8]> {
    match frame {
        [UPDATE_BYTES, piece @ ..] => Some(piece),
        _ => None,
    }
}

/// A result longer than this many characters is sent in pieces.
pub const CHUNK_CHARS: usize = 200_000;
/// A file goes over in pieces of this many bytes (before base64).
pub const BLOB_BYTES: usize = 192 * 1024;

/// Every message either side sends; the `t` field says which.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Msg {
    /// Hand to host: first message of a new machine, with the code from the host's page.
    Pair {
        code: String,
        name: String,
        caps: Caps,
    },
    /// Hand to host: first message of a machine that paired before.
    Hello { key: String, caps: Caps },
    /// Host to hand: the code was good; keep the key and the root certificate.
    Paired {
        machine_id: i64,
        key: String,
        root_pem: String,
        host_name: String,
    },
    /// Host to hand: the code was not taken (`closed` or `wrong`).
    PairFailed { reason: String },
    /// Host to hand: connected; permits of this session are signed with `session_key`.
    Ready {
        machine_id: i64,
        name: String,
        session_key: String,
    },
    /// Host to hand: not let in (`unknown_key` or `update`).
    Rejected {
        reason: String,
        host_version: String,
    },
    /// Host to hand, instead of [`Msg::Ready`]: update yourself to the host's version (FR-set-27).
    /// `list` and `sig` are the signed release list as published; the program
    /// (`size` bytes) follows in binary frames (see [`update_frame`]).
    Update {
        list: String,
        sig: String,
        size: u64,
    },
    /// Hand to host: the update is in place; the hand starts again as `version`.
    Updated { version: String },
    /// Hand to host: the update was not taken, and why.
    UpdateFailed { why: String },
    /// Host to hand: this machine was removed; forget the key.
    Removed,
    /// Both ways, every 10 seconds.
    Beat,
    /// Host to hand: run a tool; `permit` is what the gate allowed, signed for this session.
    Call {
        id: String,
        tool: String,
        args: Value,
        permit: String,
        bot_id: i64,
        thread_id: i64,
        turn_id: i64,
        step: u32,
        call_id: String,
        /// Paths the command may not read, as the rules wrote them (the hand fills in its own `~`).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        deny_read: Vec<String>,
        /// Paths the command may not write.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        deny_write: Vec<String>,
        /// The model the result goes to takes pictures (#697); a host that does not say counts as no.
        #[serde(default)]
        sees: bool,
    },
    /// Host to hand: check again whether the screen tool can be used (getting it ready first), and answer with [`Msg::Rechecked`].
    Recheck { id: String },
    /// Hand to host: what the hand can do now, after a [`Msg::Recheck`].
    Rechecked { id: String, caps: Caps },
    /// Host to hand: start (`on`) or stop sending the video of the screen as binary frames
    /// (see [`video_frame`]); with a `thread`, the picture of that conversation's tab as [`Msg::Stream`]
    /// frames instead (`kind` [`LIVE_BROWSER`]). Every `on` starts again from a key picture.
    Watch {
        on: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        thread: Option<i64>,
    },
    /// Host to hand: the person's click, wheel turn or key on the screen (or, with a `thread`, on that
    /// conversation's tab), as the web page sent it.
    Input {
        input: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        thread: Option<i64>,
    },
    /// Host to hand: stop the call.
    Cancel { id: String },
    /// Host to hand: the Bots that exist; the browser profiles of any other Bot are deleted (a deleted
    /// Bot takes its logins on the hands with it). Sent when a Bot is deleted and at every connection.
    Bots { alive: Vec<i64> },
    /// Host to hand: this turn is over; the tools put away what they left open for it (the pages the Bot opened).
    /// A hand of before this message passes over it.
    TurnEnded {
        bot_id: i64,
        thread_id: i64,
        turn_id: i64,
    },
    /// Hand to host: a question about call `id` that only the host can answer (the `ask` module).
    Ask {
        id: String,
        req: u64,
        what: String,
        body: Value,
    },
    /// Host to hand: the answer to the question `req`.
    Answer { req: u64, body: Value },
    /// Host to hand: the background command events up to `seq` of the hand's log are in the host's log (`JOB_EVENT`);
    /// the hand does not send them again.
    JobSeen { seq: u64 },
    /// Hand to host: a call ended; its text follows in `chunks` pieces.
    Done {
        id: String,
        is_error: bool,
        detail: Option<Value>,
        chunks: u32,
    },
    /// Hand to host: one piece of a result text.
    Chunk { id: String, seq: u32, text: String },
    /// Hand to host: one piece of a file (`send_file`), base64.
    Blob {
        id: String,
        seq: u32,
        data: String,
        last: bool,
    },
    /// Hand to host: a live stream of call `id`: the output so far of a running
    /// command (`progress`), later the headless browser's picture and the screen.
    Stream {
        id: String,
        kind: String,
        data: String,
    },
}

impl Msg {
    /// The frame text.
    pub fn to_text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Read a frame; `None` for what is not a message.
    pub fn parse(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }
}

/// `text` in pieces of at most [`CHUNK_CHARS`] characters, none when it is empty.
pub fn split(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut piece = String::new();
    let mut n = 0;
    for ch in text.chars() {
        piece.push(ch);
        n += 1;
        if n == CHUNK_CHARS {
            out.push(std::mem::take(&mut piece));
            n = 0;
        }
    }
    if !piece.is_empty() {
        out.push(piece);
    }
    out
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_message_round_trips_and_garbage_is_not_one() {
        let m = Msg::Call {
            id: "1".into(),
            tool: "shell".into(),
            args: json!({"command": "true"}),
            permit: "p".into(),
            bot_id: 2,
            thread_id: 3,
            turn_id: 4,
            step: 5,
            call_id: "c".into(),
            deny_read: vec!["a".into()],
            deny_write: Vec::new(),
            sees: true,
        };
        assert_eq!(Msg::parse(&m.to_text()), Some(m));
        assert_eq!(Msg::parse("not json"), None);
        assert_eq!(Msg::parse("{\"t\":\"nope\"}"), None);
        assert_eq!(Msg::parse(&Msg::Beat.to_text()), Some(Msg::Beat));
    }

    #[test]
    fn a_video_error_frame_carries_the_reason_and_is_not_a_video_frame() {
        let f = video_error_frame("no encoder");
        assert_eq!(parse_video_error(&f).as_deref(), Some("no encoder"));
        assert_eq!(parse_video(&f), None);
        assert_eq!(parse_video_error(&video_frame(true, &[1])), None);
    }

    #[test]
    fn a_video_frame_carries_its_key_flag_and_the_unit() {
        let f = video_frame(true, &[0, 0, 0, 1, 0x65]);
        assert_eq!(parse_video(&f), Some((true, &[0, 0, 0, 1, 0x65][..])));
        assert_eq!(
            parse_video(&video_frame(false, &[9])),
            Some((false, &[9][..]))
        );
        assert_eq!(parse_video(&[VIDEO, 1]), None);
        assert_eq!(parse_video(&[7, 1, 2]), None);
        assert_eq!(parse_video(&[]), None);
    }

    #[test]
    fn watching_and_input_messages_round_trip() {
        for m in [
            Msg::Watch {
                on: true,
                thread: None,
            },
            Msg::Watch {
                on: false,
                thread: Some(7),
            },
            Msg::Input {
                input: json!({"type": "click", "x": 1, "y": 2, "w": 3, "h": 4}),
                thread: Some(7),
            },
            Msg::Stream {
                id: format!("{LIVE_STREAM}:7"),
                kind: LIVE_BROWSER.into(),
                data: "{}".into(),
            },
            Msg::Stream {
                id: LIVE_STREAM.into(),
                kind: PROGRESS.into(),
                data: "{}".into(),
            },
        ] {
            assert_eq!(Msg::parse(&m.to_text()), Some(m));
        }
    }

    // big results go in pieces
    #[test]
    fn a_long_text_is_split_and_joins_back() {
        let text: String = "字".repeat(CHUNK_CHARS * 2 + 5);
        let parts = split(&text);
        assert_eq!(parts.len(), 3);
        assert!(parts.iter().all(|p| p.chars().count() <= CHUNK_CHARS));
        assert_eq!(parts.concat(), text);
        assert!(split("").is_empty());
    }
}
