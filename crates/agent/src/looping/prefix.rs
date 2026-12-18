//! "Starts with" for the arguments of a call: a call still being written is a beginning of the call it becomes.

use serde_json::Value;

/// Whether `whole` is `part` written further: every member of an object is there and goes on the same way, an array
/// has the same items first, anything else is the same value.
pub(crate) fn starts_with_args(part: &Value, whole: &Value) -> bool {
    match (part, whole) {
        (Value::Object(p), Value::Object(w)) => p
            .iter()
            .all(|(k, v)| w.get(k).is_some_and(|x| starts_with_args(v, x))),
        (Value::Array(p), Value::Array(w)) => {
            p.len() <= w.len() && p.iter().zip(w).all(|(a, b)| a == b)
        }
        (a, b) => a == b,
    }
}

/// Whether either is a beginning of the other (two calls that may be the same one).
pub(crate) fn may_be_same(a: &Value, b: &Value) -> bool {
    starts_with_args(a, b) || starts_with_args(b, a)
}

#[cfg(test)]
mod tests;
