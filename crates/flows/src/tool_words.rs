//! What the `workflow` tool says to the model: its description, the help of
//! each argument, and every answer and refusal. (Listed as model text in
//! `scripts/check-i18n.mjs`.)

use crate::graph::{Judge, Kind, On};
use crate::schedule::{Day, Freq, Rule};

/// The tool's description. The argument help below is in English: it costs
/// a quarter of the tokens and every Bot reads it every turn.
pub const DESC: &str = "做、看、改、執行使用者的工作流（畫布上連起來的卡片，每一步的結果交給下一步）。要好幾步、好幾個 Bot、中間要判斷或先問過使用者的流程，說「工作流」「流程」「畫布」，或要排程（「每週四 9 點幫我…」＝create 加 schedule 和一張 bot 卡）時用。先 create 一次放好全部步驟，之後 edit 一次改一點並用一句話說改了什麼；改不是你剛做的工作流先 show 拿卡片編號。";

/// Help of `action`.
pub const ARG_ACTION: &str = "delete asks the user first and needs id";
/// Help of `id`.
pub const ARG_ID: &str = "the workflow (numbers from list); default: the one changed last";
/// Help of `steps`.
pub const ARG_STEPS: &str = "create: the steps after the trigger, in order; edit: steps to add";
/// Help of a step's `kind`.
pub const ARG_KIND: &str = "prompt: text passed on; material: files; bot: Bot `bot` (empty = you) does task with its tools (hand_files: hands back files); model: asks a model, no tools (prompt, system, model, provider; empty = yours); check: bot judges condition, exits yes/no; approve: waits for the user (prompt: the question); output: to bot's chat, notify, save as a file; {結果} in text = the previous result's first line";
/// Help of a step's `after`.
pub const ARG_AFTER: &str =
    "edit: insert after step n (1 = trigger); default: at the end. New steps chain";
/// Help of a step's `port`.
pub const ARG_PORT: &str = "exit of a check";
/// Help of a step's `branch`.
pub const ARG_BRANCH: &str =
    "edit: run beside after's next step (in parallel) instead of in between";
/// Help of `change`.
pub const ARG_CHANGE: &str = "edit: {step: n, ...the step fields to change}";
/// Help of `remove`.
pub const ARG_REMOVE: &str = "edit: steps or notes to remove; their neighbours are joined";
/// Help of `connect`.
pub const ARG_CONNECT: &str = "edit: lines [from, to], from a check [from, to, \"yes\"|\"no\"]";
/// Help of `disconnect`.
pub const ARG_DISCONNECT: &str = "edit: lines [from, to] to remove";
/// Help of `notes`.
pub const ARG_NOTES: &str = "sticky notes for people, never run; near: beside step n";
/// Help of `tidy`.
pub const ARG_TIDY: &str = "edit: lay the steps out again (only when asked)";
/// Help of `schedule`.
pub const ARG_SCHEDULE: &str = "timed trigger: once (date, time), minutes (every >= 5), hours, days, weeks (days: mo..su), months (day, or nth {week: 1-4|-1, day}), years (month, day); every = interval; time HH:MM local";
/// Help of `manual_only`.
pub const ARG_MANUAL: &str = "edit: drop the schedule, run only by hand";

/// A workflow's name when none is given.
pub const UNTITLED: &str = "未命名工作流";

/// The action is missing or unknown.
pub fn bad_action(a: &str) -> String {
    if a.is_empty() {
        "缺少 action：list、show、create、edit、run、stop 或 delete".into()
    } else {
        format!("不認得的 action「{a}」：list、show、create、edit、run、stop 或 delete")
    }
}

/// There are no workflows yet.
pub const NONE_YET: &str = "還沒有工作流。";
/// There is nothing to act on.
pub const NOTHING: &str = "還沒有工作流：用 create 做一個";
/// Delete without an id.
pub const DELETE_NEEDS_ID: &str = "delete 一定要給 id（list 看編號）";
/// Edit with nothing to change.
pub const NOTHING_TO_CHANGE: &str = "沒有要改的：給 name、schedule、manual_only、steps、change、remove、connect、disconnect、notes 或 tidy";
/// The trigger is changed with schedule or manual_only.
pub const TRIGGER_BY_SCHEDULE: &str = "觸發用 schedule 或 manual_only 改";
/// The trigger cannot be taken away.
pub const TRIGGER_STAYS: &str = "觸發不能刪：每個工作流都從它開始";

