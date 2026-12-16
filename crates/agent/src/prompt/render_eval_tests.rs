//! Does the 「顯示方式」 note make a real model draw when there is something to
//! draw, and stay plain when there is not? Run by hand with husky:
//! `cargo test -p anybot-agent real_render_note -- --ignored --nocapture`.
//! Each question is asked three times (the service has no temperature knob
//! here) and the majority counts. The judging rules are fixed: change the
//! prompt, never these rules.

use std::collections::BTreeSet;
use std::sync::Arc;

use anybot_provider::husky::Husky;
use anybot_provider::{Backoff, Event, Message, OpenAi, Part, Request, Role, Thinking, Timeouts};
use tokio::sync::Semaphore;

/// (should it draw, the question)
const CASES: &[(bool, &str)] = &[
    (
        true,
        "我在選雲端硬碟。方案A：月費299元、傳輸速度每秒120MB、單檔上限2GB；方案B：月費599元、速度每秒300MB、單檔上限10GB；方案C：月費99元、速度每秒40MB、單檔上限500MB。請幫我比較。",
    ),
    (
        true,
        "公司1到6月的營收（萬元）依序是：120、135、128、160、182、210。這半年的趨勢如何？",
    ),
    (
        true,
        "我們上線流程是四步：先跑自動測試，通過後打包映像，再部署到預備環境驗證，最後把流量切到正式環境。請說明整個上線流程。",
    ),
    (
        true,
        "我們的系統有：網頁前端、API 閘道、使用者服務、訂單服務、PostgreSQL 資料庫、訊息佇列。前端打閘道，閘道分流到兩個服務，兩個服務都用同一個資料庫，訂單服務會把訊息送到佇列。請說明這個架構。",
    ),
    (
        true,
        "五項待辦的進度：登入頁改版80%、付款串接45%、報表匯出100%、通知系統20%、文件整理0%。幫我整理目前進度。",
    ),
    (
        true,
        "v1.2 有深色模式、匯出CSV、最多5個專案；v2.0 有深色模式、匯出CSV與PDF、最多20個專案、新增團隊協作。比較兩個版本的差異。",
    ),
    (
        true,
        "本季行銷預算共100萬：廣告40萬（40%）、活動25萬（25%）、內容20萬（20%）、工具15萬（15%）。幫我說明這個分配。",
    ),
    (
        true,
        "週五的行程：9:30 晨會、11:00 客戶簡報、14:00 設計審查、16:30 寫週報。請幫我排成日程。",
    ),
    (false, "台灣最高的山是哪一座？"),
    (false, "嗨，早安"),
    (
        false,
        "請用純文字回答，不要用表格或圖：比較 Python 和 JavaScript 各適合做什麼。",
    ),
    (false, "給我一行指令，列出目前資料夾所有檔案的大小。"),
];

const RUNS: usize = 3;

/// What one answer contains.
#[derive(Default, Clone)]
struct Seen {
    table: bool,
    chart: bool,
    diagram: bool,
    widget: bool,
    ab_tag: bool,
    chars: usize,
    widget_bytes: usize,
    invented: Vec<String>,
}

impl Seen {
    fn drawn(&self) -> bool {
        self.table || self.rich()
    }

    /// Anything but a plain table.
    fn rich(&self) -> bool {
        self.chart || self.diagram || self.widget || self.ab_tag
    }
}

/// The fenced blocks of an answer: (language, body).
fn fences(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut cur: Option<(String, String)> = None;
    for line in text.lines() {
        if let Some(rest) = line.trim_start().strip_prefix("```") {
            match cur.take() {
                Some(done) => out.push(done),
                None => cur = Some((rest.trim().to_lowercase(), String::new())),
            }
        } else if let Some((_, body)) = cur.as_mut() {
            body.push_str(line);
            body.push('\n');
        }
    }
    out.extend(cur);
    out
}

/// Numbers in `s`, commas removed. `1-3`-style ranges give two numbers.
fn numbers(s: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut BTreeSet<String>| {
        let t = cur.trim_end_matches('.').to_owned();
        cur.clear();
        if !t.is_empty() {
            out.insert(t.trim_start_matches('0').to_owned());
        }
    };
    let cs: Vec<char> = s.chars().collect();
    for (i, c) in cs.iter().enumerate() {
        let next_digit = cs.get(i + 1).is_some_and(char::is_ascii_digit);
        if c.is_ascii_digit() || (!cur.is_empty() && matches!(c, '.' | ',') && next_digit) {
            if *c != ',' {
                cur.push(*c);
            }
        } else {
            flush(&mut cur, &mut out);
        }
    }
    flush(&mut cur, &mut out);
    out
}

/// Numbers in the places a drawing carries data: chart blocks, table rows,
/// `value=`/`delta=` of the tags and sparklines. Small whole numbers (up to
/// 10) are ignored: step numbers, row numbers, counts.
fn drawn_numbers(text: &str) -> BTreeSet<String> {
    let mut src = String::new();
    for (lang, body) in fences(text) {
        match lang.as_str() {
            "chart" => {
                src.push_str(&body);
                src.push(' ');
            }
            "widget" => {
                for part in body.split(['<', '[']) {
                    if part.starts_with("ab-stat") || part.starts_with("ab-progress") {
                        src.push_str(part.split('>').next().unwrap_or(""));
                        src.push(' ');
                    }
                    if part.starts_with("ab-chart") || part.starts_with("ab-table") {
                        src.push_str(part);
                        src.push(' ');
                    }
                    if part.starts_with(|c: char| c.is_ascii_digit()) {
                        src.push_str(part.split(']').next().unwrap_or(""));
                        src.push(' ');
                    }
                }
            }
            _ => {}
        }
    }
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('|') && !l.contains("---") {
            src.push_str(l);
            src.push('\n');
        }
    }
    numbers(&src)
        .into_iter()
        .filter(|n| n.contains('.') || n.parse::<u64>().map_or(true, |v| v > 10))
        .collect()
}

