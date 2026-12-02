//! Telling when the Bot is going round in circles (FR-loop-9), and what to
//! ask the model when it is.

use anybot_provider::{Message, Request, Role, Thinking};
use serde_json::Value;

/// Remembers the latest calls and errors.
#[derive(Debug)]
pub(crate) struct Tracker {
    n: usize,
    calls: Vec<String>,
    errors: Vec<String>,
}

fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or("").chars().take(80).collect()
}

impl Tracker {
    /// Stuck after `n` repeats.
    pub(crate) fn new(n: usize) -> Self {
        Self {
            n: n.max(2),
            calls: Vec::new(),
            errors: Vec::new(),
        }
    }

    /// One call and what came of it: `error` is the failure text, if it failed.
    pub(crate) fn record(&mut self, name: &str, args: &str, error: Option<&str>) {
        self.calls.push(format!("{name}\u{0}{args}"));
        match error {
            Some(e) => self.errors.push(format!("{name}: {}", first_line(e))),
            None => self.errors.clear(),
        }
        let keep = self.n;
        if self.calls.len() > keep {
            self.calls.remove(0);
        }
        if self.errors.len() > keep {
            self.errors.remove(0);
        }
    }

    fn same(list: &[String], n: usize) -> bool {
        list.len() >= n && list.windows(2).all(|w| w[0] == w[1])
    }

    /// Why it counts as stuck, if it does: the same call `n` times in a row,
    /// or the same kind of error `n` times in a row.
    pub(crate) fn stuck(&self) -> Option<&'static str> {
        if Self::same(&self.calls, self.n) {
            Some("連續呼叫同一個工具、參數也一樣")
        } else if Self::same(&self.errors, self.n) {
            Some("連續得到同一種錯誤")
        } else {
            None
        }
    }

    /// Forget what happened so far (after the user decided).
    pub(crate) fn reset(&mut self) {
        self.calls.clear();
        self.errors.clear();
    }
}

/// What the model wrote about being stuck.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Analysis {
    /// Where it is stuck.
    pub summary: String,
    /// What it tried.
    pub tried: String,
    /// Why that did not work.
    pub why: String,
    /// Two or three different ways to go on.
    pub methods: Vec<String>,
    /// What it needs from the user.
    pub need: String,
}

const ASK: &str = "你卡住了（一直重複同樣的動作或錯誤）。現在不要再呼叫工具，整理一下，\
只回一個 JSON 物件，不要其他文字：\
{\"summary\":\"卡在哪\",\"tried\":\"試過什麼\",\"why\":\"為什麼沒用\",\
\"methods\":[\"真的不一樣的方法 1\",\"方法 2\",\"方法 3（可省略）\"],\"need\":\"需要使用者幫什麼，沒有就留空\"}";

/// The request that asks the model to think about being stuck: the
/// conversation so far, no tools.
pub(crate) fn analysis_request(model: &str, messages: &[Message]) -> Request {
    let mut messages = messages.to_vec();
    messages.push(Message::text(Role::User, ASK));
    Request {
        model: model.to_owned(),
        messages,
        tools: Vec::new(),
        thinking: Thinking::Fast,
        max_tokens: None,
        session: None,
        host: None,
    }
}

/// Read the model's answer. Text that is not the JSON asked for becomes the
/// summary alone (the card then offers no methods).
pub(crate) fn parse_analysis(text: &str) -> Analysis {
    let parsed = text.find('{').zip(text.rfind('}')).and_then(|(a, b)| {
        let v: Value = serde_json::from_str(text.get(a..=b)?).ok()?;
        Some(v)
    });
    let Some(v) = parsed else {
        return Analysis {
            summary: text.trim().to_owned(),
            ..Analysis::default()
        };
    };
    let s = |k: &str| {
        v.get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    Analysis {
        summary: s("summary"),
        tried: s("tried"),
        why: s("why"),
        methods: v
            .get("methods")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|m| m.as_str().map(str::to_owned))
                    .take(3)
                    .collect()
            })
            .unwrap_or_default(),
        need: s("need"),
    }
}

/// The words handed to the model after the user chose.
pub(crate) fn hint_for(method: Option<(usize, &str)>, teach: Option<&str>) -> String {
    match (method, teach) {
        (Some((i, m)), _) => {
            let letter = char::from(b'A' + u8::try_from(i.min(25)).unwrap_or(0));
            format!("用方法 {letter}：{m}")
        }
        (None, Some(t)) => format!("使用者教你怎麼做：{t}"),
        (None, None) => "請繼續，這次換一個做法。".to_owned(),
    }
}