/// No workflow with that number.
pub fn no_flow(id: i64) -> String {
    format!("沒有工作流 #{id}（list 看有哪些）")
}

/// No step with that number.
pub fn no_step(id: u64) -> String {
    format!("沒有 #{id} 這一步（show 看有哪些）")
}

/// No line between two steps.
pub fn no_line(a: u64, b: u64) -> String {
    format!("#{a} 和 #{b} 之間沒有線")
}

/// A line that breaks a rule.
pub fn cannot_connect(a: u64, b: u64) -> String {
    format!("#{a}→#{b} 連不起來：連到自己、已經有了、連回觸發、只有條件有 yes／no，或會繞成一圈")
}

/// No Bot by that name.
pub fn no_bot(name: &str, names: &[String]) -> String {
    let list: Vec<String> = names.iter().map(|n| format!("「{n}」")).collect();
    format!("沒有叫「{name}」的 Bot：有 {}", list.join("、"))
}

/// No model to ask.
pub const NO_MODEL: &str = "model 要寫是哪個模型（你自己沒有設定模型）";

/// No service by that name.
pub fn no_provider(name: &str) -> String {
    format!("沒有叫「{name}」的模型服務")
}

/// A step kind that is not known.
pub fn bad_kind(k: &str) -> String {
    format!("不認得的步驟種類「{k}」：prompt、material、bot、model、check、approve 或 output")
}

/// A step without what it needs.
pub fn needs(kind: &str, field: &str) -> String {
    format!("{kind} 要有 {field}")
}

/// A sticky note without words.
pub const NOTE_NEEDS_TEXT: &str = "便利貼要有 text";

/// The time rule is wrong; `why` says how.
pub fn bad_schedule(why: &str) -> String {
    format!("排程有問題：{why}")
}

/// The time rule never comes round.
pub const NEVER: &str = "排程有問題：這個時間以後都不會再到";

/// The picture broke a rule; `why` says which.
pub fn broken(why: &str) -> String {
    format!("改不了：{why}")
}

/// Made.
pub fn created(id: i64, name: &str, shown: &str) -> String {
    format!("已建立工作流 #{id}「{name}」（使用者的畫布上看得到）。\n{shown}")
}

/// Changed.
pub fn edited(id: i64, name: &str, said: &[String], shown: &str) -> String {
    format!(
        "已修改工作流 #{id}「{name}」：{}。\n{shown}",
        said.join("；")
    )
}

/// Started.
pub fn started(name: &str) -> String {
    format!("已開始執行「{name}」。")
}

/// Already running.
pub fn running(name: &str) -> String {
    format!("「{name}」已經在跑了：等它跑完，或先 stop")
}

/// Nothing after the trigger.
pub fn no_steps(name: &str) -> String {
    format!("「{name}」的觸發後面還沒有連任何步驟")
}

/// Not running.
pub fn not_running(name: &str) -> String {
    format!("「{name}」現在沒有在跑")
}

/// Stopped.
pub fn stopped(name: &str) -> String {
    format!("已停止「{name}」這次的執行。")
}

/// Deleted.
pub fn deleted(name: &str) -> String {
    format!("已刪除工作流「{name}」（使用者可以在畫面上復原）。")
}

