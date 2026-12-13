//! Reading a call's arguments: one JSON object that matches the tool's
//! declared schema, or a refusal that says what is wrong (INV-tool-1).

use serde_json::Value;

/// What the call's text held.
#[derive(Debug, PartialEq)]
pub(super) enum Parsed {
    /// One JSON value: the arguments.
    Args(Value),
    /// Several JSON objects written one after another: how many. Nothing runs.
    Several(usize),
    /// Not JSON at all, or a broken object.
    Broken,
}

/// The arguments a call runs with, and the refusal the model reads when it may not run.
/// The arguments are kept even when refused, so the call still shows what was sent.
pub(super) fn read(args_json: &str, schema: &Value) -> (Value, Option<String>) {
    match parse(args_json) {
        Parsed::Args(v) if v.is_null() => (v, Some(crate::words::BAD_JSON.to_owned())),
        Parsed::Args(v) => match check(&v, schema) {
            Ok(()) => (v, None),
            Err(bad) => {
                let text = crate::words::invalid_arguments(&bad.field, &bad.expected);
                (v, Some(text))
            }
        },
        Parsed::Several(n) => (Value::Null, Some(crate::words::several_args(n))),
        Parsed::Broken => (Value::Null, Some(crate::words::BAD_JSON.to_owned())),
    }
}

pub(super) fn parse(args_json: &str) -> Parsed {
    let trimmed = args_json.trim();
    if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
        return Parsed::Args(v);
    }
    if !trimmed.starts_with('{') {
        return Parsed::Broken;
    }
    let n = serde_json::Deserializer::from_str(trimmed)
        .into_iter::<Value>()
        .map_while(std::result::Result::ok)
        .take_while(Value::is_object)
        .count();
    if n >= 2 {
        Parsed::Several(n)
    } else {
        Parsed::Broken
    }
}

/// The first thing the arguments get wrong against the schema: the field, and what it should be.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Invalid {
    pub field: String,
    pub expected: String,
}

/// Whether `args` fits the schema's object type, its required fields, and each declared
/// field's type and enum. A null optional field counts as left out. Extra fields are not
/// refused, so calls written for an older schema still run.
pub(super) fn check(args: &Value, schema: &Value) -> Result<(), Invalid> {
    if schema.get("type").and_then(Value::as_str) == Some("object") && !args.is_object() {
        return Err(invalid("", "object"));
    }
    let props = schema.get("properties").and_then(Value::as_object);
    for key in schema
        .get("required")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if matches!(args.get(key), None | Some(Value::Null)) {
            let def = props.and_then(|p| p.get(key));
            return Err(invalid(key, &expected_of(def)));
        }
    }
    for (key, def) in props.into_iter().flatten() {
        match args.get(key) {
            None | Some(Value::Null) => {}
            Some(v) => check_field(key, v, Some(def))?,
        }
    }
    Ok(())
}

fn check_field(key: &str, v: &Value, def: Option<&Value>) -> Result<(), Invalid> {
    let Some(def) = def else {
        return Ok(());
    };
    if let Some(t) = def.get("type")
        && !fits_type(v, t)
    {
        return Err(invalid(key, &expected_of(Some(def))));
    }
    if let Some(options) = def.get("enum").and_then(Value::as_array)
        && !options.contains(v)
    {
        return Err(invalid(key, &expected_of(Some(def))));
    }
    Ok(())
}

fn fits_type(v: &Value, t: &Value) -> bool {
    match t {
        Value::String(name) => fits_one(v, name),
        Value::Array(names) => names
            .iter()
            .filter_map(Value::as_str)
            .any(|name| fits_one(v, name)),
        _ => true,
    }
}

fn fits_one(v: &Value, name: &str) -> bool {
    match name {
        "string" => v.is_string(),
        "boolean" => v.is_boolean(),
        "array" => v.is_array(),
        "object" => v.is_object(),
        "null" => v.is_null(),
        "number" => v.is_number(),
        "integer" => {
            v.is_i64()
                || v.is_u64()
                || v.as_f64()
                    .is_some_and(|f| f.fract() == 0.0 && f.is_finite())
        }
        _ => true,
    }
}

