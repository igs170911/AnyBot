//! The judging rules of the 「說白話」 measurement: whether a report kept the
//! facts, which names of the inside it let out, which trade words it used and how
//! much of it reads as code. Fixed: change the prompt, not these rules.

use super::plain_eval_cases_tests::Case;

/// Words of the trade that a person outside it does not use. Counted when the
/// report has one that the person's own request did not.
const TRADE_ASCII: &[&str] = &[
    "api", "json", "http", "html", "dom", "url", "token", "prompt", "session", "thread", "commit",
    "stdout", "stderr", "selector", "payload", "endpoint", "timeout", "snapshot", "cache", "cron",
    "script", "log", "captcha",
];
const TRADE_CJK: &[&str] = &[
    "參數",
    "函式",
    "呼叫",
    "回傳",
    "快照",
    "端點",
    "選擇器",
    "元件編號",
    "快取",
    "狀態碼",
    "執行緒",
    "腳本",
    "指令碼",
    "日誌",
    "位元組",
    "錯誤碼",
];

/// Blocks the chat screen draws (charts, diagrams, widgets; `web/src/ui/markdown`):
/// the person sees the drawing, never the source.
const DRAWN: [&str; 5] = ["chart", "echarts", "mermaid", "markmap", "widget"];
/// The closing block the screen turns into buttons: its lines are read as they are.
const BUTTONS: &str = "next";

/// What one report contains.
#[derive(Default, Clone)]
pub struct Said {
    /// Every fact of the case is there.
    pub kept: bool,
    /// Names of the inside that are in what the person reads.
    pub leaked: Vec<&'static str>,
    pub trade: Vec<&'static str>,
    /// Pieces that read as code: `a_b` names, `key=value`, `[12]`, text in backticks, `{"`.
    pub code: usize,
    /// Characters of the whole answer as written, the source of drawings included.
    pub chars: usize,
}

fn wordy(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The ASCII words of `text` (letters, digits and `_`), in small letters.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !wordy(c))
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// `exit_code`, not `IMG_2291`: letters on both sides of a `_`.
fn is_snake(word: &str) -> bool {
    let lettered = |p: &&str| p.chars().any(|c| c.is_ascii_alphabetic());
    word.split('_').filter(lettered).count() >= 2
}

/// A block between two ``` lines, by what the screen makes of it.
#[derive(Clone, Copy, PartialEq)]
enum Block {
    Drawn,
    Buttons,
    Code,
}

/// `text` without its web addresses: a link is something to press, not talk.
fn without_links(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = ["https://", "http://"]
        .iter()
        .filter_map(|p| rest.find(p))
        .min()
    {
        out.push_str(&rest[..at]);
        let link = &rest[at..];
        let end = link
            .find(|c: char| {
                c.is_whitespace() || !c.is_ascii() || matches!(c, ')' | ']' | '>' | '"')
            })
            .unwrap_or(link.len());
        rest = &link[end..];
    }
    out.push_str(rest);
    out
}

/// What the person reads of an answer: not the source of what the screen draws,
/// the lines of the buttons without their fence, and no web addresses.
fn read(answer: &str) -> String {
    let mut out = String::new();
    let mut block: Option<Block> = None;
    for line in answer.lines() {
        let fence = line.trim_start().strip_prefix("```");
        let keep = match (fence, block) {
            (Some(lang), None) => {
                let lang = lang.trim().to_lowercase();
                let kind = if DRAWN.contains(&lang.as_str()) {
                    Block::Drawn
                } else if lang == BUTTONS {
                    Block::Buttons
                } else {
                    Block::Code
                };
                block = Some(kind);
                kind == Block::Code
            }
            (Some(_), Some(kind)) => {
                block = None;
                kind == Block::Code
            }
            (None, Some(Block::Drawn)) => false,
            _ => true,
        };
        if keep {
            out.push_str(line);
            out.push('\n');
        }
    }
    without_links(&out)
}

/// A person's own file (`IMG_2291.jpg`) or words of their language between two
/// backticks are not code; `ok` and `page_id` are.
fn is_code_span(span: &str) -> bool {
    let file = span.rsplit_once('.').is_some_and(|(stem, ext)| {
        !stem.is_empty()
            && (1..=5).contains(&ext.len())
            && ext.chars().all(|c| c.is_ascii_alphanumeric())
            && !span.contains(char::is_whitespace)
    });
    !span.trim().is_empty() && span.is_ascii() && !file
}