/// What one edit did, said in a few words.
pub mod said {
    /// Renamed.
    pub fn renamed(n: &str) -> String {
        format!("名稱改成「{n}」")
    }
    /// Scheduled.
    pub fn scheduled(when: &str) -> String {
        format!("觸發改成{when}")
    }
    /// Made manual.
    pub const MANUAL: &str = "拿掉定時（只在按的時候跑）";
    /// Removed a step.
    pub fn removed(id: u64) -> String {
        format!("刪掉 #{id}")
    }
    /// Removed a line.
    pub fn unlinked(a: u64, b: u64) -> String {
        format!("拿掉 #{a}→#{b} 的線")
    }
    /// Changed a step.
    pub fn changed(id: u64) -> String {
        format!("改了 #{id}")
    }
    /// Added steps.
    pub fn added(ids: &[u64]) -> String {
        let list: Vec<String> = ids.iter().map(|n| format!("#{n}")).collect();
        format!("新增 {}", list.join("、"))
    }
    /// Drew a line.
    pub fn linked(a: u64, b: u64) -> String {
        format!("連起 #{a}→#{b}")
    }
    /// Tidied.
    pub const TIDIED: &str = "重新排整齊";
    /// Added notes.
    pub fn notes(n: usize) -> String {
        format!("加了 {n} 張便利貼")
    }
}

fn day(d: Day) -> &'static str {
    match d {
        Day::Mo => "一",
        Day::Tu => "二",
        Day::We => "三",
        Day::Th => "四",
        Day::Fr => "五",
        Day::Sa => "六",
        Day::Su => "日",
    }
}

/// A time rule in words: 「每天 08:00」「每週一、四 09:00」…
pub fn rule(r: &Rule) -> String {
    let n = r.every.max(1);
    let each = |unit: &str| {
        if n == 1 {
            format!("每{unit}")
        } else {
            format!("每 {n} {unit}")
        }
    };
    let when = match r.freq {
        Freq::Once => format!("{} 一次", r.date.clone().unwrap_or_default()),
        Freq::Minutes => return format!("每 {n} 分鐘"),
        Freq::Hours => each("小時"),
        Freq::Days => each("天"),
        Freq::Weeks => {
            let days: Vec<&str> = r.days.iter().map(|d| day(*d)).collect();
            format!("{}{}", each("週"), days.join("、"))
        }
        Freq::Months => match (r.nth, r.day) {
            (Some(x), _) if x.week < 0 => format!("{}最後一個星期{}", each("月"), day(x.day)),
            (Some(x), _) => format!("{}第 {} 個星期{}", each("月"), x.week, day(x.day)),
            (None, d) => format!("{} {} 號", each("月"), d.unwrap_or(1)),
        },
        Freq::Years => format!(
            "{} {} 月 {} 日",
            each("年"),
            r.month.unwrap_or(1),
            r.day.unwrap_or(1)
        ),
    };
    format!("{when} {}", r.time)
}

/// `s` on one line, at most 80 characters.
pub fn one_line(s: &str) -> String {
    crate::words::clip(&s.split_whitespace().collect::<Vec<_>>().join(" "), 80)
}

/// A card in words; `bot` names a Bot.
pub fn card(k: &Kind, bot: &dyn Fn(i64) -> String) -> String {
    match k {
        Kind::Trigger {
            on: On::Schedule,
            rule: Some(r),
            ..
        } => format!("觸發：定時 {}", rule(r)),
        Kind::Trigger {
            on: On::Webhook, ..
        } => "觸發：Webhook（區網的服務打網址來觸發）".into(),
        Kind::Trigger { .. } => "觸發：手動".into(),
        Kind::Prompt { text } => format!("提示詞：{}", one_line(text)),
        Kind::Material { files } => format!("素材：{} 個檔案", files.len()),
        Kind::Bot {
            bot: b,
            task,
            files,
        } => format!(
            "Bot 做事（{}{}）：{}",
            bot(*b),
            if *files { "，要交檔案" } else { "" },
            one_line(task)
        ),
        Kind::Model { model, prompt, .. } => format!("直接問模型（{model}）：{}", one_line(prompt)),
        Kind::Check { judge, condition } => {
            let who = match judge {
                Judge::Bot { bot: b } => bot(*b),
                Judge::Model { model, .. } => model.clone(),
            };
            format!("條件（{who}）：{}", one_line(condition))
        }
        Kind::Approve { prompt } => format!("等你確認：{}", one_line(prompt)),
        Kind::Output {
            bot: b,
            notify,
            save,
            text,
        } => {
            let mut ways = Vec::new();
            if let Some(b) = b {
                ways.push(format!("放進「{}」的聊天", bot(*b)));
            }
            if *notify {
                ways.push("通知你".to_owned());
            }
            if *save {
                ways.push("存成檔案".to_owned());
            }
            let ways = if ways.is_empty() {
                "（還沒選放哪裡）".to_owned()
            } else {
                ways.join("、")
            };
            format!("輸出：{ways}「{}」", one_line(text))
        }
    }
}

