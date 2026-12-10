//! Property tests for the fixed model-list reading bug (#689).

use super::read_models;
use proptest::prelude::*;
use serde_json::{Value, json};

/// A nest of model options: plain `{value}` entries and `{options:[…]}` groups, with the ids in reading order.
fn nest() -> impl Strategy<Value = (Vec<Value>, Vec<String>)> {
    let leaf = "[a-z0-9.-]{1,8}".prop_map(|v| (json!({ "value": v, "name": v }), vec![v]));
    let tree = leaf.prop_recursive(3, 24, 4, |inner| {
        proptest::collection::vec(inner, 0..4).prop_map(|kids| {
            let ids = kids.iter().flat_map(|(_, i)| i.clone()).collect();
            let opts: Vec<Value> = kids.into_iter().map(|(v, _)| v).collect();
            (json!({ "group": "g", "options": opts }), ids)
        })
    });
    proptest::collection::vec(tree, 0..4).prop_map(|all| {
        let ids = all.iter().flat_map(|(_, i)| i.clone()).collect();
        (all.into_iter().map(|(v, _)| v).collect(), ids)
    })
}

proptest! {
    // bug: a564a8dc
    #[test]
    fn the_model_option_lists_every_value_in_order_however_the_groups_nest(
        (opts, ids) in nest(), current in "[a-z]{1,5}",
        by in prop_oneof![Just("category"), Just("id")],
        old in proptest::collection::vec("[a-z]{1,5}", 0..3),
    ) {
        let option = if by == "category" {
            json!({ "id": "m", "category": "model", "currentValue": current, "options": opts })
        } else {
            json!({ "id": "model", "currentValue": current, "options": opts })
        };
        let option_id = option["id"].as_str().map(str::to_owned);
        let other = json!({ "id": "mode", "category": "mode", "options": [{ "value": "x" }] });
        let old_field: Vec<Value> = old.iter().map(|m| json!({ "modelId": m })).collect();
        let new = json!({
            "configOptions": [other, option],
            "models": { "availableModels": old_field, "currentModelId": "old" },
        });
        let (got, cur, id) = read_models(&new);
        prop_assert_eq!(got, ids);
        prop_assert_eq!(cur.as_deref(), Some(current.as_str()));
        prop_assert_eq!(id, option_id);
    }

    // bug: a564a8dc
    #[test]
    fn without_a_model_option_the_older_models_field_is_read_and_no_option_id_is_given(
        old in proptest::collection::vec("[a-z]{1,5}", 0..4), cur in "[a-z]{1,5}",
    ) {
        let list: Vec<Value> = old.iter().map(|m| json!({ "modelId": m })).collect();
        let new = json!({
            "configOptions": [{ "id": "mode", "category": "mode", "options": [{ "value": "x" }] }],
            "models": { "availableModels": list, "currentModelId": cur },
        });
        let (got, now, id) = read_models(&new);
        prop_assert_eq!(got, old);
        prop_assert_eq!(now, Some(cur));
        prop_assert_eq!(id, None);
    }
}
