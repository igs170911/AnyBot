//! The pixel face of a Bot: layered data, validated at every entry point.

use serde_json::{Map, Value, json};

/// Body shapes a Bot face can have.
pub const SHAPES: &[&str] = &[
    "squircle", "blob", "gem", "cloud", "hex", "capsule", "egg", "ghost", "cat", "mushroom",
    "onigiri", "slime",
];

/// Accessories the first version offered (one at a time, no slot).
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

/// Slots an accessory can be worn in, each with the items that fit it.
pub const SLOTS: &[(&str, &[&str])] = &[
    (
        "head",
        &[
            "antenna",
            "tophat",
            "bow",
            "leaf",
            "headphones",
            "crown",
            "beanie",
            "halo",
            "flower",
            "horns",
            "cap",
            "capback",
            "bucket",
            "pom",
            "durag",
            "bandana",
            "mohawk",
        ],
    ),
    (
        "face",
        &[
            "glasses", "shades", "shutter", "mask", "nosering", "earring",
        ],
    ),
    ("neck", &["scarf", "chain", "padlock", "hood"]),
    (
        "hand",
        &["skate", "spray", "boba", "mic", "phone", "controller"],
    ),
    ("back", &["backpack", "wings"]),
];

/// Body patterns.
pub const PATTERNS: &[&str] = &[
    "none", "stripes", "camo", "check", "gradient", "holo", "drip", "sticker",
];

/// Eye styles.
pub const EYES: &[&str] = &[
    "dot", "wide", "happy", "star", "heart", "cool", "sleepy", "cry", "wink", "x", "spiral",
];

/// Mouth styles.
pub const MOUTHS: &[&str] = &[
    "none", "smile", "open", "cat", "tongue", "flat", "grin", "o",
];

/// States a face can have its own expression for.
pub const STATES: &[&str] = &[
    "idle", "think", "read", "web", "shell", "screen", "wait", "stuck", "done", "fail", "sleep",
    "type",
];

/// Colours offered by the face editor and used for generated faces.
pub const COLORS: &[&str] = &[
    "#f2c14e", "#ff9fb2", "#7fc8ff", "#9be3a6", "#c3a6ff", "#ffb27a", "#7fe0d4", "#e8e0d0",
    "#f08a8a", "#a8b4c4",
];

/// Why a face was refused. The user sees the text of [`FaceError::code`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FaceError {
    /// The shape is not one of [`SHAPES`].
    #[error("unknown shape")]
    Shape,
    /// The accessory is not one of [`ACCESSORIES`].
    #[error("unknown accessory")]
    Accessory,
    /// The colour is not `#rrggbb`.
    #[error("the colour must look like #f2c14e")]
    Color,
    /// Not a face object.
    #[error("the face has the wrong format")]
    Format,
    /// A layer is not known: one of `alpha`, `expression`, `state`, `eyes`,
    /// `mouth`, `pattern`, `slot`, `item`.
    #[error("unknown {0}")]
    Layer(&'static str),
}

impl FaceError {
    /// The API error code (`err.<code>`) for this refusal.
    pub fn code(&self) -> String {
        match self {
            Self::Shape => "face_shape".to_owned(),
            Self::Accessory => "face_accessory".to_owned(),
            Self::Color => "face_color".to_owned(),
            Self::Format => "face_format".to_owned(),
            Self::Layer(what) => format!("face_layer_{what}"),
        }
    }
}

/// The pixel face of a Bot.
///
/// `extra` holds the layered fields (`alpha`, `pattern`, `eyes`, `mouth`,
/// `blush`, `expr`, `worn`), already checked; old faces have none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Face {
    /// One of [`SHAPES`].
    pub shape: String,
    /// One of [`ACCESSORIES`], or none.
    pub accessory: Option<String>,
    /// `#rrggbb`.
    pub color: String,
    /// Layered fields, validated.
    pub extra: Map<String, Value>,
}

fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn hex(v: &Value) -> Result<Value, FaceError> {
    let s = v.as_str().ok_or(FaceError::Color)?;
    if is_hex_color(s) {
        Ok(Value::String(s.to_lowercase()))
    } else {
        Err(FaceError::Color)
    }
}

fn object<'a>(v: &'a Value, what: &'static str) -> Result<&'a Map<String, Value>, FaceError> {
    v.as_object().ok_or(FaceError::Layer(what))
}

fn pick(v: &Value, list: &[&str], what: &'static str) -> Result<Value, FaceError> {
    match v.as_str() {
        Some(s) if list.contains(&s) => Ok(v.clone()),
        _ => Err(FaceError::Layer(what)),
    }
}

fn percent(v: &Value) -> Result<Value, FaceError> {
    match v.as_u64() {
        Some(n) if (5..=100).contains(&n) => Ok(json!(n)),
        _ => Err(FaceError::Layer("alpha")),
    }
}

