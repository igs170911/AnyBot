//! Does a real model, after a piece of work, tell the person the result in plain
//! words: the facts kept, no names of the inside, no words of the trade, nothing
//! that reads as code? Run by hand with husky when the rules about answers in
//! `words::WORK_RULES` change:
//! `cargo test -p anybot-agent eval_plain_words -- --ignored --nocapture`.
//! Not named `real_`: a measurement of 30 model calls for each wording, like
//! `render_eval_tests.rs`. Every wording in `CANDIDATES` gets the same cases
//! (`plain_eval_cases_tests.rs`), each three times (no temperature knob here),
//! the majority counts. The judging rules are fixed (`plain_eval_judge_tests.rs`):
//! change the prompt, never those.

use std::collections::BTreeSet;
use std::sync::Arc;

use anybot_provider::husky::Husky;
use anybot_provider::{
    Backoff, DoneReason, Event, Message, OpenAi, Part, Request, Role, Thinking, Timeouts,
};
use tokio::sync::Semaphore;

use super::plain_eval_cases_tests::{CASES, Case};
use super::plain_eval_judge_tests::{Said, judge};

const RUNS: usize = 3;

/// An earlier wording: the two rules about answers that end `WORK_RULES`, and
/// the 「顯示方式」 note up to its list of drawings.
struct Old {
    rules: &'static str,
    intro: &'static str,
}

/// Up to 12-31: answers were told to unfold with pictures.
const UNFOLD: Old = Old {
    rules: "- 查做過的事用 activity_search 並標時間;回答不提工具、函式、參數的名字.\n\
- 先講結果再圖文並茂展開重點與實例;用使用者語言(繁體中文、不用簡體字)、不用 emoji.",
    intro: "【顯示方式】預設圖形化為主,圖文穿插,忌純文字牆:先結論+視覺總覽,再 ## 分節、> [!TIP]/[!NOTE]/[!WARNING].不要用 ASCII;簡答、純文字要求不畫;只用真資料.下一步/待選→文末```next(≤3),每行寫可照做的答案,勿反問.",
};

/// 01-02: the conclusion and little else, nothing yet about plain words.
const CONCLUSION: Old = Old {
    rules: "- 查做過的事用 activity_search 並標時間;回答不提工具、函式、參數的名字.\n\
- 只講結論和必要重點,不鋪陳、不重複、不報過程,他要才展開;用使用者語言(繁體中文、不用簡體字)、不用 emoji.",
    intro: "【顯示方式】第一句就是結論.圖比文字好懂才畫;要報告或詳解才 ## 分節、> [!TIP]/[!NOTE]/[!WARNING].不要用 ASCII;只用真資料.下一步/待選→文末```next(≤3),每行寫可照做的答案,勿反問.",
};

/// (name, wording); `None` is what `words.rs` and `prompt.rs` say now.
const CANDIDATES: &[(&str, Option<&Old>)] = &[
    ("12-31", Some(&UNFOLD)),
    ("01-02", Some(&CONCLUSION)),
    ("now", None),
];

/// `WORK_RULES` up to its two rules about answers, the same for every wording.
fn head() -> &'static str {
    let r = crate::words::WORK_RULES;
    &r[..r.find("- 查做過的事").unwrap_or(r.len())]
}

/// The note from its list of drawings on, the same for every wording.
fn drawings() -> &'static str {
    let n = super::RENDER_NOTE;
    &n[n.find("比較→表").unwrap_or(0)..]
}

fn system(old: Option<&Old>) -> String {
    match old {
        Some(o) => format!("{}{}\n\n{}{}", head(), o.rules, o.intro, drawings()),
        None => format!("{}\n\n{}", crate::words::WORK_RULES, super::RENDER_NOTE),
    }
}

/// The request, then each call with its result: the model's next words are its report.
fn messages(system: &str, case: &Case) -> Vec<Message> {
    let m = |role, content| Message { role, content };
    let mut out = vec![
        m(Role::System, vec![Part::Text(system.to_owned())]),
        m(Role::User, vec![Part::Text(case.asked.to_owned())]),
    ];
    for (i, s) in case.steps.iter().enumerate() {
        let id = format!("c{i}");
        out.push(m(
            Role::Assistant,
            vec![Part::ToolUse {
                id: id.clone(),
                name: s.tool.to_owned(),
                args_json: s.args.to_owned(),
            }],
        ));
        out.push(m(
            Role::User,
            vec![Part::ToolResult {
                id,
                content: s.result.to_owned(),
                is_error: s.result.starts_with("error"),
            }],
        ));
    }
    out
}

