//! The independent check of a goal: what it is asked, and its strict JSON verdict read back.

use serde_json::Value;

/// Most gaps kept from one verdict, and most characters of each.
const MAX_GAPS: usize = 8;
const GAP_CHARS: usize = 200;

/// What the check is asked about.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ask<'a> {
    pub goal: &'a str,
    pub criteria: &'a [String],
    pub skip: &'a [String],
    pub notes: &'a str,
    /// The gaps the last round found (empty on the first round).
    pub prior: &'a [String],
    pub round: u32,
    /// The turn's tool calls and results, shortened.
    pub record: &'a str,
    /// The worker's last words.
    pub said: &'a str,
}

/// What the check decided.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Verdict {
    pub passed: bool,
    /// What is still missing, one line each.
    pub gaps: Vec<String>,
    /// Only the person can get it past what blocks it.
    pub needs_person: bool,
}

/// The verdict in the check's answer: the JSON object in it, `{passed, gaps, blocking}`; `None` when there is
/// no such object (the check is then taken as not done, not as passed).
pub(crate) fn parse(text: &str) -> Option<Verdict> {
    let (a, b) = text.find('{').zip(text.rfind('}'))?;
    let v: Value = serde_json::from_str(text.get(a..=b)?).ok()?;
    let passed = v.get("passed").and_then(Value::as_bool)?;
    let gaps = v
        .get("gaps")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(|g| g.trim().chars().take(GAP_CHARS).collect::<String>())
                .filter(|g| !g.is_empty())
                .take(MAX_GAPS)
                .collect()
        })
        .unwrap_or_default();
    let needs_person = !passed && v.get("blocking").and_then(Value::as_str) == Some("needs_person");
    Some(Verdict {
        passed,
        gaps: if passed { Vec::new() } else { gaps },
        needs_person,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_verdict_is_read_from_the_json_in_the_answer() {
        let v = parse("看過了。\n{\"passed\": false, \"gaps\": [\" 沒有 FB 截圖 \", \"\"], \"blocking\": \"none\"}").unwrap();
        assert_eq!(
            v,
            Verdict {
                passed: false,
                gaps: vec!["沒有 FB 截圖".into()],
                needs_person: false
            }
        );
        let v = parse("{\"passed\": true, \"gaps\": [\"小事\"]}").unwrap();
        assert!(v.passed && v.gaps.is_empty(), "a pass carries no gaps");
        let v =
            parse("{\"passed\": false, \"gaps\": [\"要登入\"], \"blocking\": \"needs_person\"}")
                .unwrap();
        assert!(v.needs_person);
        assert!(
            parse("{\"passed\": true, \"blocking\": \"needs_person\"}")
                .is_some_and(|v| !v.needs_person)
        );
    }

    #[test]
    fn an_answer_without_the_verdict_is_not_a_verdict() {
        assert!(parse("看起來都好了").is_none());
        assert!(parse("{\"gaps\": []}").is_none());
        assert!(parse("{passed: yes}").is_none());
        let many: Vec<String> = (0..20).map(|i| format!("\"g{i}\"")).collect();
        let v = parse(&format!(
            "{{\"passed\": false, \"gaps\": [{}]}}",
            many.join(",")
        ))
        .unwrap();
        assert_eq!(v.gaps.len(), MAX_GAPS);
    }
}