/// Copy the allowed keys of `o`, checking each with its function.
type Check<'a> = (&'a str, &'a dyn Fn(&Value) -> Result<Value, FaceError>);

fn fields(
    o: &Map<String, Value>,
    checks: &[Check],
    what: &'static str,
) -> Result<Value, FaceError> {
    let mut out = Map::new();
    for (k, v) in o {
        let (_, f) = checks
            .iter()
            .find(|(name, _)| name == k)
            .ok_or(FaceError::Layer(what))?;
        out.insert(k.clone(), f(v)?);
    }
    Ok(Value::Object(out))
}

fn expr(v: &Value) -> Result<Value, FaceError> {
    let mut out = Map::new();
    for (state, e) in object(v, "expression")? {
        pick(&Value::String(state.clone()), STATES, "state")?;
        let eyes = |x: &Value| pick(x, EYES, "eyes");
        let mouth = |x: &Value| pick(x, MOUTHS, "mouth");
        out.insert(
            state.clone(),
            fields(
                object(e, "expression")?,
                &[("eyes", &eyes), ("mouth", &mouth)],
                "expression",
            )?,
        );
    }
    Ok(Value::Object(out))
}

fn worn(v: &Value) -> Result<Value, FaceError> {
    let mut out = Map::new();
    for (slot, w) in object(v, "slot")? {
        let (_, items) = SLOTS
            .iter()
            .find(|(s, _)| s == slot)
            .ok_or(FaceError::Layer("slot"))?;
        let item = |x: &Value| pick(x, items, "item");
        let hide = |x: &Value| x.as_bool().map(Value::Bool).ok_or(FaceError::Layer("item"));
        let checks: [Check; 5] = [
            ("item", &item),
            ("c1", &hex),
            ("c2", &hex),
            ("a", &percent),
            ("hide", &hide),
        ];
        let checked = fields(object(w, "item")?, &checks, "item")?;
        if checked.get("item").is_none() {
            return Err(FaceError::Layer("item"));
        }
        out.insert(slot.clone(), checked);
    }
    Ok(Value::Object(out))
}

fn extra_field(key: &str, v: &Value) -> Result<Value, FaceError> {
    match key {
        "alpha" => percent(v),
        "pattern" => {
            let kind = |x: &Value| pick(x, PATTERNS, "pattern");
            fields(
                object(v, "pattern")?,
                &[("kind", &kind), ("color", &hex)],
                "pattern",
            )
        }
        "eyes" => pick(v, EYES, "eyes"),
        "mouth" => pick(v, MOUTHS, "mouth"),
        "blush" if v.is_null() => Ok(Value::Null),
        "blush" => hex(v),
        "expr" => expr(v),
        "worn" => worn(v),
        _ => Err(FaceError::Format),
    }
}

impl Face {
    /// An old-style face: shape, one accessory, colour.
    pub fn plain(shape: &str, accessory: Option<&str>, color: &str) -> Self {
        Self {
            shape: shape.to_owned(),
            accessory: accessory.map(str::to_owned),
            color: color.to_owned(),
            extra: Map::new(),
        }
    }

    /// Check every field against the known lists.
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
        for (k, v) in &self.extra {
            if extra_field(k, v)? != *v {
                return Err(FaceError::Format);
            }
        }
        Ok(())
    }

    /// Read a face from JSON and validate it. Old `{shape, accessory, color}`
    /// faces stay valid; the layered fields are optional.
    pub fn from_json(v: &Value) -> Result<Self, FaceError> {
        let o = v.as_object().ok_or(FaceError::Format)?;
        let text = |k: &str| o.get(k).and_then(Value::as_str).map(str::to_owned);
        let mut extra = Map::new();
        for (k, val) in o {
            if !matches!(k.as_str(), "shape" | "accessory" | "color") {
                extra.insert(k.clone(), extra_field(k, val)?);
            }
        }
        let face = Self {
            shape: text("shape").ok_or(FaceError::Format)?,
            accessory: text("accessory").filter(|a| a != "none"),
            color: text("color").ok_or(FaceError::Format)?.to_lowercase(),
            extra,
        };
        face.validate()?;
        Ok(face)
    }

    /// The JSON form, as stored and sent to the web.
    pub fn to_json(&self) -> Value {
        let mut o = Map::new();
        o.insert("shape".into(), json!(self.shape));
        o.insert("accessory".into(), json!(self.accessory));
        o.insert("color".into(), json!(self.color));
        for (k, v) in &self.extra {
            o.insert(k.clone(), v.clone());
        }
        Value::Object(o)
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
        Self::plain(shape, ACCESSORIES.get(acc).copied(), color)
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

#[cfg(test)]
mod tests;