/// Why what came back is no report of the work, if it is none. Judged as one it
/// would pass for a short answer with nothing of the inside in it.
fn no_report(text: &str, called: bool, cut: bool) -> Option<&'static str> {
    if called {
        Some("asked for one more call")
    } else if cut {
        Some("cut at the length limit")
    } else if text.trim().is_empty() {
        Some("wrote nothing")
    } else {
        None
    }
}

/// What the model wrote, and why that is no report when it is none.
async fn ask(
    client: Arc<OpenAi>,
    system: String,
    case: &'static Case,
) -> (String, Option<&'static str>) {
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
    let (mut called, mut cut) = (false, false);
    while let Some(ev) = rx.recv().await {
        match ev {
            Event::TextDelta { text: t } => text.push_str(&t),
            Event::Error { message, .. } => text.push_str(&format!("[ERROR {message}]")),
            Event::ToolCall { .. } => called = true,
            Event::Done { reason } => {
                called |= reason == DoneReason::ToolCalls;
                cut |= reason == DoneReason::Length;
            }
            _ => {}
        }
    }
    let why = no_report(&text, called, cut);
    (text, why)
}

/// `total / count` with two decimals, in whole-number steps.
fn mean(total: usize, count: usize) -> String {
    let hundredths = total * 100 / count.max(1);
    format!("{}.{:02}", hundredths / 100, hundredths % 100)
}

fn report(name: &str, per: &[Vec<Said>]) {
    println!("=== {name}");
    for (ci, runs) in per.iter().enumerate() {
        let leaked: BTreeSet<&str> = runs.iter().flat_map(|s| s.leaked.iter().copied()).collect();
        let trade: BTreeSet<&str> = runs.iter().flat_map(|s| s.trade.iter().copied()).collect();
        println!(
            "case {ci:02} kept {}/{} chars {:?} code {:?} leaked {leaked:?} trade {trade:?}",
            runs.iter().filter(|s| s.kept).count(),
            runs.len(),
            runs.iter().map(|s| s.chars).collect::<Vec<_>>(),
            runs.iter().map(|s| s.code).collect::<Vec<_>>(),
        );
    }
    println!("  {name}: {}", summary(per));
    println!("SUMMARY-END {name}");
}

/// The line of numbers for one wording. A run that gave no report (`no_report`;
/// it has no length here) is counted apart and left out of every other figure:
/// the majority of a case is taken among the runs that did report.
fn summary(per: &[Vec<Said>]) -> String {
    let n = per.len();
    let most = |f: &dyn Fn(&Said) -> bool| {
        per.iter()
            .filter(|runs| {
                let said: Vec<&Said> = runs.iter().filter(|s| s.chars > 0).collect();
                said.iter().filter(|s| f(s)).count() * 2 > said.len()
            })
            .count()
    };
    let (all, silent): (Vec<&Said>, Vec<&Said>) = per.iter().flatten().partition(|s| s.chars > 0);
    let each = |f: &dyn Fn(&Said) -> usize| mean(all.iter().map(|s| f(s)).sum(), all.len());
    format!(
        "facts kept {}/{n} | names of the inside let out {}/{n} | per answer: names {} trade words {} code-like {} chars {} | no report {}",
        most(&|s| s.kept),
        most(&|s| !s.leaked.is_empty()),
        each(&|s| s.leaked.len()),
        each(&|s| s.trade.len()),
        each(&|s| s.code),
        each(&|s| s.chars),
        silent.len(),
    )
}

