//! What the sandbox says into a command's output; the model reads it (not shown on screen).

pub const NO_PROGRAM: &str = "沒有要執行的程式";
pub const NO_SEPARATOR: &str = "少了 --";
pub const NO_LANDLOCK: &str = "這台的 Linux 核心沒有 Landlock";

pub fn missing_value(flag: &str) -> String {
    format!("{flag} 後面少了值")
}
pub fn unknown_flag(flag: &str) -> String {
    format!("看不懂 {flag}")
}
pub fn not_applied(why: &str) -> String {
    format!("AnyBot 的指令沙盒沒有套上，指令沒有執行：{why}")
}
pub fn cannot_run(program: &str, why: &str) -> String {
    format!("無法執行 {program}：{why}")
}
pub fn rule(names: &str) -> String {
    format!("規則『{names}』")
}
#[cfg(target_os = "linux")]
pub const NO_BOX: &str = "這台不能把指令關在專案裡";
