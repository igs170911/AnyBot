//! Output filter: replaces every stored secret value (and its common encodings) with a mask.

use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use serde_json::Value;
use zeroize::Zeroize;

use super::Vault;
use crate::Db;
use crate::error::Result;

/// Values shorter than this are not filtered: a 2-letter "secret" would
/// blank out ordinary words everywhere.
const MIN_LEN: usize = 4;

/// Replaces secret values in text. Built from the current secrets by
/// [`Vault::redactor`]; cheap to share.
#[derive(Clone, Default)]
pub struct Redactor {
    /// `(text to find, mask)`, longest text first so overlapping variants
    /// are masked whole.
    needles: Vec<(String, String)>,
}

impl std::fmt::Debug for Redactor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Redactor")
            .field("needles", &self.needles.len())
            .finish()
    }
}

impl Drop for Redactor {
    /// The values it looked for are wiped from memory (NFR-sec-2).
    fn drop(&mut self) {
        for (needle, _) in &mut self.needles {
            needle.zeroize();
        }
    }
}

pub use super::words::mask;

fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn json_escape(text: &str) -> String {
    let quoted = Value::String(text.to_owned()).to_string();
    quoted
        .get(1..quoted.len().saturating_sub(1))
        .unwrap_or_default()
        .to_owned()
}

/// The raw value and the forms it commonly shows up in: base64 (standard
/// and URL-safe, with or without padding), percent-encoded, JSON-escaped.
fn variants(value: &str) -> Vec<String> {
    let bytes = value.as_bytes();
    let mut all = vec![
        value.to_owned(),
        STANDARD.encode(bytes),
        STANDARD_NO_PAD.encode(bytes),
        URL_SAFE.encode(bytes),
        URL_SAFE_NO_PAD.encode(bytes),
        percent_encode(value),
        json_escape(value),
    ];
    all.retain(|v| v.len() >= MIN_LEN);
    all.sort();
    all.dedup();
    all
}

