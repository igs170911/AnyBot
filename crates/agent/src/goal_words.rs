//! What the engine tells the model about /plan, /goal and /check, and the marks it reads in the work notes.
//! Words for the model, not interface text (`scripts/check-i18n.mjs` lists this file under MODEL).

/// How the work notes mark the goal: an item that starts with it.
pub const GOAL_PREFIX: [&str; 2] = ["目標：", "目標:"];
/// The goal of a plan not approved yet: it becomes [`GOAL_PREFIX`] when the person approves.
pub const PLAN_GOAL_PREFIX: [&str; 2] = ["計畫目標：", "計畫目標:"];

/// The message the 「照做」 card sends: the plan is approved, planning is over.
pub const PLAN_APPROVE: &str = "照這個計畫做";
/// The message the 「要改」 card starts with: the plan is written again, still only looking.
pub const PLAN_CHANGE: &str = "計畫要改";
/// The message the 「放棄計畫」 action sends: leave plan mode without approving.
pub const PLAN_ABANDON: &str = "放棄計畫";

/// Seed an open goal item in `work_notes` when `/goal <objective>` starts.
pub fn seed_goal(objective: &str) -> String {
    format!("- [ ] 目標：{objective}")
}

/// Told when the person abandons the proposed plan.
pub const PLAN_ABANDONED: &str = "【已放棄計畫】使用者取消了這份計畫並退出規劃模式。不需要執行計畫中的步驟，等待使用者的新指示。";

/// The result of a notes write that would lower an open goal: its goal and criteria stay word for word.
pub fn notes_lowered(lowered: &[String]) -> String {
    let list = lowered
        .iter()
        .map(|t| format!("「{t}」"))
        .collect::<Vec<_>>()
        .join("、");
    format!(
        "這一步沒有執行：目標還沒驗收通過，工作筆記不能刪掉或改寫這些：{list}。要補充請新增一行，原來的目標和驗收條件照原文保留。"
    )
}

/// The result of a call refused while a plan is written.
pub fn plan_refused(name: &str) -> String {
    format!(
        "這一步沒有執行：現在是規劃（/plan），使用者核准前只能看、讀、查（讀檔、搜尋、讀網頁、截圖），不能改任何東西。「{name}」這個動作會改東西，請把它寫進計畫的步驟，不要現在做。"
    )
}

/// Told when the person approved the plan: the work notes now hold a goal; do it to the end.
pub fn plan_approved(notes: &str) -> String {
    format!(
        "【計畫核准】使用者核准了計畫，規劃結束，現在開始動手。照工作筆記的步驟一步一步做，每做完一步就打勾；全部做完、每條驗收都有看得到的證據，再把「目標：」那條打勾並回報。\n工作筆記：\n{notes}"
    )
}

/// An item of the goal's notes that says what must be seen as proof.
pub const CRITERION_PREFIX: [&str; 4] = ["驗收：", "驗收:", "驗收條件：", "驗收條件:"];
/// A line of the goal's notes that says what is not part of the work.
pub const SKIP_PREFIX: [&str; 2] = ["不做：", "不做:"];

/// The turn stopped while the goal is not reached yet: the next step, what the check found missing, how long it has gone.
pub fn go_on_goal(
    goal: &str,
    next: Option<&str>,
    gaps: &[String],
    took: &str,
    round: u32,
) -> String {
    let mut t = format!("【繼續】目標還沒達成：{goal}。（已經做了 {took}，這是第 {round} 次提醒）");
    if !gaps.is_empty() {
        t.push_str(&format!("\n驗收還沒過的地方：{}", gaps.join("；")));
    }
    if let Some(n) = next {
        t.push_str(&format!("\n下一步：{n}"));
    }
    t.push_str("\n使用者要你做到完成，不能停在這裡。現在直接用工具接著做，做完一步就在工作筆記打勾；方法不行就換方法。全部做完、每條驗收都有看得到的證據，再把「目標：」那條打勾。只有登入、驗證碼、付款、他沒叫你做又收不回才交給使用者。");
    t
}

/// The turn handed the work back to the person while the goal is open.
pub fn go_on_bail(goal: &str) -> String {
    format!(
        "【不要交回去】目標還沒達成：{goal}。你剛剛把事情交回給使用者或說要先停，但這件事要你自己做完。除非是登入、驗證碼、付款、他沒叫你做又收不回的事（那就用 hand_over_computer 請他做那一步），否則不要請使用者幫忙、不要說之後再做：現在直接用工具接著做。"
    )
}

/// Said before the next nudge when the goal is not getting closer: think why, then change the method.
pub const CHANGE_METHOD: &str = "【換方法】一直沒有接近目標。先用一兩句話寫出：為什麼卡住（同一個問題換了說法還在嗎？）、接下來要換成哪個完全不同的做法（換工具、換路線、先查清楚再做、把大問題拆小）。然後照新做法做，不要重複之前的做法。";

/// Endings of an answer that hand the work back or put it off (looked for in its last paragraph).
pub const BAIL_ZH: &[&str] = &[
    "先到這裡",
    "先停在這",
    "先停下來",
    "先暫停",
    "請你幫我",
    "請您幫我",
    "麻煩你",
    "麻煩您",
    "之後再",
    "晚點再",
    "我沒辦法",
    "我無法",
    "我做不到",
    "交給你",
    "交給您",
    "剩下的你",
    "你可以自己",
];
/// 「等你…再…」: the answer waits for the person before going on.
pub const BAIL_WAIT: [&str; 2] = ["等你", "等您"];
/// The 「再」 of 「等你…再…」.
pub const BAIL_THEN: char = '再';

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_goal_nudge_says_only_what_there_is() {
        let t = go_on_goal("做完", Some("改 FB"), &["沒截圖".into()], "3 分鐘", 2);
        assert!(t.contains("下一步：改 FB") && t.contains("驗收還沒過的地方：沒截圖"));
        assert!(t.contains("3 分鐘") && t.contains("第 2 次"));
        let bare = go_on_goal("做完", None, &[], "5 秒", 1);
        assert!(!bare.contains("下一步") && !bare.contains("驗收還沒過"));
    }

    #[test]
    fn a_refused_call_is_named() {
        assert!(plan_refused("edit_file").contains("edit_file"));
        assert!(plan_approved("- [ ] 目標：x").contains("- [ ] 目標：x"));
    }
}
