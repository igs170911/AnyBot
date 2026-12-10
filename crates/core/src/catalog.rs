//! The server's own translation table: text the server renders itself
//! (error messages, push notifications, setting labels, Bot templates).
//! Keys are the same in every language; the web has its own table for
//! the errors it translates from `code`.

mod en;
mod en_import;
mod en_mcp;
mod en_more;
mod en_system;
mod zh_tw;
mod zh_tw_import;
mod zh_tw_mcp;
mod zh_tw_more;
mod zh_tw_system;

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

/// The text in `lang`'s tables (both parts), if the key is there.
fn find_in(lang: Lang, key: &str) -> Option<&'static str> {
    let tables = match lang {
        Lang::ZhTw => [
            zh_tw::TABLE,
            zh_tw_more::TABLE,
            zh_tw_system::TABLE,
            zh_tw_import::TABLE,
            zh_tw_mcp::TABLE,
        ],
        Lang::En => [
            en::TABLE,
            en_more::TABLE,
            en_system::TABLE,
            en_import::TABLE,
            en_mcp::TABLE,
        ],
    };
    tables.iter().find_map(|t| find(t, key))
}

/// The text for `key`; falls back to Chinese, then to the key itself.
pub fn text(lang: Lang, key: &str) -> &str {
    find_in(lang, key)
        .or_else(|| find_in(Lang::ZhTw, key))
        .unwrap_or(key)
}

/// The text for `key` in exactly this language, with the Chinese fallback; `None` if unknown.
pub(crate) fn lookup(lang: Lang, key: &str) -> Option<&'static str> {
    find_in(lang, key).or_else(|| find_in(Lang::ZhTw, key))
}

/// A coded string (`coded`) written out in `lang`; parameters that are coded
/// themselves are written out first. Ordinary text stays as it is.
pub fn render_coded(lang: Lang, text: &str) -> String {
    let Some((code, params)) = crate::decode(text) else {
        return text.to_owned();
    };
    let flat: Vec<(String, String)> = params
        .into_iter()
        .map(|(k, v)| (k, render_coded(lang, &v)))
        .collect();
    let refs: Vec<(&str, &str)> = flat.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    render(lang, &format!("err.{code}"), &refs)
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
        let zh: Vec<_> = zh_tw_more::TABLE.iter().map(|(k, _)| *k).collect();
        let en: Vec<_> = en_more::TABLE.iter().map(|(k, _)| *k).collect();
        assert_eq!(zh, en);
        let zh: Vec<_> = zh_tw_system::TABLE.iter().map(|(k, _)| *k).collect();
        let en: Vec<_> = en_system::TABLE.iter().map(|(k, _)| *k).collect();
        assert_eq!(zh, en);
        let zh: Vec<_> = zh_tw_mcp::TABLE.iter().map(|(k, _)| *k).collect();
        let en: Vec<_> = en_mcp::TABLE.iter().map(|(k, _)| *k).collect();
        assert_eq!(zh, en);
        let zh: Vec<_> = zh_tw_import::TABLE.iter().map(|(k, _)| *k).collect();
        let en: Vec<_> = en_import::TABLE.iter().map(|(k, _)| *k).collect();
        assert_eq!(zh, en);
    }

    #[test]
    fn a_coded_string_is_written_out_with_its_nested_parts() {
        let inner = crate::coded("kind_quota_exceeded", &[]);
        let text = crate::coded("provider_said", &[("what", &inner), ("said", "no credit")]);
        assert_eq!(
            render_coded(Lang::En, &text),
            "The quota is used up: no credit"
        );
        assert_eq!(render_coded(Lang::ZhTw, &text), "額度用完了：no credit");
        assert_eq!(render_coded(Lang::En, "plain"), "plain");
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

    // INV-i18n-2
    #[test]
    fn no_key_is_written_twice_in_a_language_and_both_languages_fill_the_same_blanks() {
        let pairs = [
            (zh_tw::TABLE, en::TABLE),
            (zh_tw_more::TABLE, en_more::TABLE),
            (zh_tw_system::TABLE, en_system::TABLE),
            (zh_tw_import::TABLE, en_import::TABLE),
            (zh_tw_mcp::TABLE, en_mcp::TABLE),
        ];
        let holes = |v: &str| {
            let mut found: Vec<String> = v
                .split('{')
                .skip(1)
                .filter_map(|r| r.split_once('}').map(|(n, _)| n.to_owned()))
                .filter(|n| {
                    !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                })
                .collect();
            found.sort();
            found
        };
        let (mut zh_keys, mut en_keys) = (
            std::collections::HashSet::new(),
            std::collections::HashSet::new(),
        );
        for (zh, en) in pairs {
            for ((zk, zv), (ek, ev)) in zh.iter().zip(en.iter()) {
                assert!(zh_keys.insert(*zk), "zh key twice: {zk}");
                assert!(en_keys.insert(*ek), "en key twice: {ek}");
                assert_eq!(holes(zv), holes(ev), "placeholders differ: {zk}");
            }
        }
    }
}
