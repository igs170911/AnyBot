//! Does the 「顯示方式」 note make a real model draw when there is something to
//! draw, and stay plain when there is not? Run by hand with husky:
//! `cargo test -p anybot-agent eval_render_note -- --ignored --nocapture`. Not named `real_`: it is a
//! measurement of about 200 model calls, run by hand when the wording changes, and inside
//! `make check-all` it crowded the real model until the other real turns timed out (12-16).
//! Every note in `CANDIDATES` is measured on the same questions
//! (`render_eval_cases_tests.rs`), each asked three times (no temperature knob
//! here), the majority counts. The judging rules are fixed
//! (`render_eval_judge_tests.rs`): change the prompt, never those.

use std::sync::Arc;

use anybot_provider::husky::Husky;
use anybot_provider::{Backoff, Event, Message, OpenAi, Part, Request, Role, Thinking, Timeouts};
use tokio::sync::Semaphore;

use super::render_eval_cases_tests::{CASES, Case, Group};
use super::render_eval_judge_tests::{Seen, judge};

const RUNS: usize = 3;

/// The intro of the note on main before M6-圖文; the tag list is shared.
const MAIN_INTRO: &str = "【顯示方式】結論先,簡答或純文字要求優先。圖: ```mermaid(mindmap)/```markmap/```chart,不要用 ASCII。出處用 Markdown 表(來源|重點|日期|連結)。\
比較/待辦/試算/選項預設直接在聊天給可操作的 ```widget (HTML/CSS/JS/SVG,禁連網,var(--ink/--sub/--card/--line/--acc/--ok/--bad),button.primary,anybot.send(\"字\"))。長報告用 page。只用真資料。\
";

/// (name, intro); `None` is the note as it is in `prompt.rs` now.
const CANDIDATES: &[(&str, Option<&str>)] = &[("main", Some(MAIN_INTRO)), ("now", None)];

/// The tag list at the end of the note, the same for every candidate.
fn tail() -> &'static str {
    let n = super::RENDER_NOTE;
    &n[n.find("僅限").unwrap_or(0)..]
}

fn messages(system: &str, case: &Case) -> Vec<Message> {
    let m = |role, parts| Message {
        role,
        content: parts,
    };
    let text = |s: &str| vec![Part::Text(s.to_owned())];
    let mut out = vec![m(Role::System, text(system))];
    if let Some((asked, result)) = case.tool {
        out.push(m(Role::User, text(asked)));
        out.push(m(
            Role::Assistant,
            vec![Part::ToolUse {
                id: "c1".into(),
                name: "lookup".into(),
                args_json: "{}".into(),
            }],
        ));
        out.push(m(
            Role::User,
            vec![Part::ToolResult {
                id: "c1".into(),
                content: result.to_owned(),
                is_error: false,
            }],
        ));
        out.push(m(Role::Assistant, text("查好了。")));
    }
    out.push(m(Role::User, text(case.question)));
    out
}

async fn ask(client: Arc<OpenAi>, system: String, case: &'static Case) -> String {
    let req = Request {
        model: Husky::MODEL.to_owned(),
        messages: messages(&system, case),
        tools: Vec::new(),
        thinking: Thinking::default(),
        max_tokens: Some(2500),
        session: None,
        host: None,
        cwd: None,
        command: None,
    };
    let mut rx = client.chat(&req);
    let mut text = String::new();
    while let Some(ev) = rx.recv().await {
        match ev {
            Event::TextDelta { text: t } => text.push_str(&t),
            Event::Error { message, .. } => text.push_str(&format!("[ERROR {message}]")),
            _ => {}
        }
    }
    text
}

fn majority(runs: &[Seen], f: impl Fn(&Seen) -> bool) -> bool {
    runs.iter().filter(|s| f(s)).count() * 2 > runs.len()
}

