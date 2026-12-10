//! What a new session says about its models (`configOptions` or `models`).

use serde_json::Value;

/// Values of a `select` config option, flattening grouped options.
fn option_values(opts: &[Value]) -> Vec<String> {
    let mut out = Vec::new();
    for o in opts {
        if let Some(v) = o.get("value").and_then(Value::as_str) {
            out.push(v.to_owned());
        } else if let Some(group) = o.get("options").and_then(Value::as_array) {
            out.extend(option_values(group));
        }
    }
    out
}

/// The models a new session offers: from the `configOptions` entry for the
/// model (category or id `model`) if there is one, else from the older
/// `models` field. Returns the ids, the current one and the option id.
pub(super) fn read_models(new: &Value) -> (Vec<String>, Option<String>, Option<String>) {
    let config = new
        .get("configOptions")
        .and_then(Value::as_array)
        .and_then(|all| {
            all.iter().find(|o| {
                o.get("category").and_then(Value::as_str) == Some("model")
                    || o.get("id").and_then(Value::as_str) == Some("model")
            })
        });
    if let Some(o) = config {
        let ids = o
            .get("options")
            .and_then(Value::as_array)
            .map(|a| option_values(a))
            .unwrap_or_default();
        let current = o
            .get("currentValue")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let id = o.get("id").and_then(Value::as_str).map(str::to_owned);
        return (ids, current, id);
    }
    let Some(models) = new.get("models") else {
        return (Vec::new(), None, None);
    };
    let ids = models
        .get("availableModels")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|m| m.get("modelId").and_then(Value::as_str).map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let current = models
        .get("currentModelId")
        .and_then(Value::as_str)
        .map(str::to_owned);
    (ids, current, None)
}

#[cfg(test)]
mod bug_props_tests;

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::read_models;

    #[test]
    fn models_come_from_the_config_option_before_the_old_field() {
        let new = json!({
            "configOptions": [{ "id": "model", "category": "model", "currentValue": "a",
                "options": [{ "value": "a" }, { "group": "g", "options": [{ "value": "b" }] }] }],
            "models": { "availableModels": [{ "modelId": "old" }] },
        });
        let (ids, current, option) = read_models(&new);
        assert_eq!(ids, vec!["a".to_owned(), "b".to_owned()]);
        assert_eq!(
            (current.as_deref(), option.as_deref()),
            (Some("a"), Some("model"))
        );
        let old =
            json!({ "models": { "currentModelId": "m", "availableModels": [{ "modelId": "m" }] } });
        assert_eq!(
            read_models(&old),
            (vec!["m".to_owned()], Some("m".to_owned()), None)
        );
        assert_eq!(read_models(&json!({})), (Vec::new(), None, None));
    }
}
