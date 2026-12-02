//! Every kind of event the system writes, in one place: its body fields and
//! format version (NFR-act-7). The store refuses (in debug builds) an event
//! whose kind or body is not listed here, and the web's types are generated
//! from this list (`events_ts`).

mod kinds;
#[cfg(test)]
mod tests;
mod ts;

use serde_json::Value;

pub use kinds::EVENTS;
pub use ts::events_ts;

/// JSON type of a body field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ty {
    /// A string.
    Str,
    /// An integer.
    Int,
    /// Any number.
    Num,
    /// `true` or `false`.
    Bool,
    /// An array of strings.
    Strs,
    /// An object whose shape is not listed here.
    Obj,
    /// An array whose items are not listed here.
    Arr,
    /// Anything.
    Any,
    /// Checked as anything; the web sees this TypeScript type.
    Ts(&'static str),
}

/// Whether a field must be there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// Always there, never `null`.
    Always,
    /// Always there, may be `null`.
    Nullable,
    /// May be missing or `null`.
    Optional,
}

/// One field of an event's body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field {
    /// Key in the body object.
    pub name: &'static str,
    /// Its JSON type.
    pub ty: Ty,
    /// Whether it must be there.
    pub need: Need,
}

/// A required field.
pub(crate) const fn f(name: &'static str, ty: Ty) -> Field {
    Field {
        name,
        ty,
        need: Need::Always,
    }
}

/// A field that is always there but may be `null`.
pub(crate) const fn null(name: &'static str, ty: Ty) -> Field {
    Field {
        name,
        ty,
        need: Need::Nullable,
    }
}

/// A field that may be missing.
pub(crate) const fn opt(name: &'static str, ty: Ty) -> Field {
    Field {
        name,
        ty,
        need: Need::Optional,
    }
}

/// The format of one kind of event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventDef {
    /// The `kind` column, e.g. `tool.call`.
    pub kind: &'static str,
    /// Format version written into the `v` column; raise it when the body
    /// changes in a way old readers would get wrong.
    pub version: u32,
    /// What the event says, one line.
    pub doc: &'static str,
    /// The fields of its JSON body.
    pub fields: &'static [Field],
}

/// The format of `kind`, if it is one the system writes.
pub fn event_def(kind: &str) -> Option<&'static EventDef> {
    EVENTS.iter().find(|d| d.kind == kind)
}

/// Why an event does not match its registered format.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EventError {
    /// The kind is not in [`EVENTS`].
    #[error("event kind `{0}` is not registered in anybot_core::EVENTS")]
    Unknown(String),
    /// The body is not a JSON object.
    #[error("event `{0}`: body is not a JSON object")]
    NotObject(String),
    /// The body has a key the format does not list.
    #[error("event `{0}`: body field `{1}` is not registered")]
    Extra(String, String),
    /// A field has the wrong JSON type.
    #[error("event `{0}`: body field `{1}` should be {2:?}")]
    Type(String, String, Ty),
}

fn fits(ty: Ty, v: &Value) -> bool {
    match ty {
        Ty::Str => v.is_string(),
        Ty::Int => v.is_i64() || v.is_u64(),
        Ty::Num => v.is_number(),
        Ty::Bool => v.is_boolean(),
        Ty::Strs => v.as_array().is_some_and(|a| a.iter().all(Value::is_string)),
        Ty::Obj => v.is_object(),
        Ty::Arr => v.is_array(),
        Ty::Any | Ty::Ts(_) => true,
    }
}

/// Check an event about to be written against its registered format: the
/// kind is listed, every body field is listed and has its type. A missing
/// field is not refused (test fixtures write partial bodies); [`Need`] is
/// what readers and the web's types may rely on.
pub fn check_event(kind: &str, body: &str) -> Result<&'static EventDef, EventError> {
    let def = event_def(kind).ok_or_else(|| EventError::Unknown(kind.to_owned()))?;
    let value: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    check_against(def, &value)?;
    Ok(def)
}

/// Check a parsed body against a format.
fn check_against(def: &EventDef, value: &Value) -> Result<(), EventError> {
    let kind = def.kind;
    let obj = value
        .as_object()
        .ok_or_else(|| EventError::NotObject(kind.to_owned()))?;
    for (key, v) in obj {
        let Some(field) = def.fields.iter().find(|f| f.name == key) else {
            return Err(EventError::Extra(kind.to_owned(), key.clone()));
        };
        if !(fits(field.ty, v) || v.is_null() && field.need != Need::Always) {
            return Err(EventError::Type(kind.to_owned(), key.clone(), field.ty));
        }
    }
    Ok(())
}
