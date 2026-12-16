//! Measurement of how figure blocks of old answers are shown to the model:
//! tokens of the last step, tokens of all steps, and how often the earlier
//! part of the history is not a prefix of the next step (the prompt cache).
//! Run with `--ignored --nocapture --test-threads=1`; prints, never asserts.
//!
//! Record of 12-16 (estimator `Estimator::raw`; one widget of 2838 characters is
//! 805 tokens, one chart of 1039 is 292; windows are made small on purpose so a
//! short talk gets to collapse; one run each, scripted model):
//! three ways were measured, only 乙 is in the code now.
//!  - 甲 (the old way, gone): only widgets, all shrunk, no way back.
//!  - 乙 (now): four kinds, every answer shrunk from the start, read back with `read_result`.
//!  - 丙 (not taken, gone): shrunk only before the `context.collapsed` line, and the
//!    figures counted when deciding whether a batch is worth collapsing.
//!
//! (a) 12 chat turns, 6 with a figure, last step / sum of all steps / rewrites of the prefix:
//!   w=6000   甲 3324 / 26154 / 0    乙 2573 / 22491 / 0    丙 3883 / 33195 / 2 (2704 re-sent)
//!   w=12000  甲 3324 / 26154 / 0    乙 2573 / 22491 / 0    丙 5705 / 42817 / 0 (never shrinks)
//! (b) 30 work turns (60 steps), a 2500-character tool result each, 8 with a figure:
//!   w=20000  甲 10083 / 421410 / 4 (11888)   乙 9683 / 403579 / 3 (8256)   丙 7277 / 422467 / 5 (14449)
//!   w=30000  甲 8880 / 535113 / 2 (8725)     乙 14495 / 528712 / 1 (4220)  丙 9683 / 526528 / 2 (7640)
//!   w=60000  甲 25122 / 791391 / 0           乙 24121 / 759724 / 0          丙 28298 / 912055 / 0

use anybot_provider::{Message, Part, Request, Role};
use serde_json::json;

use crate::looping::Estimator;
use crate::test_support::lp::lp;
use crate::test_support::scripted::{Probe, Reply, is_aside};
use anybot_tools::ToolOutput;

fn widget(n: usize) -> String {
    let rows: String = (0..60)
        .map(|i| {
            format!(
                "<ab-stat label=\"項目{i}\" value=\"{}\" delta=\"+3%\"/>",
                i * 7 + n
            )
        })
        .collect();
    format!("```widget\n<ab-card title=\"報告{n}\">{rows}</ab-card>\n```")
}

fn chart(n: usize) -> String {
    let pts: Vec<String> = (0..36)
        .map(|i| format!("{{\"label\":\"{i}月\",\"value\":{}}}", i * 13 + n))
        .collect();
    format!(
        "```chart\n{{\"type\":\"bar\",\"title\":\"銷售{n}\",\"data\":[{}]}}\n```",
        pts.join(",")
    )
}

fn turn_no(r: &Request) -> usize {
    for m in r.messages.iter().rev().filter(|m| m.role == Role::User) {
        for p in m.content.iter().rev() {
            if let Part::Text(t) = p
                && let Some(at) = t.find('第')
            {
                let d: String = t[at + 3..]
                    .chars()
                    .take_while(char::is_ascii_digit)
                    .collect();
                if let Ok(n) = d.parse() {
                    return n;
                }
            }
        }
    }
    0
}

fn after_tool(r: &Request) -> bool {
    r.messages.last().is_some_and(|m| {
        m.content
            .iter()
            .any(|p| matches!(p, Part::ToolResult { .. }))
    })
}

fn flat(r: &Request) -> Vec<(Role, Part)> {
    r.messages
        .iter()
        .flat_map(|m| m.content.iter().map(|p| (m.role, p.clone())))
        .collect()
}

fn tokens(parts: &[(Role, Part)]) -> u64 {
    let msgs: Vec<Message> = parts
        .iter()
        .map(|(r, p)| Message {
            role: *r,
            content: vec![p.clone()],
        })
        .collect();
    Estimator::raw(&msgs, &[])
}