/// Where a card leads; for a condition, both ways.
pub fn leads(check: bool, yes: &[String], no: &[String]) -> String {
    if !check || no.is_empty() {
        return yes.join("、");
    }
    let yes = if yes.is_empty() {
        "（停）".to_owned()
    } else {
        yes.join("、")
    };
    format!("是：{yes}；否：{}", no.join("、"))
}

/// The heading of `show`.
pub fn heading(id: i64, name: &str) -> String {
    format!("工作流 #{id}「{name}」")
}

/// Cards not reached from the trigger.
pub fn loose(list: &[String]) -> String {
    format!("沒接上觸發的（不會執行）：{}", list.join("；"))
}

/// The sticky notes.
pub fn notes(list: &[String]) -> String {
    format!("便利貼：{}", list.join("、"))
}

/// One sticky note.
pub fn note(id: u64, text: &str, author: &str) -> String {
    if author.is_empty() {
        format!("#{id}「{}」", one_line(text))
    } else {
        format!("#{id}「{}」（{author}）", one_line(text))
    }
}

/// How the last run went.
pub fn last_run(state: &str) -> String {
    let s = match state {
        "queued" => "排隊中",
        "running" => "執行中",
        "waiting" => "等你確認",
        "done" => "完成",
        "failed" => "失敗",
        "stopped" => "已停止",
        "interrupted" => "中斷",
        other => other,
    };
    format!("最近一次執行：{s}")
}

/// One line of `list`.
pub fn list_line(id: i64, name: &str, steps: usize, when: &str, last: &str) -> String {
    let last = if last.is_empty() {
        String::new()
    } else {
        format!(" · {last}")
    };
    format!("#{id}「{name}」 {steps} 個步驟 · {when}{last}")
}

/// A workflow that only runs by hand.
pub const MANUAL: &str = "手動";

/// A workflow its webhook starts.
pub const WEBHOOK: &str = "Webhook";

/// A Bot that is gone.
pub const GONE_BOT: &str = "已刪除的 Bot";

/// The engine is not there (only before AnyBot has started).
pub const NOT_READY: &str = "工作流還沒準備好，稍後再試";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schedule::Nth;

    fn r(freq: Freq) -> Rule {
        Rule {
            freq,
            every: 1,
            time: "08:00".into(),
            date: None,
            days: vec![],
            day: None,
            nth: None,
            month: None,
        }
    }

    #[test]
    fn rules_in_words() {
        assert_eq!(rule(&r(Freq::Days)), "每天 08:00");
        let mut w = r(Freq::Weeks);
        w.days = vec![Day::Mo, Day::Th];
        assert_eq!(rule(&w), "每週一、四 08:00");
        let mut m = r(Freq::Months);
        m.nth = Some(Nth {
            week: -1,
            day: Day::Fr,
        });
        assert_eq!(rule(&m), "每月最後一個星期五 08:00");
        m.nth = None;
        m.every = 2;
        m.day = Some(31);
        assert_eq!(rule(&m), "每 2 月 31 號 08:00");
        let mut n = r(Freq::Minutes);
        n.every = 15;
        assert_eq!(rule(&n), "每 15 分鐘");
    }

    #[test]
    fn a_condition_names_both_ways() {
        let yes = vec!["#3".to_owned()];
        assert_eq!(leads(true, &yes, &[]), "#3");
        assert_eq!(leads(true, &[], &yes), "是：（停）；否：#3");
        assert_eq!(
            bad_action(""),
            "缺少 action：list、show、create、edit、run、stop 或 delete"
        );
    }
}
