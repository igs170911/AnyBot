//! What the person is pressing or typing into on the Bot's tab, for a job they show the Bot.

use std::time::Duration;

use anybot_tools::{Field, Spot};
use serde_json::{Value, json};

use crate::page::Page;
use crate::pool::Browser;

const SCRIPT: &str = include_str!("js/spot.js");
/// The person's press does not wait longer than this for the page to say what it is on.
const WAIT: Duration = Duration::from_millis(700);

fn parse(v: &Value) -> Spot {
    let s = |k: &str| v[k].as_str().unwrap_or_default().to_owned();
    let field = match v["field"].as_str() {
        Some("none") => Field::None,
        Some("open") => Field::Open,
        Some("secret") => Field::Secret,
        _ => Field::Unknown,
    };
    Spot {
        role: s("role"),
        name: s("name"),
        hint: s("hint"),
        place: s("place"),
        field,
        value: v["value"]
            .as_str()
            .filter(|_| field == Field::Open)
            .map(str::to_owned),
    }
}

async fn spot(page: &Page, at: Option<(f64, f64)>) -> Spot {
    let opts = at.map_or(json!({}), |(x, y)| json!({ "x": x, "y": y }));
    let got = tokio::time::timeout(WAIT, page.script(SCRIPT, &opts)).await;
    got.ok()
        .and_then(Result::ok)
        .map_or_else(Spot::unknown, |v| parse(&v))
}

impl Browser {
    /// What is at `at` (in page pixels) of the tab of `thread`, or without it what the keyboard goes to.
    /// A page that does not say in time is a [`Spot::unknown`].
    pub async fn spot(&self, thread: i64, at: Option<(f64, f64)>) -> Spot {
        match self.live_page(thread).await {
            Some(page) => spot(&page, at).await,
            None => Spot::unknown(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_kept_only_of_an_open_field_and_what_is_not_said_is_unknown() {
        let open =
            parse(&json!({"role": "input", "name": "Search", "field": "open", "value": "tea"}));
        assert_eq!(
            (open.name.as_str(), open.value.as_deref()),
            ("Search", Some("tea"))
        );
        let hidden = parse(&json!({"name": "Password", "field": "secret", "value": "hunter2"}));
        assert_eq!((hidden.field, hidden.value), (Field::Secret, None));
        assert_eq!(parse(&Value::Null).field, Field::Unknown);
    }
}
