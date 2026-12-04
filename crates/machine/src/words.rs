//! What the model is told when a call to another machine does not run.

/// A hand that has no tool of that name (an old hand, a switched-off category).
pub fn no_such_tool() -> String {
    "這台機器沒有這個工具".to_owned()
}

/// What the model is told when the run was stopped and the hand did not answer.
pub const STOPPED: &str = "已停止";

/// The hand is not connected (FR-mach-14); `minutes` is how long ago it was last heard, if ever.
pub fn offline(name: &str, minutes: Option<i64>) -> String {
    match minutes {
        Some(m) => format!("{name} 離線（最後在線 {m} 分鐘前），請換一台機器或請使用者處理"),
        None => format!("{name} 離線，請換一台機器或請使用者處理"),
    }
}

/// The line dropped while the call ran.
pub fn lost(name: &str) -> String {
    format!("{name} 在執行途中斷線了，不知道這個動作有沒有做完")
}

/// The host refused to send a call that carries no valid permit.
pub fn refused(why: &str) -> String {
    format!("沒有送到機器：許可憑證不對（{why}）")
}

/// A hand that has not got the file it was asked to send.
pub fn file_not_sent() -> String {
    "檔案送不出去：手腳讀不到剛存好的檔案".to_owned()
}

/// A file did not arrive whole on the host.
pub fn file_failed(why: &str) -> String {
    format!("檔案沒有傳到主機：{why}")
}

/// No machine of that name.
pub fn no_machine(text: &str, names: &[String]) -> String {
    format!("沒有叫「{text}」的機器；有：{}", names.join("、"))
}

/// Already there.
pub fn already(name: &str) -> String {
    format!("已經在 {name} 上了")
}

/// Switched; what the model should expect now.
pub fn switched(name: &str, machine: &str) -> String {
    format!(
        "已切到 {name}（機器 {machine}）。之後檔案、指令和瀏覽器的動作都在它上面執行，直到再切換。"
    )
}

/// A choice of the card that asks whether the Bot may use a machine: only this time.
pub const ONCE: &str = "這次";
/// Put it on the Bot's list.
pub const ADD: &str = "加進清單";
/// Not at all.
pub const NO: &str = "不要";

/// The question of that card.
pub fn may_use(name: &str) -> String {
    format!("要讓這個 Bot 使用 {name} 嗎？")
}

/// The user said no.
pub fn not_allowed(name: &str) -> String {
    format!("使用者不讓這個 Bot 使用 {name}")
}

/// What `use_machine` is for.
pub const DESC: &str = "切換這段對話目前的機器：之後檔案、指令和瀏覽器的動作都在那台執行，直到再切換。使用者說「用 A」「切到 B」「換回主機」時呼叫。";

/// Its one argument.
pub const ARG: &str = "機器的名稱、別名或編號；主機寫 host";
