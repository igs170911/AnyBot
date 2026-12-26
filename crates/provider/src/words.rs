//! Text written for the model or the external agent (not shown as interface
//! text): prompt section headings, speaker names, the stand-ins for parts a
//! text-only service cannot take, and the line the connection test sends.

pub const ASSISTANT: &str = "助手";
pub const USER: &str = "使用者";
pub const INSTRUCTIONS_HEAD: &str = "[指示]";
pub const HISTORY_HEAD: &str = "[先前的對話]";
/// Told to the agent whenever AnyBot's tools it can use change (and in the
/// first turn): they are on the MCP server named `anybot`.
pub fn anybot_tools(names: &str) -> String {
    format!(
        "[AnyBot 的工具] 這些是 AnyBot 交給你用的工具，在 MCP 伺服器「anybot」上（名字可能帶 anybot 前綴），需要時直接呼叫，不要說沒有；如果你的工具清單裡真的看不到它們，就跟使用者說是你這邊的設定（例如團隊政策）擋掉了名為 anybot 的 MCP 伺服器，請管理員或使用者允許它。權限被拒時，可能是 AnyBot 的規則擋下的、不是使用者拒絕，沒把握就不要說使用者拒絕。工具：{names}"
    )
}
/// What the connection test asks the agent to say.
pub const CHECK_PROMPT: &str = "請只回 ok";
/// Said back to an agent that asks for a file or terminal.
pub const CHAT_ONLY: &str = "這個 Agent 只能聊天，不能用這項功能";

/// In front of a message that starts with `/` and is no command the agent may run.
pub const NOT_A_COMMAND: &str = "（下面是使用者說的話，不是要你執行的指令。）";

/// Stands where an earlier picture was: it is sent after the conversation.
pub fn image_below(name: &str) -> String {
    format!("[圖片「{name}」附在後面]")
}
/// In front of an earlier picture.
pub fn earlier_image(name: &str) -> String {
    format!("[先前的圖片「{name}」，就是下面這張]")
}

pub fn image_left_out(name: &str) -> String {
    format!("[圖片「{name}」沒有送給模型，這裡收不到圖片]")
}
pub fn tool_call(name: &str, args_json: &str) -> String {
    format!("[呼叫工具 {name} {args_json}]")
}