fn expected_of(def: Option<&Value>) -> String {
    let Some(def) = def else {
        return "a value".to_owned();
    };
    if let Some(options) = def.get("enum").and_then(Value::as_array) {
        return options
            .iter()
            .map(|o| o.to_string())
            .collect::<Vec<_>>()
            .join(" | ");
    }
    match def.get("type") {
        Some(Value::String(t)) => t.clone(),
        Some(Value::Array(ts)) => ts
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" | "),
        _ => "a value".to_owned(),
    }
}

fn invalid(field: &str, expected: &str) -> Invalid {
    Invalid {
        field: field.to_owned(),
        expected: expected.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::{Value, json};

    use super::{Invalid, Parsed, check, parse};

    fn schema() -> Value {
        json!({
            "type": "object",
            "required": ["path"],
            "properties": {
                "path": { "type": "string" },
                "lines": { "type": "integer" },
                "mode": { "type": "string", "enum": ["a", "b"] }
            }
        })
    }

    #[test]
    fn one_object_is_read_as_it_is() {
        let got = parse(r#"{"command": "echo '}{' && ls"}"#);
        assert_eq!(got, Parsed::Args(json!({ "command": "echo '}{' && ls" })));
    }

    // INV-tool-1
    #[test]
    fn several_objects_are_counted_and_not_read_as_arguments() {
        assert_eq!(
            parse(r#"{"path":"a"}{"path":"b"}{"path":"c"}"#),
            Parsed::Several(3)
        );
        assert_eq!(parse(r#"{"a":1} {"b":2}"#), Parsed::Several(2));
    }

    #[test]
    fn broken_json_is_not_read() {
        assert_eq!(parse(r#"{"path": "a""#), Parsed::Broken);
        assert_eq!(parse("not json"), Parsed::Broken);
        assert_eq!(parse(r#"{"a":1}x"#), Parsed::Broken);
    }

    // INV-tool-1
    #[test]
    fn arguments_that_match_the_schema_pass_and_extra_fields_are_allowed() {
        assert_eq!(check(&json!({ "path": "a" }), &schema()), Ok(()));
        assert_eq!(
            check(
                &json!({ "path": "a", "lines": 2, "mode": "b", "note": 1 }),
                &schema()
            ),
            Ok(())
        );
        assert_eq!(
            check(&json!({ "path": "a", "lines": null }), &schema()),
            Ok(())
        );
    }

    // INV-tool-1
    #[test]
    fn a_missing_required_field_or_a_wrong_type_or_enum_is_named() {
        let field = |args: Value| check(&args, &schema()).unwrap_err().field;
        assert_eq!(field(json!({ "lines": 2 })), "path");
        assert_eq!(field(json!({ "path": null })), "path");
        assert_eq!(field(json!({ "path": 3 })), "path");
        assert_eq!(field(json!({ "path": "a", "lines": "2" })), "lines");
        assert_eq!(field(json!({ "path": "a", "mode": "c" })), "mode");
        assert_eq!(
            check(&json!([1]), &schema()),
            Err(Invalid {
                field: String::new(),
                expected: "object".into()
            })
        );
    }

    #[test]
    fn an_integer_is_a_whole_number_and_not_a_string_or_fraction() {
        let s = json!({ "properties": { "n": { "type": "integer" } } });
        assert_eq!(check(&json!({ "n": 3 }), &s), Ok(()));
        assert_eq!(check(&json!({ "n": 3.0 }), &s), Ok(()));
        assert!(check(&json!({ "n": 3.5 }), &s).is_err());
        assert!(check(&json!({ "n": "3" }), &s).is_err());
    }

    proptest! {
        // INV-tool-1
        #[test]
        fn an_integer_field_takes_exactly_the_integers_and_nulls(v in prop_oneof![
            any::<i64>().prop_map(|n| json!(n)),
            any::<f64>().prop_map(|f| json!(f)),
            "[a-z0-9]{0,4}".prop_map(|s| json!(s)),
            any::<bool>().prop_map(|b| json!(b)),
            Just(Value::Null),
            Just(json!([1])),
            Just(json!({ "x": 1 })),
        ]) {
            let s = json!({ "properties": { "n": { "type": "integer" } } });
            let whole = v.is_null() || v.is_i64() || v.is_u64() || v.as_f64().is_some_and(|f| f.fract() == 0.0 && f.is_finite());
            prop_assert_eq!(check(&json!({ "n": v }), &s).is_ok(), whole);
        }
    }
}
