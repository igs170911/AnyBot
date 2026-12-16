//! A figure shrunk to one line in the history is read back before it is edited (real husky).

use std::sync::{Arc, Mutex};

use anybot_provider::husky::Husky;
use anybot_store::NewEvent;
use anybot_tools::{BoxFuture, Tool, ToolContext, ToolOutput, Toolbox};
use serde_json::{Value, json};

use super::{Real, bodies, setup};
use crate::SendMode;

const MONTHS: [&str; 12] = [
    "一月",
    "二月",
    "三月",
    "四月",
    "五月",
    "六月",
    "七月",
    "八月",
    "九月",
    "十月",
    "十一月",
    "十二月",
];

fn chart() -> String {
    let data: Vec<Value> = MONTHS
        .iter()
        .enumerate()
        .map(|(i, m)| json!({ "label": m, "value": 1000 + i * 137 }))
        .collect();
    let body = json!({ "type": "bar", "title": "每月銷售額", "data": data });
    format!("這是今年每個月的銷售額：\n\n```chart\n{body}\n```\n\n三月最低。")
}

/// `read_result` as the files crate describes it (the agent crate cannot depend on it),
/// reading the answer events of the thread by seq, and counting what was asked.
struct ReadResult(Arc<Mutex<Vec<Value>>>);

impl Tool for ReadResult {
    fn name(&self) -> &str {
        "read_result"
    }
    fn description(&self) -> &str {
        "重新讀取一個被截斷或收起的工具結果。"
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": { "id": { "type": "integer", "description": "結果的編號" } },
            "required": ["id"],
        })
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        self.0.lock().unwrap().push(args.clone());
        Box::pin(async move {
            let id = args["id"].as_u64().unwrap_or(0);
            let got = ctx
                .db
                .thread_events_of_kind(ctx.thread_id, "text.done", id, id)
                .await
                .unwrap();
            let text = got.first().and_then(|e| {
                let b: Value = serde_json::from_str(&e.data.body).ok()?;
                Some(b.get("final").or(b.get("text"))?.as_str()?.to_owned())
            });
            text.map_or_else(|| ToolOutput::error("找不到"), ToolOutput::ok)
        })
    }
}

/// The chart of the last answer, as `(label, value)`.
fn last_chart(text: &str) -> Vec<(String, i64)> {
    let Some(at) = text.rfind("```chart") else {
        return Vec::new();
    };
    let rest = &text[at + "```chart".len()..];
    let body = rest.split("```").next().unwrap_or("");
    let Ok(v) = serde_json::from_str::<Value>(body.trim()) else {
        return Vec::new();
    };
    v["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some((p["label"].as_str()?.to_owned(), p["value"].as_i64()?)))
        .collect()
}

// INV-ctx-3
#[tokio::test]
#[ignore = "real husky; run by make check-all"]
async fn real_husky_reads_a_shrunk_chart_back_before_changing_one_number() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut tb = Toolbox::empty().with_gate(Arc::new(anybot_tools::test_support::AllowAll));
    tb.register(Arc::new(ReadResult(seen.clone())));
    let (db, agent, bot, thread) = setup("real-figure", Husky::MODEL, Real::husky(), tb).await;
    let said = chart();
    assert!(
        crate::prompt::shrunk(&said, 2).len() < said.len(),
        "the chart is long enough to be shrunk"
    );
    let mut events = vec![
        NewEvent::new(
            "chat.user",
            "user",
            json!({ "text": "給我今年每個月的銷售圖" }).to_string(),
        ),
        NewEvent::new(
            "text.done",
            "bot",
            json!({ "text": said, "final": said }).to_string(),
        ),
    ];
    let mut seq = 0;
    for e in &mut events {
        e.thread_id = Some(thread);
        e.bot_id = Some(bot);
        e.turn_id = Some(1);
        seq = db.append(e.clone()).await.unwrap();
    }
    let ask = "把剛剛那張圖的三月數字改成 999，其他月份都不要變，再給我一次圖。";
    agent
        .send(thread, "c1".into(), ask.into(), SendMode::Queue)
        .await
        .unwrap();
    // husky can take a while on a long answer: wait up to two minutes
    for _ in 0..1200 {
        if !bodies(&db, thread, "turn.ended").await.is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    let done = bodies(&db, thread, "text.done").await.pop().unwrap();
    let text = done["text"].as_str().unwrap();
    let asked = seen.lock().unwrap().clone();
    let now = last_chart(text);
    let original = last_chart(&said);
    let read_it = asked.iter().any(|a| a["id"].as_u64() == Some(seq));
    let others_same = original
        .iter()
        .filter(|(l, _)| l != "三月")
        .all(|o| now.contains(o));
    let march = now.iter().any(|(l, v)| l == "三月" && *v == 999);
    assert!(
        read_it && others_same && march,
        "read_result asked {asked:?} (the answer is #{seq}); chart now {now:?}; said: {text}"
    );
}
