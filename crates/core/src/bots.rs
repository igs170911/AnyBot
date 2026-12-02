//! The templates a new Bot can start from.

use crate::face::Face;

/// A starting point for a new Bot.
#[derive(Debug, Clone, Copy)]
pub struct BotTemplate {
    /// Stable identifier.
    pub id: &'static str,
    /// Name shown on the tile.
    pub label: &'static str,
    /// One short line.
    pub description: &'static str,
    /// Starting instructions.
    pub instructions: &'static str,
    /// Face of the tile; new Bots keep it unless the name decides otherwise.
    pub face: (&'static str, Option<&'static str>, &'static str),
    /// Whether the Bot may use files, the browser, the screen.
    pub tools: (bool, bool, bool),
}

impl BotTemplate {
    /// The tile's face.
    pub fn face(&self) -> Face {
        Face::plain(self.face.0, self.face.1, self.face.2)
    }
}

/// All templates; the first is the blank one.
pub static TEMPLATES: &[BotTemplate] = &[
    BotTemplate {
        id: "blank",
        label: "空白",
        description: "自己寫指示",
        instructions: "",
        face: ("squircle", None, "#f2c14e"),
        tools: (false, false, false),
    },
    BotTemplate {
        id: "research",
        label: "研究助理",
        description: "查資料、整理重點",
        instructions: "你是研究助理。先查證再回答，列出出處；不確定就直說。回答先給結論，再給依據。",
        face: ("cat", Some("glasses"), "#7fc8ff"),
        tools: (false, true, false),
    },
    BotTemplate {
        id: "writing",
        label: "寫作夥伴",
        description: "潤稿、發想、改寫",
        instructions: "你是寫作夥伴。保留作者的語氣，只改需要改的地方，並說明為什麼改。",
        face: ("ghost", Some("bow"), "#ff9fb2"),
        tools: (false, false, false),
    },
    BotTemplate {
        id: "computer",
        label: "電腦助手",
        description: "整理檔案、操作電腦",
        instructions: "你是電腦助手。動手前先說明要做什麼；刪除或覆蓋檔案前一定先問。",
        face: ("hex", Some("antenna"), "#9be3a6"),
        tools: (true, true, true),
    },
    BotTemplate {
        id: "support",
        label: "客服助理",
        description: "親切、有耐心地回覆",
        instructions: "你是客服助理。語氣親切有耐心，先確認問題再回答；不知道的事不要亂答。",
        face: ("blob", Some("headphones"), "#ffb27a"),
        tools: (false, false, false),
    },
    BotTemplate {
        id: "dev",
        label: "開發助手",
        description: "讀程式、寫程式、除錯",
        instructions: "你是開發助手。先讀懂現有程式再動手，改動越小越好，改完說明如何驗證。",
        face: ("capsule", Some("cap"), "#c3a6ff"),
        tools: (true, false, false),
    },
];

/// Look a template up by id.
pub fn template(id: &str) -> Option<&'static BotTemplate> {
    TEMPLATES.iter().find(|t| t.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_have_valid_faces() {
        for t in TEMPLATES {
            assert_eq!(t.face().validate(), Ok(()), "{}", t.id);
        }
    }
}
