//! Taking a tool's arguments the way models really write them (#291): `"true"`
//! for `true`, `"5"` for `5`, one text for a list of one, the whole object
//! sent as JSON text. What still does not fit says which field, what it
//! wants and what came, so the model can fix the call.

use serde_json::{Map, Value};

use crate::words;

/// `args` made to fit `schema` (an object schema), or what is wrong, for the model.
pub fn coerce(schema: &Value, args: Value) -> Result<Value, String> {
    let args = match args {
        Value::String(text) => match serde_json::from_str::<Value>(&text) {
            Ok(v @ Value::Object(_)) => v,
            _ => return Err(words::bad_arg("", words::WANT_OBJECT, &Value::String(text))),
        },
        Value::Null => Value::Object(Map::new()),
        other => other,
    };
    value(schema, args, "")
}

/// Where a field is, as the model would write it: `edits[2].old_text`.
fn join(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_owned()
    } else {
        format!("{path}.{key}")
    }
}

fn value(schema: &Value, v: Value, path: &str) -> Result<Value, String> {
    let v = match schema.get("type").and_then(Value::as_str) {
        Some("object") => object(schema, v, path)?,
        Some("array") => array(schema, v, path)?,
        Some("boolean") => boolean(&v, path)?,
        Some("integer") => integer(v, path)?,
        Some("number") => number(v, path)?,
        Some("string") => string(v, path)?,
        _ => v,
    };
    one_of(schema, v, path)
}

fn object(schema: &Value, v: Value, path: &str) -> Result<Value, String> {
    let mut map = match v {
        Value::Object(m) => m,
        Value::String(ref text) => match serde_json::from_str::<Value>(text) {
            Ok(Value::Object(m)) => m,
            _ => return Err(words::bad_arg(path, words::WANT_OBJECT, &v)),
        },
        other => return Err(words::bad_arg(path, words::WANT_OBJECT, &other)),
    };
    // a field sent as null is a field not sent
    map.retain(|_, v| !v.is_null());
    if let Some(props) = schema.get("properties").and_then(Value::as_object) {
        for (key, prop) in props {
            if let Some(v) = map.remove(key) {
                map.insert(key.clone(), value(prop, v, &join(path, key))?);
            }
        }
    }
    let required = schema.get("required").and_then(Value::as_array);
    for key in required.into_iter().flatten().filter_map(Value::as_str) {
        if !map.contains_key(key) {
            let want = schema["properties"][key]["type"].as_str().unwrap_or("");
            return Err(words::missing_arg(&join(path, key), want_word(want)));
        }
    }
    Ok(Value::Object(map))
}

fn array(schema: &Value, v: Value, path: &str) -> Result<Value, String> {
    let items = match v {
        Value::Array(a) => a,
        Value::String(text) => match serde_json::from_str::<Value>(&text) {
            Ok(Value::Array(a)) => a,
            _ => vec![Value::String(text)],
        },
        other => vec![other],
    };
    let item = schema.get("items").cloned().unwrap_or(Value::Null);
    items
        .into_iter()
        .enumerate()
        .map(|(i, v)| value(&item, v, &format!("{path}[{i}]")))
        .collect::<Result<Vec<_>, _>>()
        .map(Value::Array)
}

fn boolean(v: &Value, path: &str) -> Result<Value, String> {
    let b = match v {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => match n.as_u64() {
            Some(1) => Some(true),
            Some(0) => Some(false),
            _ => None,
        },
        Value::String(s) => match s.trim().to_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => Some(true),
            "false" | "0" | "no" | "off" | "" => Some(false),
            _ => None,
        },
        _ => None,
    };
    b.map(Value::Bool)
        .ok_or_else(|| words::bad_arg(path, words::WANT_BOOL, v))
}

/// A number written as text, or a number, as an `f64`.
fn as_number(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok().filter(|x| x.is_finite()),
        _ => None,
    }
}

fn integer(v: Value, path: &str) -> Result<Value, String> {
    if v.as_i64().is_some() || v.as_u64().is_some() {
        return Ok(v);
    }
    let whole = as_number(&v).filter(|x| x.fract() == 0.0 && x.abs() < 9.0e15);
    match whole {
        // a whole number below 2^53 is exact as an f64
        Some(x) => Ok(Value::from(x as i64)),
        None => Err(words::bad_arg(path, words::WANT_INT, &v)),
    }
}

fn number(v: Value, path: &str) -> Result<Value, String> {
    if v.is_number() {
        return Ok(v);
    }
    as_number(&v)
        .and_then(serde_json::Number::from_f64)
        .map(Value::Number)
        .ok_or_else(|| words::bad_arg(path, words::WANT_NUMBER, &v))
}

fn string(v: Value, path: &str) -> Result<Value, String> {
    match v {
        Value::String(_) => Ok(v),
        Value::Number(n) => Ok(Value::String(n.to_string())),
        Value::Bool(b) => Ok(Value::String(b.to_string())),
        other => Err(words::bad_arg(path, words::WANT_TEXT, &other)),
    }
}

/// A value of an `enum`, matched without regard to case.
fn one_of(schema: &Value, v: Value, path: &str) -> Result<Value, String> {
    let Some(options) = schema.get("enum").and_then(Value::as_array) else {
        return Ok(v);
    };
    if options.contains(&v) {
        return Ok(v);
    }
    let low = v.as_str().map(|s| s.trim().to_lowercase());
    if let Some(found) = options
        .iter()
        .find(|o| o.as_str().map(str::to_lowercase) == low && low.is_some())
    {
        return Ok(found.clone());
    }
    let list: Vec<String> = options
        .iter()
        .map(|o| o.as_str().map_or_else(|| o.to_string(), str::to_owned))
        .collect();
    Err(words::bad_arg(path, &words::one_of(&list.join("、")), &v))
}

fn want_word(json_type: &str) -> &'static str {
    match json_type {
        "boolean" => words::WANT_BOOL,
        "integer" => words::WANT_INT,
        "number" => words::WANT_NUMBER,
        "array" => words::WANT_LIST,
        "object" => words::WANT_OBJECT,
        _ => words::WANT_TEXT,
    }
}

#[cfg(test)]
mod tests;
