//! The server's own translation table: text the server renders itself
//! (error messages, push notifications, setting labels, Bot templates).
//! Keys are the same in every language; the web has its own table for
//! the errors it translates from `code`.

mod en;
mod zh_tw;

/// A language the server can write in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    /// Traditional Chinese, the source language.
    #[default]
    ZhTw,
    /// English.
    En,
}

impl Lang {
    /// The value of the `appearance.language` setting; anything else is Chinese.
    pub fn parse(s: &str) -> Self {
        if s == "en" { Self::En } else { Self::ZhTw }
    }
}

fn find(table: &'static [(&'static str, &'static str)], key: &str) -> Option<&'static str> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// The text for `key`; falls back to Chinese, then to the key itself.
pub fn text(lang: Lang, key: &str) -> &str {
    let table = match lang {
        Lang::ZhTw => zh_tw::TABLE,
        Lang::En => en::TABLE,
    };
    find(table, key)
        .or_else(|| find(zh_tw::TABLE, key))
        .unwrap_or(key)
}

/// The text for `key` in exactly this language, with the Chinese fallback; `None` if unknown.
pub(crate) fn lookup(lang: Lang, key: &str) -> Option<&'static str> {
    let table = match lang {
        Lang::ZhTw => zh_tw::TABLE,
        Lang::En => en::TABLE,
    };
    find(table, key).or_else(|| find(zh_tw::TABLE, key))
}

/// `text` with every `{name}` replaced from `params`.
pub fn render(lang: Lang, key: &str, params: &[(&str, &str)]) -> String {
    let mut out = text(lang, key).to_owned();
    for (name, value) in params {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_languages_have_the_same_keys() {
        let zh: Vec<_> = zh_tw::TABLE.iter().map(|(k, _)| *k).collect();
        let en: Vec<_> = en::TABLE.iter().map(|(k, _)| *k).collect();
        assert_eq!(zh, en);
    }

    #[test]
    fn render_fills_params_and_falls_back() {
        assert_eq!(
            render(Lang::En, "err.password_short", &[("n", "8")]),
            "The password needs at least 8 characters"
        );
        assert_eq!(
            render(Lang::ZhTw, "err.password_short", &[("n", "8")]),
            "密碼至少要 8 個字"
        );
        assert_eq!(text(Lang::En, "no.such.key"), "no.such.key");
        assert_eq!(Lang::parse("en"), Lang::En);
        assert_eq!(Lang::parse("x"), Lang::ZhTw);
    }
}
