//! Reads the finished elements of one array member out of a JSON object that arrives in pieces.

use serde_json::{Deserializer, Map, Value};

/// What follows the first element of the array.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Follow {
    /// Not written yet (or no element yet).
    Unknown,
    /// A `,`: there is at least one more element coming.
    Comma,
    /// A `]`: the array ends after the first element.
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Before the opening `{`.
    Open,
    /// Between the members before the field: wants a key or `}`.
    Key,
    /// After a key other than the field: wants `:` then a value.
    Colon,
    /// After the field's key: wants `:` then `[`.
    FieldColon,
    /// After the field's `:`: wants `[`.
    Bracket,
    /// Wants the value of a member before the field.
    Value,
    /// After a member's value: wants `,` or `}`.
    Next,
    /// Just inside the array.
    First,
    /// After a `,` inside the array.
    Element,
    /// After an element: wants `,` or `]`.
    AfterElement,
    /// After the `]`: wants `,` or `}`.
    Tail,
    /// Nothing more to read (done or failed).
    Done,
}

/// Collects the elements of the array member `field` of a JSON object as its text arrives, and gives each one as soon as it is complete.
///
/// Only objects are taken as elements; anything else (or text that is not JSON) closes the scan for good (`failed`).
#[derive(Debug, Clone)]
pub struct ItemScan {
    field: String,
    buf: Vec<u8>,
    at: usize,
    state: State,
    key: String,
    head: Map<String, Value>,
    emitted: usize,
    follow: Follow,
    more: Option<bool>,
    failed: bool,
}

/// One step of reading.
enum Step {
    /// Went on; read again.
    Go,
    /// Needs more text.
    Wait,
    /// A finished element.
    Item(Value),
}

impl ItemScan {
    /// A scan for the array member called `field`.
    pub fn new(field: &str) -> Self {
        Self {
            field: field.to_owned(),
            buf: Vec::new(),
            at: 0,
            state: State::Open,
            key: String::new(),
            head: Map::new(),
            emitted: 0,
            follow: Follow::Unknown,
            more: None,
            failed: false,
        }
    }

    /// Take the next piece of the text; the elements that became complete with it.
    pub fn push(&mut self, piece: &str) -> Vec<Value> {
        self.push_bytes(piece.as_bytes())
    }

    /// Like [`ItemScan::push`] for bytes (a piece may end inside a character).
    pub fn push_bytes(&mut self, piece: &[u8]) -> Vec<Value> {
        let mut out = Vec::new();
        if self.state == State::Done {
            return out;
        }
        self.buf.extend_from_slice(piece);
        loop {
            match self.step() {
                Ok(Step::Go) => {}
                Ok(Step::Wait) => break,
                Ok(Step::Item(v)) => out.push(v),
                Err(()) => {
                    self.fail();
                    break;
                }
            }
        }
        out
    }

    /// The members written before the array, as far as they are complete.
    pub fn head(&self) -> &Map<String, Value> {
        &self.head
    }

    /// Whether the text was not what the scan reads (it gives nothing more).
    pub fn failed(&self) -> bool {
        self.failed
    }

    /// Whether the array has been read to its end.
    pub fn closed(&self) -> bool {
        matches!(self.state, State::Tail | State::Done) && !self.failed
    }

    /// What follows the first element, once it is written.
    pub fn after_first(&self) -> Follow {
        self.follow
    }

    /// Whether more members follow the array (`None` until it is known).
    pub fn more_members(&self) -> Option<bool> {
        self.more
    }

    fn fail(&mut self) {
        self.failed = true;
        self.state = State::Done;
    }

    fn rest(&self) -> &[u8] {
        &self.buf[self.at..]
    }

    /// The next byte that is not white space (moving past the white space).
    fn next_byte(&mut self) -> Option<u8> {
        while let Some(&b) = self.buf.get(self.at) {
            if matches!(b, b' ' | b'\t' | b'\n' | b'\r') {
                self.at += 1;
            } else {
                return Some(b);
            }
        }
        None
    }

