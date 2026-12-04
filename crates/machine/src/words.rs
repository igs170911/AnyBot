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

/// The line to the host is down, so a question to it cannot be asked.
pub fn host_gone() -> &'static str {
    "和主機的連線斷了，沒辦法問主機"
}

/// The check that reads words before they are sent runs on the host only.
pub const CHECK_ON_HOST: &str = "檢查要送出的字只能在主機上做，這台機器的瀏覽器先不送出";

/// A hand asked something it may not ask.
pub fn not_askable() -> &'static str {
    "這個問題不能由手腳來問"
}

/// A secret was asked for without the gate's yes.
pub fn not_approved() -> &'static str {
    "權限閘還沒同意填這筆秘密"
}

/// A question the host does not know.
pub fn no_such_question() -> &'static str {
    "主機不認得這種問題"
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

/// The question of the card that asks whether the Bot may use a machine; coded, so the page says it in its own language.
pub fn may_use(name: &str) -> String {
    anybot_core::coded("machine_may_use", &[("name", name)])
}

/// A choice of that card: only this time.
pub fn once() -> String {
    anybot_core::coded("machine_once", &[])
}

/// Put it on the Bot's list.
pub fn add() -> String {
    anybot_core::coded("machine_add", &[])
}

/// Not at all.
pub fn no() -> String {
    anybot_core::coded("machine_no", &[])
}

/// The user said no.
pub fn not_allowed(name: &str) -> String {
    format!("使用者不讓這個 Bot 使用 {name}")
}

/// What `use_machine` is for.
pub const DESC: &str = "切換這段對話目前的機器：之後檔案、指令和瀏覽器的動作都在那台執行，直到再切換。使用者說「用 A」「切到 B」「換回主機」時呼叫。";

/// Its one argument.
pub const ARG: &str = "機器的名稱、別名或編號；主機寫 host";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_texts_are_coded_and_the_offline_line_names_the_machine() {
        assert!(may_use("nas").contains("machine_may_use"));
        assert_ne!(once(), add());
        assert_ne!(add(), no());
        assert!(offline("nas", Some(3)).contains("3 分鐘"));
        assert!(offline("nas", None).contains("nas"));
        assert!(no_machine("x", &["a".into(), "b".into()]).contains("a、b"));
        assert!(switched("nas", "2").contains("nas"));
    }
}
