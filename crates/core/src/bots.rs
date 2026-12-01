//! Bot faces and the templates a new Bot can start from.

use serde_json::{Value, json};

/// Body shapes a Bot face can have.
pub const SHAPES: &[&str] = &[
    "squircle", "blob", "gem", "cloud", "hex", "capsule", "egg", "ghost", "cat", "mushroom",
    "onigiri", "slime",
];

/// Accessories a Bot face can wear (or none).
pub const ACCESSORIES: &[&str] = &[
    "antenna",
    "tophat",
    "glasses",
    "bow",
    "leaf",
    "headphones",
    "crown",
    "beanie",
    "halo",
    "scarf",
    "flower",
    "horns",
    "cap",
];

/// Colours offered by the face editor and used for generated faces.
pub const COLORS: &[&str] = &[
    "#f2c14e", "#ff9fb2", "#7fc8ff", "#9be3a6", "#c3a6ff", "#ffb27a", "#7fe0d4", "#e8e0d0",
    "#f08a8a", "#a8b4c4",
];

/// Why a face was refused. Messages are meant for the user.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FaceError {
    /// The shape is not one of [`SHAPES`].
    #[error("不認得的形狀")]
    Shape,
    /// The accessory is not one of [`ACCESSORIES`].
    #[error("不認得的配件")]
    Accessory,
    /// The colour is not `#rrggbb`.
    #[error("顏色要像 #f2c14e 這樣")]
    Color,
    /// Not a face object.
    #[error("臉的格式不對")]
    Format,
}

/// The pixel face of a Bot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Face {
    /// One of [`SHAPES`].
    pub shape: String,
    /// One of [`ACCESSORIES`], or none.
    pub accessory: Option<String>,
    /// `#rrggbb`.
    pub color: String,
}

fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

impl Face {
    /// Check the three fields against the known lists.
    pub fn validate(&self) -> Result<(), FaceError> {
        if !SHAPES.contains(&self.shape.as_str()) {
            return Err(FaceError::Shape);
        }
        if let Some(a) = &self.accessory
            && !ACCESSORIES.contains(&a.as_str())
        {
            return Err(FaceError::Accessory);
        }
        if !is_hex_color(&self.color) {
            return Err(FaceError::Color);
        }
        Ok(())
    }

    /// Read a face from `{shape, accessory, color}` and validate it.
    pub fn from_json(v: &Value) -> Result<Self, FaceError> {
        let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
        let face = Self {
            shape: text("shape").ok_or(FaceError::Format)?,
            accessory: text("accessory").filter(|a| a != "none"),
            color: text("color").ok_or(FaceError::Format)?.to_lowercase(),
        };
        face.validate()?;
        Ok(face)
    }

    /// The JSON form, as stored and sent to the web.
    pub fn to_json(&self) -> Value {
        json!({ "shape": self.shape, "accessory": self.accessory, "color": self.color })
    }

    /// A face picked from `seed`; the same seed always gives the same face.
    pub fn from_seed(seed: u64) -> Self {
        let mut x = seed;
        let mut next = |n: usize| {
            // splitmix64
            x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^= z >> 31;
            usize::try_from(z % n as u64).unwrap_or(0)
        };
        let shape = SHAPES[next(SHAPES.len())];
        // One more slot than accessories: the last one means none.
        let acc = next(ACCESSORIES.len() + 1);
        let color = COLORS[next(COLORS.len())];
        Self {
            shape: shape.to_owned(),
            accessory: ACCESSORIES.get(acc).map(|a| (*a).to_owned()),
            color: color.to_owned(),
        }
    }
}

/// The face a new Bot gets, decided by its name (FNV-1a of the lower-cased name).
pub fn face_from_name(name: &str) -> Face {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in name.trim().to_lowercase().bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    Face::from_seed(h)
}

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
        Face {
            shape: self.face.0.to_owned(),
            accessory: self.face.1.map(str::to_owned),
            color: self.face.2.to_owned(),
        }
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
    fn face_from_name_is_stable() {
        assert_eq!(face_from_name("小幫手"), face_from_name("  小幫手 "));
        assert_eq!(face_from_name("Ann"), face_from_name("ann"));
        let faces: std::collections::HashSet<_> = (0..20)
            .map(|i| face_from_name(&format!("bot{i}")).to_json().to_string())
            .collect();
        assert!(faces.len() > 5);
        assert_eq!(face_from_name("x").validate(), Ok(()));
    }

    #[test]
    fn only_known_shapes_and_accessories() {
        let ok = json!({"shape": "cat", "accessory": "crown", "color": "#AABBCC"});
        assert_eq!(Face::from_json(&ok).map(|f| f.color), Ok("#aabbcc".into()));
        let none = json!({"shape": "cat", "accessory": "none", "color": "#aabbcc"});
        assert_eq!(Face::from_json(&none).map(|f| f.accessory), Ok(None));
        let bad = |v: Value| Face::from_json(&v).unwrap_err();
        assert_eq!(
            bad(json!({"shape": "cube", "color": "#aabbcc"})),
            FaceError::Shape
        );
        assert_eq!(
            bad(json!({"shape": "cat", "accessory": "jetpack", "color": "#aabbcc"})),
            FaceError::Accessory
        );
        assert_eq!(
            bad(json!({"shape": "cat", "color": "red"})),
            FaceError::Color
        );
        assert_eq!(bad(json!({"shape": "cat"})), FaceError::Format);
        for t in TEMPLATES {
            assert_eq!(t.face().validate(), Ok(()), "{}", t.id);
        }
        for c in COLORS {
            assert!(is_hex_color(c));
        }
    }
}
