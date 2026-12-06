//! The words the shell itself shows (its setup page and tray menu), per language.
//! Everything else on screen is the host's website, which has its own table.

mod en;
mod zh_tw;

/// A language the shell can write in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    /// Traditional Chinese, the source language.
    #[default]
    ZhTw,
    /// English.
    En,
}

impl Lang {
    /// The remembered host's language; Chinese until a host has told it (first run).
    pub fn saved(dir: &std::path::Path) -> Self {
        Self::from_tag(&crate::host::load_lang(dir).unwrap_or_default())
    }

    /// `en`, `en-US` are English; anything else is Chinese.
    pub fn from_tag(tag: &str) -> Self {
        match tag.get(..2) {
            Some(p) if p.eq_ignore_ascii_case("en") => Self::En,
            _ => Self::ZhTw,
        }
    }

    /// The tag the host's `appearance.language` setting uses.
    pub fn tag(self) -> &'static str {
        match self {
            Self::ZhTw => "zh-TW",
            Self::En => "en",
        }
    }

    /// The `lang` attribute of a page in this language.
    pub fn html(self) -> &'static str {
        match self {
            Self::ZhTw => "zh-TW",
            Self::En => "en",
        }
    }
}

fn table(lang: Lang) -> &'static [(&'static str, &'static str)] {
    match lang {
        Lang::ZhTw => zh_tw::TABLE,
        Lang::En => en::TABLE,
    }
}

/// The text for `key`; falls back to Chinese, then to the key itself.
pub fn text(lang: Lang, key: &'static str) -> &'static str {
    let find = |l| table(l).iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
    find(lang).or_else(|| find(Lang::ZhTw)).unwrap_or(key)
}

/// [`text`] with each `{name}` replaced by its value.
pub fn fill(lang: Lang, key: &'static str, params: &[(&str, &str)]) -> String {
    params
        .iter()
        .fold(text(lang, key).to_owned(), |s, (name, value)| {
            s.replace(&format!("{{{name}}}"), value)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_languages_have_the_same_keys() {
        let keys = |l| table(l).iter().map(|(k, _)| *k).collect::<Vec<_>>();
        let (mut zh, mut en) = (keys(Lang::ZhTw), keys(Lang::En));
        zh.sort_unstable();
        en.sort_unstable();
        assert_eq!(zh, en);
        let mut unique = zh.clone();
        unique.dedup();
        assert_eq!(unique.len(), zh.len(), "a key is listed twice");
    }

    #[test]
    fn the_system_tag_picks_the_language() {
        assert_eq!(Lang::from_tag("en-US"), Lang::En);
        assert_eq!(Lang::from_tag("EN_gb.UTF-8"), Lang::En);
        assert_eq!(Lang::from_tag("zh-TW"), Lang::ZhTw);
        assert_eq!(Lang::from_tag(""), Lang::ZhTw);
        assert_eq!(Lang::from_tag("e"), Lang::ZhTw);
    }

    #[test]
    fn fill_puts_the_values_in_and_unknown_keys_show_themselves() {
        assert_eq!(
            fill(Lang::En, "setup.not_anybot", &[("address", "http://x:1")]),
            "http://x:1 is not an AnyBot"
        );
        assert_eq!(text(Lang::En, "no.such"), "no.such");
    }
}