    fn step(&mut self) -> Result<Step, ()> {
        let Some(b) = self.next_byte() else {
            return Ok(Step::Wait);
        };
        match self.state {
            State::Open => self.expect(b, b'{', State::Key),
            State::Key => self.key_or_end(b),
            State::Colon => self.expect(b, b':', State::Value),
            State::FieldColon => self.expect(b, b':', State::Bracket),
            State::Bracket => self.expect(b, b'[', State::First),
            State::Value => self.member_value(),
            State::Next => self.comma_or_end(b),
            State::First => self.first(b),
            State::Element => self.element(b),
            State::AfterElement => self.after_element(b),
            State::Tail => self.tail(b),
            State::Done => Ok(Step::Wait),
        }
    }

    /// Takes `b` when it is `want`, then goes on in `next`.
    fn expect(&mut self, b: u8, want: u8, next: State) -> Result<Step, ()> {
        if b != want {
            return Err(());
        }
        self.at += 1;
        self.state = next;
        Ok(Step::Go)
    }

    fn key_or_end(&mut self, b: u8) -> Result<Step, ()> {
        if b != b'"' {
            return Err(());
        }
        let Some((key, used)) = read_value::<String>(self.rest())? else {
            return Ok(Step::Wait);
        };
        self.at += used;
        self.state = if key == self.field {
            State::FieldColon
        } else {
            State::Colon
        };
        self.key = key;
        Ok(Step::Go)
    }

    fn member_value(&mut self) -> Result<Step, ()> {
        let Some((value, used)) = read_value::<Value>(self.rest())? else {
            return Ok(Step::Wait);
        };
        // a number at the end of the text may still be growing
        let end = self.at + used;
        if end >= self.buf.len() {
            return Ok(Step::Wait);
        }
        self.at = end;
        let key = std::mem::take(&mut self.key);
        self.head.insert(key, value);
        self.state = State::Next;
        Ok(Step::Go)
    }

    fn comma_or_end(&mut self, b: u8) -> Result<Step, ()> {
        match b {
            b',' => {
                self.at += 1;
                self.state = State::Key;
                Ok(Step::Go)
            }
            // the object ended without the field
            _ => Err(()),
        }
    }

    fn first(&mut self, b: u8) -> Result<Step, ()> {
        match b {
            b']' => self.close_array(),
            b'{' => self.read_element(),
            _ => Err(()),
        }
    }

    fn element(&mut self, b: u8) -> Result<Step, ()> {
        if b == b'{' {
            self.read_element()
        } else {
            Err(())
        }
    }

    fn after_element(&mut self, b: u8) -> Result<Step, ()> {
        if self.emitted == 1 && self.follow == Follow::Unknown && matches!(b, b',' | b']') {
            self.follow = if b == b',' {
                Follow::Comma
            } else {
                Follow::Close
            };
        }
        match b {
            b',' => {
                self.at += 1;
                self.state = State::Element;
                Ok(Step::Go)
            }
            b']' => self.close_array(),
            _ => Err(()),
        }
    }

    fn close_array(&mut self) -> Result<Step, ()> {
        self.at += 1;
        self.state = State::Tail;
        Ok(Step::Go)
    }

    fn tail(&mut self, b: u8) -> Result<Step, ()> {
        match b {
            b',' => self.more = Some(true),
            b'}' => self.more = Some(false),
            _ => return Err(()),
        }
        self.state = State::Done;
        Ok(Step::Wait)
    }

    fn read_element(&mut self) -> Result<Step, ()> {
        let Some((value, used)) = read_value::<Value>(self.rest())? else {
            return Ok(Step::Wait);
        };
        self.at += used;
        self.emitted += 1;
        self.state = State::AfterElement;
        Ok(Step::Item(value))
    }
}

/// One JSON value at the start of `bytes` and how many bytes it took; `None` when the text ends inside it, an error when it cannot be JSON.
fn read_value<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<Option<(T, usize)>, ()> {
    let mut stream = Deserializer::from_slice(bytes).into_iter::<T>();
    match stream.next() {
        Some(Ok(v)) => Ok(Some((v, stream.byte_offset()))),
        Some(Err(e)) if e.is_eof() => Ok(None),
        _ => Err(()),
    }
}
