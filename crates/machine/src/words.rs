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