impl Redactor {
    /// A filter for `(name, value)` pairs.
    pub fn new<'a>(secrets: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut needles = Vec::new();
        for (name, value) in secrets {
            if value.len() < MIN_LEN {
                continue;
            }
            let mask = mask(name);
            needles.extend(variants(value).into_iter().map(|v| (v, mask.clone())));
        }
        needles.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));
        needles.dedup_by(|a, b| a.0 == b.0);
        Self { needles }
    }

    /// True when there is nothing to filter.
    pub fn is_empty(&self) -> bool {
        self.needles.is_empty()
    }

    /// `text` with every secret masked.
    pub fn redact(&self, text: &str) -> String {
        let mut out = text.to_owned();
        for (needle, mask) in &self.needles {
            if out.contains(needle.as_str()) {
                out = out.replace(needle.as_str(), mask);
            }
        }
        out
    }

    /// A copy of `value` with every string inside masked (object keys too).
    pub fn redact_json(&self, value: &Value) -> Value {
        match value {
            Value::String(s) => Value::String(self.redact(s)),
            Value::Array(a) => Value::Array(a.iter().map(|v| self.redact_json(v)).collect()),
            Value::Object(o) => Value::Object(
                o.iter()
                    .map(|(k, v)| (self.redact(k), self.redact_json(v)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
}

impl Vault {
    /// The output filter for every secret stored now. Call it before any
    /// tool output, log line, activity event or API answer leaves for the
    /// model or the browser. Cached until a secret changes.
    pub async fn redactor(&self, db: &Db) -> Result<Arc<Redactor>> {
        if let Some(r) = self.redactor.lock().await.as_ref() {
            return Ok(r.clone());
        }
        let mut rows = self.all_plain(db).await?;
        let built = Arc::new(Redactor::new(
            rows.iter().map(|(n, v)| (n.as_str(), v.as_str())),
        ));
        for (_, value) in &mut rows {
            value.zeroize();
        }
        *self.redactor.lock().await = Some(built.clone());
        Ok(built)
    }

    /// Drop the cached filter; the next [`Vault::redactor`] rebuilds it.
    pub(super) async fn forget_redactor(&self) {
        *self.redactor.lock().await = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-sec-11
    #[test]
    fn masks_raw_and_encoded_forms() {
        let r = Redactor::new([("github", "ghp_Secret+/value=1")]);
        let v = "ghp_Secret+/value=1";
        let line = format!(
            "raw {v} b64 {} url {} json {{\"k\":\"{}\"}}",
            STANDARD.encode(v),
            percent_encode(v),
            json_escape(v),
        );
        let out = r.redact(&line);
        assert!(!out.contains("Secret"), "{out}");
        assert!(
            !out.contains("c2VjcmV0") && !out.contains("Z2hwX1NlY3JldA"),
            "{out}"
        );
        assert_eq!(out.matches("●●●（秘密：github）").count(), 4, "{out}");
    }

    #[test]
    fn substring_and_short_values() {
        let r = Redactor::new([("t", "abc123"), ("tiny", "ab")]);
        assert_eq!(r.redact("x abc123 y ab"), "x ●●●（秘密：t） y ab");
        assert_eq!(r.redact("nothing here"), "nothing here");
        assert!(Redactor::default().is_empty());
    }

    #[test]
    fn json_walk() {
        let r = Redactor::new([("t", "abc123")]);
        let v = serde_json::json!({"a": ["x abc123"], "abc123": 1, "n": 2});
        let out = r.redact_json(&v).to_string();
        assert!(!out.contains("abc123"), "{out}");
    }

    #[test]
    fn fast_enough() {
        // NFR-sec-5: filtering 1 MB takes a few milliseconds (generous bound
        // here, since debug builds and loaded machines are slow).
        let r = Redactor::new([("a", "sk-aaaaaaaaaaaa"), ("b", "sk-bbbbbbbbbbbb")]);
        let text = "lorem ipsum dolor ".repeat(60_000);
        let start = std::time::Instant::now();
        let _ = r.redact(&text);
        assert!(start.elapsed().as_millis() < 500);
    }

    use proptest::prelude::*;

    fn value() -> impl Strategy<Value = String> {
        prop_oneof![
            "[ -~]{4,24}",
            "[a-zA-Z0-9+/=_-]{4,24}",
            "[\u{4e00}-\u{4e50}a-z]{4,12}"
        ]
    }

    proptest! {
        // INV-secret-1: whatever text is put around them, no secret value and none of its
        // encodings (base64, percent, JSON) is left in the output of `redact`, and nothing is
        // left in the JSON form of `redact_json` either.
        #[test]
        fn no_secret_survives_the_filter(
            values in prop::collection::vec(value(), 1..4),
            noise in prop::collection::vec("[ -~]{0,10}", 0..6),
            picks in prop::collection::vec((0usize..4, 0usize..7), 1..6),
        ) {
            let named: Vec<(String, String)> = values.iter().enumerate().map(|(i, v)| (format!("k{i}"), v.clone())).collect();
            let r = Redactor::new(named.iter().map(|(n, v)| (n.as_str(), v.as_str())));
            let forms: Vec<Vec<String>> = values.iter().map(|v| variants(v)).collect();
            let mut text = String::new();
            for (n, (who, form)) in picks.iter().enumerate() {
                text.push_str(noise.get(n).map_or("", String::as_str));
                let list = &forms[who % forms.len()];
                if let Some(f) = list.get(form % list.len().max(1)) {
                    text.push_str(f);
                }
            }
            let out = r.redact(&text);
            for list in &forms {
                for f in list {
                    prop_assert!(!out.contains(f.as_str()), "{f:?} left in {out:?}");
                }
            }
            let js = r.redact_json(&serde_json::json!({ "a": [text.clone()], text: 1 })).to_string();
            for v in &values {
                prop_assert!(!js.contains(v.as_str()) || v.contains(['"', '\\']), "{v:?} left in {js:?}");
            }
        }
    }
}