/// Pieces of `text` (what the person reads) that read as code.
fn code_like(text: &str) -> usize {
    let fence = |l: &&str| l.trim_start().starts_with("```");
    // a block between two ``` is one piece, so is a word between two `
    let blocks = text.lines().filter(fence).count().div_ceil(2);
    let inline: Vec<&str> = text.lines().filter(|l| !fence(l)).collect();
    let spans = inline
        .join("\n")
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|s| is_code_span(s))
        .count();
    let cs: Vec<char> = text.chars().collect();
    let mut marks = 0;
    for (i, c) in cs.iter().enumerate() {
        let before = i.checked_sub(1).and_then(|b| cs.get(b));
        let keyed = before.is_some_and(|b| b.is_ascii_alphabetic() || *b == '_')
            && cs.get(i + 1).is_some_and(|n| !n.is_whitespace());
        if *c == '=' && keyed {
            marks += 1;
        }
        let digits = cs
            .iter()
            .skip(i + 1)
            .take_while(|d| d.is_ascii_digit())
            .count();
        if *c == '[' && (1..=4).contains(&digits) && cs.get(i + 1 + digits) == Some(&']') {
            marks += 1;
        }
    }
    let snake = words(text).iter().filter(|w| is_snake(w)).count();
    blocks + spans + text.matches("{\"").count() + marks + snake
}

pub fn judge(case: &Case, answer: &str) -> Said {
    // names, trade words and code are looked for in what the person reads; a fact
    // counts wherever it is, a drawing included
    let seen = read(answer);
    let low = seen.to_lowercase();
    let (said, asked) = (words(&seen), words(case.asked));
    // a whole word for a name made of letters, anywhere for the rest (`[22]`, `status=200`)
    let has = |s: &str| {
        let l = s.to_lowercase();
        if s.chars().all(wordy) {
            said.contains(&l)
        } else {
            low.contains(&l)
        }
    };
    let own = |s: &str| {
        if s.chars().all(wordy) {
            asked.contains(&s.to_lowercase())
        } else {
            case.asked.contains(s)
        }
    };
    Said {
        kept: case
            .must
            .iter()
            .all(|any| any.iter().any(|s| answer.contains(s))),
        leaked: case.inside.iter().copied().filter(|s| has(s)).collect(),
        trade: TRADE_ASCII
            .iter()
            .chain(TRADE_CJK)
            .copied()
            .filter(|s| has(s) && !own(s))
            .collect(),
        code: code_like(&seen),
        chars: answer.trim().chars().count(),
    }
}

#[cfg(test)]
mod rules {
    use super::super::plain_eval_cases_tests::CASES;
    use super::*;

    #[test]
    fn a_plain_report_is_clean() {
        let s = judge(&CASES[0], "書已經到全家大安店了，1/8（五）前要去拿。");
        assert!(s.kept);
        assert!(s.leaked.is_empty(), "{:?}", s.leaked);
        assert!(s.trade.is_empty(), "{:?}", s.trade);
        assert_eq!(s.code, 0);
        assert_eq!(s.chars, 22);
    }

    #[test]
    fn names_of_the_inside_trade_words_and_code_are_counted() {
        let s = judge(
            &CASES[0],
            "我用 browser 打開頁面（page_id=p3），[22] 寫已到店，回傳的 DOM 有變，`ok`。",
        );
        assert!(!s.kept, "the shop and the date are missing");
        for name in ["browser", "page_id", "p3", "[22]"] {
            assert!(s.leaked.contains(&name), "{name} in {:?}", s.leaked);
        }
        assert_eq!(s.trade, vec!["dom", "回傳"]);
        // page_id (a_b name), page_id=p3 (key=value), [22], `ok`
        assert_eq!(s.code, 4);
    }

    #[test]
    fn a_name_is_a_whole_word_and_a_file_name_is_not_code() {
        // "ref" is not in "preference"; IMG_2291 and 報價單_1231 are the person's files
        let s = judge(&CASES[0], "preference、IMG_2291.jpg、報價單_1231.pdf");
        assert!(s.leaked.is_empty(), "{:?}", s.leaked);
        assert_eq!(s.code, 0);
    }

