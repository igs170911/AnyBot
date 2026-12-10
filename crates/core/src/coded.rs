//! Text that the web translates: a code plus parameters, carried inside a string.
//!
//! Notes, failure messages and stored test results are plain strings in the
//! database and the event stream. A string that must be shown in the viewer's
//! language is written as `@i18n:{"code":"…","params":{…}}`; the web looks the
//! code up in its `err.*` table. Rows written before this keep their Chinese.

use serde_json::{Map, Value, json};

/// The marker every coded string starts with.
pub const CODED_PREFIX: &str = "@i18n:";

/// A string the web shows as `err.<code>` with `params` filled in.
pub fn coded(code: &str, params: &[(&str, &str)]) -> String {
    let params: Map<String, Value> = params
        .iter()
        .map(|(k, v)| ((*k).to_owned(), Value::String((*v).to_owned())))
        .collect();
    format!(
        "{CODED_PREFIX}{}",
        json!({ "code": code, "params": params })
    )
}

/// The code and parameters of a coded string; `None` for ordinary text.
pub fn decode(text: &str) -> Option<(String, Vec<(String, String)>)> {
    let v: Value = serde_json::from_str(text.strip_prefix(CODED_PREFIX)?).ok()?;
    let code = v.get("code")?.as_str()?.to_owned();
    let params = v
        .get("params")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_owned()))
                .collect()
        })
        .unwrap_or_default();
    Some((code, params))
}

/// A coded string as one readable line for logs and tests: `code(name=value, …)`,
/// parameters that are coded themselves written the same way. Ordinary text stays as it is.
pub fn flat(text: &str) -> String {
    let Some((code, params)) = decode(text) else {
        return text.to_owned();
    };
    if params.is_empty() {
        return code;
    }
    let inner: Vec<String> = params
        .iter()
        .map(|(k, v)| format!("{k}={}", flat(v)))
        .collect();
    format!("{code}({})", inner.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_coded_string_round_trips() {
        let s = coded("note_x", &[("name", "A \"b\"")]);
        assert!(s.starts_with(CODED_PREFIX));
        let (code, params) = decode(&s).unwrap();
        assert_eq!(code, "note_x");
        assert_eq!(params, vec![("name".to_owned(), "A \"b\"".to_owned())]);
        assert!(decode("plain text").is_none());
        let nested = coded("a", &[("x", &coded("b", &[("n", "1")]))]);
        assert_eq!(flat(&nested), "a(x=b(n=1))");
        assert_eq!(flat("plain"), "plain");
    }

    use proptest::prelude::*;

    proptest! {
        // INV-code-1: a coded string gives back exactly the code and the parameters it was
        // made of, for any text (quotes, braces, `@i18n:` itself, non-ASCII), and ordinary text
        // is never mistaken for a coded one.
        #[test]
        fn a_coded_string_always_decodes_to_what_it_was_made_of(
            code in ".{0,12}", params in prop::collection::btree_map(".{0,8}", ".{0,16}", 0..4),
            plain in ".{0,30}",
        ) {
            let pairs: Vec<(&str, &str)> = params.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            let (got_code, got) = decode(&coded(&code, &pairs)).ok_or_else(|| TestCaseError::fail("not decoded"))?;
            prop_assert_eq!(got_code, code);
            let mut got = got;
            got.sort();
            let want: Vec<(String, String)> = params.into_iter().collect();
            prop_assert_eq!(got, want);
            prop_assert!(plain.starts_with(CODED_PREFIX) || decode(&plain).is_none());
        }
    }
}
