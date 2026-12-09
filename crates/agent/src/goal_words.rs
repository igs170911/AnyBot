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