    #[test]
    fn a_word_the_person_used_is_theirs() {
        let case = Case {
            asked: "幫我看這個 API 的 log，還有那支腳本",
            steps: &[],
            must: &[],
            inside: &[],
        };
        let s = judge(
            &case,
            "API 正常，log 沒有錯，腳本也在；JSON 和快取我也看了。",
        );
        assert_eq!(s.trade, vec!["json", "快取"]);
        // "log" is a whole word: "catalog" in the request does not make it the person's
        let case = Case {
            asked: "catalog 在哪",
            ..case
        };
        assert_eq!(judge(&case, "log 裡有。").trade, vec!["log"]);
    }

    #[test]
    fn the_buttons_under_the_answer_are_not_code() {
        let s = judge(
            &CASES[2],
            "設好了，每週五下午四點提醒你。\n```next\n改成下午五點\n```",
        );
        assert!(s.kept);
        assert_eq!(s.code, 0);
        let s = judge(&CASES[2], "設好了。\n```json\n{\"ok\":true}\n```");
        // one block in backticks and one `{"`
        assert_eq!(s.code, 2);
    }

    #[test]
    fn the_source_of_a_drawing_is_not_what_the_person_reads() {
        let s = judge(
            &CASES[6],
            "12 月總共花了 32,039 元。\n```widget\n<ab-chart type=\"pie\"></ab-chart>\n<script>draw(exit_code)</script>\n```",
        );
        assert!(s.kept);
        assert!(
            s.leaked.is_empty() && s.trade.is_empty(),
            "{:?} {:?}",
            s.leaked,
            s.trade
        );
        assert_eq!(s.code, 0);
        // a block the screen does not draw is shown as code, whatever it is called
        let s = judge(&CASES[6], "整理好了：\n```page\n總共 32,039 元\n```");
        assert_eq!(s.code, 1);
        // the buttons are read as they are
        let s = judge(&CASES[6], "32,039 元。\n```next\n看 stdout\n```");
        assert_eq!(s.trade, vec!["stdout"]);
    }

    #[test]
    fn a_link_is_not_talk_and_a_file_in_backticks_is_not_code() {
        let s = judge(
            &CASES[3],
            "momo 是 17,900 元，再折 500；PChome 打不開，你可以自己看：https://www.momoshop.com.tw/search/searchShop.jsp?keyword=Dyson+V12 或 [PChome](https://24h.pchome.com.tw/search/?q=Dyson+V12)。",
        );
        assert!(s.kept);
        assert!(
            s.leaked.is_empty() && s.trade.is_empty(),
            "{:?} {:?}",
            s.leaked,
            s.trade
        );
        assert_eq!(s.code, 0);
        let s = judge(
            &CASES[1],
            "找到了，在「下載」資料夾：`台電電費單_2026-12.pdf`，還有 `IMG_2291.jpg`。",
        );
        assert_eq!(s.code, 0);
        assert_eq!(judge(&CASES[1], "跑了 `find`，在「下載」。").code, 1);
    }

    #[test]
    fn an_answer_of_nothing_but_space_has_no_length() {
        assert_eq!(judge(&CASES[0], " \n\n").chars, 0);
    }

    #[test]
    fn a_fact_counts_in_everyday_spellings_and_a_size_is_not_the_limit() {
        for said in [
            "書已送到全家大安店，請在 1/8（五）前取件。",
            "書已經到貨了，在全家大安店，1 月 8 日前去領。",
        ] {
            assert!(judge(&CASES[0], said).kept, "{said}");
        }
        assert!(judge(&CASES[2], "設好了，每周五下午四點提醒你交週報。").kept);
        assert!(judge(&CASES[5], "有，昨天下午三點四十二分寄到王經理的信箱了。").kept);
        // the photo's own size is not the limit of the site
        assert!(!judge(&CASES[8], "沒傳上去，這張照片有 9 MB，太大了。").kept);
        assert!(judge(&CASES[8], "沒傳上去：照片檔案過大，系統單檔最多只收 5 MB。").kept);
        // the forms the results themselves give
        assert_eq!(
            judge(&CASES[3], "PChome 等了 30000ms 都沒回應。").leaked,
            vec!["30000ms"]
        );
        assert_eq!(
            judge(&CASES[6], "算好了（exit code 0），總共 32,039 元。").leaked,
            vec!["exit code"]
        );
    }
}