/// One line of numbers for the questions `pick` chooses.
fn summarize(label: &str, per: &[Vec<Seen>], pick: impl Fn(usize, &Case) -> bool) {
    let idx: Vec<usize> = (0..CASES.len()).filter(|&i| pick(i, &CASES[i])).collect();
    let n = idx.len();
    let count = |f: &dyn Fn(&Seen) -> bool| idx.iter().filter(|&&i| majority(&per[i], f)).count();
    let all: Vec<&Seen> = idx.iter().flat_map(|&i| &per[i]).collect();
    let chars = all.iter().map(|s| s.chars).sum::<usize>() / all.len().max(1);
    let rich: Vec<&&Seen> = all.iter().filter(|s| s.rich()).collect();
    let bytes = rich.iter().map(|s| s.rich_bytes).sum::<usize>() / rich.len().max(1);
    let checked = idx.iter().filter(|&&i| CASES[i].check_numbers).count();
    let invented = idx
        .iter()
        .filter(|&&i| CASES[i].check_numbers && majority(&per[i], |s| !s.invented.is_empty()))
        .count();
    println!(
        "  {label}: {n} q | table {}/{n} | chart/diagram/widget/tag {}/{n} | any drawing {}/{n} | mean chars {chars} | mean drawn-block bytes {bytes} | invented numbers {invented}/{checked}",
        count(&|s| s.table),
        count(&Seen::rich),
        count(&Seen::drawn),
    );
}

async fn measure(client: &Arc<OpenAi>, name: &str, note: String) {
    let system = format!("{}\n\n{note}", crate::words::WORK_RULES);
    let sem = Arc::new(Semaphore::new(4));
    let mut jobs = Vec::new();
    for (qi, case) in CASES.iter().enumerate() {
        for run in 0..RUNS {
            let (c, s, sem) = (client.clone(), system.clone(), sem.clone());
            jobs.push((
                qi,
                run,
                tokio::spawn(async move {
                    let _p = sem.acquire_owned().await.expect("sem");
                    ask(c, s, case).await
                }),
            ));
        }
    }
    let mut per: Vec<Vec<Seen>> = vec![Vec::new(); CASES.len()];
    let mut dump = String::new();
    for (qi, run, j) in jobs {
        let answer = j.await.expect("join");
        assert!(!answer.contains("[ERROR"), "q{qi}: {answer}");
        let c = &CASES[qi];
        let given = format!("{} {}", c.question, c.tool.map_or("", |t| t.1));
        per[qi].push(judge(&given, &answer));
        dump.push_str(&format!("\n===== q{qi} run{run} =====\n{answer}\n"));
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/render-eval");
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(dir.join(format!("{name}.txt")), dump).expect("write");

    println!("=== {name}");
    for (qi, runs) in per.iter().enumerate() {
        let n = |f: &dyn Fn(&Seen) -> bool| runs.iter().filter(|s| f(s)).count();
        let inv: std::collections::BTreeSet<&String> =
            runs.iter().flat_map(|s| &s.invented).collect();
        println!(
            "q{qi:02} {:?} table {} chart {} diagram {} widget {} tag {} chars {:?} invented {inv:?}",
            CASES[qi].group,
            n(&|s| s.table),
            n(&|s| s.chart),
            n(&|s| s.diagram),
            n(&|s| s.widget),
            n(&|s| s.ab_tag),
            runs.iter().map(|s| s.chars).collect::<Vec<_>>(),
        );
    }
    summarize("OLD 12 (given)", &per, |i, c| {
        i < 12 && c.group == Group::Given
    });
    summarize("OLD 12 (plain)", &per, |i, c| {
        i < 12 && c.group == Group::Plain
    });
    summarize("FREE 12", &per, |_, c| c.group == Group::Free);
    summarize("TOOL 4", &per, |_, c| c.group == Group::Tool);
    summarize("PLAIN 4 new", &per, |i, c| {
        i >= 12 && c.group == Group::Plain
    });
    println!("SUMMARY-END {name}");
}

#[tokio::test]
#[ignore = "real husky, by hand: the 「顯示方式」 note before and after a change"]
async fn eval_render_note_draws_when_there_is_something_to_draw() {
    let h = Husky::load().expect("husky.url and husky.key");
    let client = Arc::new(
        OpenAi::new(&h.url, Some(h.key), Timeouts::default(), Backoff::default()).expect("client"),
    );
    for (name, intro) in CANDIDATES {
        let note = match intro {
            Some(i) => format!("{i}{}", tail()),
            None => super::RENDER_NOTE.to_owned(),
        };
        measure(&client, name, note).await;
    }
}