async fn measure(client: &Arc<OpenAi>, name: &str, system: String) {
    let sem = Arc::new(Semaphore::new(4));
    let mut jobs = Vec::new();
    for (ci, case) in CASES.iter().enumerate() {
        for run in 0..RUNS {
            let (c, s, sem) = (client.clone(), system.clone(), sem.clone());
            jobs.push((
                ci,
                run,
                tokio::spawn(async move {
                    let _p = sem.acquire_owned().await.expect("sem");
                    ask(c, s, case).await
                }),
            ));
        }
    }
    let mut per: Vec<Vec<Said>> = vec![Vec::new(); CASES.len()];
    let mut dump = String::new();
    for (ci, run, j) in jobs {
        let (answer, why) = j.await.expect("join");
        assert!(!answer.contains("[ERROR"), "case {ci}: {answer}");
        let note = why.map_or(String::new(), |w| format!("[NO REPORT: {w}]\n"));
        // no report: nothing of it is judged
        per[ci].push(why.map_or_else(|| judge(&CASES[ci], &answer), |_| Said::default()));
        dump.push_str(&format!(
            "\n===== case {ci} run {run} =====\n{note}{answer}\n"
        ));
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/plain-eval");
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(dir.join(format!("{name}.txt")), dump).expect("write");
    report(name, &per);
}

#[tokio::test]
#[ignore = "real husky, by hand: the rules about answers before and after a change"]
async fn eval_plain_words_after_a_piece_of_work() {
    let h = Husky::load().expect("husky.url and husky.key");
    let client = Arc::new(
        OpenAi::new(&h.url, Some(h.key), Timeouts::default(), Backoff::default()).expect("client"),
    );
    for (name, old) in CANDIDATES {
        measure(&client, name, system(*old)).await;
    }
}

#[test]
fn an_earlier_wording_differs_only_in_the_rules_about_answers() {
    // the cuts are where they are meant to be, in the text as it is now
    assert!(head().ends_with(".\n"), "{}", head());
    assert!(crate::words::WORK_RULES[head().len()..].starts_with("- 查做過的事"));
    assert!(drawings().starts_with("比較→表"));
    for (name, old) in CANDIDATES {
        if let Some(o) = old {
            assert!(o.rules.starts_with("- 查做過的事"), "{name}");
            assert!(o.intro.starts_with("【顯示方式】"), "{name}");
            assert_eq!(o.rules.lines().count(), 2, "{name}");
        }
    }
    // what is cut off `WORK_RULES` and put back differs in exactly those two rules: a rule
    // added after them would be in "now" alone and pass for an effect of the wording
    assert_eq!(crate::words::WORK_RULES[head().len()..].lines().count(), 2);
    // the wording of 01-02 has no rule about plain words, the one now has
    assert!(!system(Some(&CONCLUSION)).contains("白話"));
    assert!(system(None).contains("說白話,不用術語"));
}

#[test]
fn a_mean_has_two_decimals_and_nothing_divides_by_zero() {
    assert_eq!(mean(7, 2), "3.50");
    assert_eq!(mean(1, 3), "0.33");
    assert_eq!(mean(0, 0), "0.00");
}

#[test]
fn a_run_with_no_report_is_counted_apart_and_left_out_of_every_figure() {
    let said = |chars: usize, kept: bool, leaked: &[&'static str]| Said {
        kept,
        leaked: leaked.to_vec(),
        chars,
        ..Said::default()
    };
    // one case: two reports, one of them lets a name out, and one run with no report
    let per = vec![vec![
        said(10, true, &[]),
        said(30, true, &["browser"]),
        Said::default(),
    ]];
    assert_eq!(
        summary(&per),
        "facts kept 1/1 | names of the inside let out 0/1 | per answer: names 0.50 trade words 0.00 code-like 0.00 chars 20.00 | no report 1"
    );
    // the majority is taken among the runs that reported: one good report of three runs counts
    let per = vec![vec![said(10, true, &[]), Said::default(), Said::default()]];
    assert!(
        summary(&per).starts_with("facts kept 1/1 |"),
        "{}",
        summary(&per)
    );
    assert!(
        summary(&per).ends_with("| no report 2"),
        "{}",
        summary(&per)
    );
    // and a case where nothing reported keeps no fact
    assert!(summary(&[vec![Said::default()]]).starts_with("facts kept 0/1 |"));
}

#[test]
fn what_is_empty_cut_or_asks_for_a_call_is_no_report() {
    assert_eq!(no_report("設好了。", false, false), None);
    assert_eq!(no_report(" \n", false, false), Some("wrote nothing"));
    assert_eq!(
        no_report("寫到一半", false, true),
        Some("cut at the length limit")
    );
    assert_eq!(
        no_report("我換個方式再查", true, false),
        Some("asked for one more call")
    );
}

/// Without husky: the model reads the request, each call with what came back,
/// and nothing after the last result, so its next words are the report.
#[test]
fn the_report_is_what_the_model_says_after_the_last_result() {
    let case = &CASES[0];
    let m = messages("sys", case);
    assert_eq!(m.len(), 2 + case.steps.len() * 2);
    assert!(matches!(m.first().map(|f| f.role), Some(Role::System)));
    assert!(
        matches!(m.get(2).and_then(|c| c.content.first()), Some(Part::ToolUse { name, .. }) if name == "browser")
    );
    assert!(matches!(m.last().map(|l| l.role), Some(Role::User)));
    assert!(matches!(
        m.last().and_then(|l| l.content.first()),
        Some(Part::ToolResult {
            is_error: false,
            ..
        })
    ));
    // a call that failed says so
    let failed = messages("sys", &CASES[3]);
    assert!(matches!(
        failed.last().and_then(|l| l.content.first()),
        Some(Part::ToolResult { is_error: true, .. })
    ));
}
