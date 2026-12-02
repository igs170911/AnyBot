//! Reading a call's arguments, including the slip of several JSON objects
//! written one after another into one call.

use serde_json::Value;

/// The arguments to run with, and how many objects the call held when it
/// held more than one (only the best one runs).
pub(super) fn parse(args_json: &str, schema: &Value) -> Option<(Value, Option<usize>)> {
    let trimmed = args_json.trim();
    if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
        return Some((v, None));
    }
    if !trimmed.starts_with('{') {
        return None;
    }
    let objects: Vec<Value> = serde_json::Deserializer::from_str(trimmed)
        .into_iter::<Value>()
        .map_while(std::result::Result::ok)
        .take_while(Value::is_object)
        .collect();
    if objects.len() < 2 {
        return None;
    }
    let n = objects.len();
    let best = objects
        .iter()
        .find(|o| fits(o, schema))
        .or(objects.first())
        .cloned()?;
    Some((best, Some(n)))
}

/// Whether `args` has every property the schema requires.
fn fits(args: &Value, schema: &Value) -> bool {
    schema
        .get("required")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .all(|k| args.get(k).is_some())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::parse;

    fn schema() -> serde_json::Value {
        json!({ "type": "object", "required": ["path", "text"] })
    }

    #[test]
    fn one_object_is_read_as_it_is() {
        let got = parse(r#"{"command": "echo '}{' && ls"}"#, &schema()).unwrap();
        assert_eq!(got, (json!({ "command": "echo '}{' && ls" }), None));
    }

    #[test]
    fn of_several_objects_the_first_that_fits_the_schema_runs() {
        let got = parse(
            r#"{"path":"a"}{"path":"b","text":"x"}{"path":"c"}"#,
            &schema(),
        )
        .unwrap();
        assert_eq!(got, (json!({ "path": "b", "text": "x" }), Some(3)));
        let got = parse(r#"{"a":1} {"b":2}"#, &schema()).unwrap();
        assert_eq!(got, (json!({ "a": 1 }), Some(2)));
    }

    #[test]
    fn broken_json_is_not_read() {
        assert!(parse(r#"{"path": "a""#, &schema()).is_none());
        assert!(parse("not json", &schema()).is_none());
        assert!(parse(r#"{"a":1}x"#, &schema()).is_none());
    }
}