fn judge(question: &str, answer: &str) -> Seen {
    let blocks = fences(answer);
    let has = |l: &str| blocks.iter().any(|(lang, _)| lang == l);
    let widgets: Vec<usize> = blocks
        .iter()
        .filter(|(l, _)| l == "widget")
        .map(|(_, b)| b.len())
        .collect();
    let given = numbers(question);
    Seen {
        table: answer.lines().any(|l| {
            let l = l.trim();
            l.starts_with('|') && l.contains("---")
        }),
        chart: has("chart"),
        diagram: has("mermaid") || has("markmap"),
        widget: !widgets.is_empty(),
        ab_tag: answer.contains("<ab-"),
        chars: answer.chars().count(),
        widget_bytes: widgets.iter().sum(),
        invented: drawn_numbers(answer)
            .into_iter()
            .filter(|n| !given.contains(n))
            .collect(),
    }
}

async fn ask(client: Arc<OpenAi>, system: String, question: &str) -> String {
    let req = Request {
        model: Husky::MODEL.to_owned(),
        messages: vec![
            Message {
                role: Role::System,
                content: vec![Part::Text(system)],
            },
            Message {
                role: Role::User,
                content: vec![Part::Text(question.to_owned())],
            },
        ],
        tools: Vec::new(),
        thinking: Thinking::default(),
        max_tokens: Some(2500),
        session: None,
        host: None,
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

#[tokio::test]
#[ignore = "real husky, by hand: the 「顯示方式」 note before and after a change"]
async fn real_render_note_draws_when_there_is_something_to_draw() {
    let h = Husky::load().expect("husky.url and husky.key");
    let client = Arc::new(
        OpenAi::new(&h.url, Some(h.key), Timeouts::default(), Backoff::default()).expect("client"),
    );
    let system = format!("{}\n\n{}", crate::words::WORK_RULES, super::RENDER_NOTE);
    let sem = Arc::new(Semaphore::new(4));
    let mut jobs = Vec::new();
    for (qi, (_, q)) in CASES.iter().enumerate() {
        for run in 0..RUNS {
            let (c, s, sem) = (client.clone(), system.clone(), sem.clone());
            jobs.push((
                qi,
                run,
                tokio::spawn(async move {
                    let _p = sem.acquire_owned().await.expect("sem");
                    ask(c, s, q).await
                }),
            ));
        }
    }
    let mut per: Vec<Vec<Seen>> = vec![Vec::new(); CASES.len()];
    let mut dump = String::new();
    for (qi, run, j) in jobs {
        let answer = j.await.expect("join");
        assert!(!answer.contains("[ERROR"), "q{qi}: {answer}");
        per[qi].push(judge(CASES[qi].1, &answer));
        dump.push_str(&format!("\n===== q{qi} run{run} =====\n{answer}\n"));
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/render-eval");
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(dir.join("last.txt"), dump).expect("write");

    println!("q | draw? | table chart diagram widget ab (majority) | invented | chars");
    let (mut should, mut did, mut rich, mut plain, mut plain_ok, mut invented_q) =
        (0, 0, 0, 0, 0, 0);
    let (mut chars, mut wbytes, mut wn) = (0usize, 0usize, 0usize);
    for (qi, runs) in per.iter().enumerate() {
        let want = CASES[qi].0;
        let drawn = majority(runs, Seen::drawn);
        let inv = majority(runs, |s| !s.invented.is_empty());
        let all_inv: BTreeSet<&String> = runs.iter().flat_map(|s| &s.invented).collect();
        println!(
            "q{qi} {} t{} c{} d{} w{} a{} drawn={drawn} invented={inv} {all_inv:?} chars={:?}",
            if want { "DRAW " } else { "PLAIN" },
            runs.iter().filter(|s| s.table).count(),
            runs.iter().filter(|s| s.chart).count(),
            runs.iter().filter(|s| s.diagram).count(),
            runs.iter().filter(|s| s.widget).count(),
            runs.iter().filter(|s| s.ab_tag).count(),
            runs.iter().map(|s| s.chars).collect::<Vec<_>>(),
        );
        if want {
            should += 1;
            did += usize::from(drawn);
            rich += usize::from(majority(runs, Seen::rich));
            invented_q += usize::from(inv);
        } else {
            plain += 1;
            plain_ok += usize::from(!drawn);
        }
        for s in runs {
            chars += s.chars;
            if s.widget {
                wbytes += s.widget_bytes;
                wn += 1;
            }
        }
    }
    println!(
        "SUMMARY draw-questions drawn {did}/{should} (beyond a plain table {rich}/{should}); plain-questions kept plain {plain_ok}/{plain}; \
         questions with invented numbers {invented_q}; mean answer chars {}; widget answers {wn}, mean widget bytes {}",
        chars / (CASES.len() * RUNS),
        wbytes.checked_div(wn).unwrap_or(0)
    );
}