struct Out {
    steps: usize,
    last: u64,
    sum: u64,
    rewrites: usize,
    resent: u64,
    collapsed: usize,
    summaries: usize,
    lines_at_end: usize,
    read_cost: u64,
}

/// `turns` user turns; the answer of every turn in `figs` has a figure; with `tools` each turn calls a tool first.
async fn scenario(name: &str, turns: usize, figs: &[usize], tools: bool, window: u64) -> Out {
    let tool = Probe::new("look", |_| ToolOutput::ok("x".repeat(2500)));
    let mine: Vec<usize> = figs.to_vec();
    let rule = move |r: &Request| {
        if is_aside(r) {
            return Reply::summary("目標：測試");
        }
        let n = turn_no(r);
        if tools && !after_tool(r) {
            return Reply::calls(&[("c", "look", json!({ "n": n }))]);
        }
        let prose = "這是這一輪的說明，把重點整理給你看。".repeat(5);
        let fig = match mine.iter().position(|f| *f == n) {
            Some(i) if i % 2 == 0 => format!("\n\n{}", widget(n)),
            Some(_) => format!("\n\n{}", chart(n)),
            None => String::new(),
        };
        Reply::text(&format!("第{n}輪的回答。{prose}{fig}\n\n以上。"))
    };
    let l = lp(name, vec![tool], None, rule).await;
    l.tune(|t| t.window = window);
    for n in 1..=turns {
        l.say(&format!("c{n}"), &format!("第{n}輪：請回答")).await;
        l.wait("turn.ended", n).await;
        l.idle().await;
    }
    let steps = l.gw.steps();
    let est = |r: &Request| Estimator::raw(&r.messages, &[]);
    let (mut rewrites, mut resent) = (0, 0);
    for w in steps.windows(2) {
        let (a, b) = (flat(&w[0]), flat(&w[1]));
        let k = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
        if k < a.len() {
            rewrites += 1;
            resent += tokens(&b[k..]);
        }
    }
    let last = steps.last().map_or(0, est);
    let end_text = steps.last().map(|r| {
        r.messages
            .iter()
            .map(Message::text_joined)
            .collect::<String>()
    });
    let lines_at_end = end_text.map_or(0, |t| t.matches("[圖：").count());
    let last_fig = figs[figs.len() - 1];
    let original = Message::text(
        Role::User,
        if figs.len() % 2 == 1 {
            widget(last_fig)
        } else {
            chart(last_fig)
        },
    );
    Out {
        steps: steps.len(),
        last,
        sum: steps.iter().map(est).sum(),
        rewrites,
        resent,
        collapsed: l.bodies("context.collapsed").await.len(),
        summaries: l.bodies("context.summary").await.len(),
        lines_at_end,
        read_cost: Estimator::raw(&[original], &[]),
    }
}

fn show(label: &str, o: &Out) {
    println!(
        "{label}: steps={} last={} sum={} rewrites={} resent={} collapsed={} summaries={} lines_in_last={} readback_extra_tokens={}",
        o.steps,
        o.last,
        o.sum,
        o.rewrites,
        o.resent,
        o.collapsed,
        o.summaries,
        o.lines_at_end,
        o.read_cost
    );
}

#[ignore = "measurement"]
#[tokio::test]
async fn measure_figure_history() {
    let chat_figs = [1, 3, 5, 7, 9, 11];
    let work_figs = [2, 5, 8, 11, 14, 17, 20, 23];
    for w in [4000, 6000, 12_000] {
        show(
            &format!("(a) chat w={w}"),
            &scenario(&format!("fm-a-{w}"), 12, &chat_figs, false, w).await,
        );
    }
    for w in [20_000, 30_000, 60_000] {
        show(
            &format!("(b) work w={w}"),
            &scenario(&format!("fm-b-{w}"), 30, &work_figs, true, w).await,
        );
    }
}
