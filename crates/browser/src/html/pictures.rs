//! The pictures of a page worth showing in an answer: the one it is shared
//! with, and those its writer described. Logos, icons and spacers are not.

use super::{tidy, unescape};

/// Most pictures named to the model.
pub const MOST: usize = 4;
/// A picture that says it is smaller than this (either side) is decoration.
const SMALL: u32 = 200;
/// Most characters of a description.
const ALT: usize = 60;

/// A picture on a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Its full address.
    pub url: String,
    /// What it shows.
    pub alt: String,
}

/// The value of an attribute of a tag (`<img src="…">` without the brackets).
fn attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(at) = lower[from..].find(name) {
        let start = from + at;
        from = start + name.len();
        let before = lower[..start].chars().next_back();
        if !before.is_some_and(|c| c.is_whitespace() || c == '"' || c == '\'') {
            continue;
        }
        let Some(rest) = tag[from..].trim_start().strip_prefix('=') else {
            continue;
        };
        let rest = rest.trim_start();
        let value = match rest.chars().next() {
            Some(q @ ('"' | '\'')) => rest[1..].split(q).next(),
            _ => rest.split(|c: char| c.is_whitespace()).next(),
        };
        return value.map(|v| unescape(v).trim().to_owned());
    }
    None
}

/// Whether the address or description is that of a site's furniture, or of a kind not shown.
fn furniture(url: &str, alt: &str) -> bool {
    const WORDS: &[&str] = &[
        "logo", "icon", "avatar", "sprite", "pixel", "spacer", "blank", "badge", "button", ".svg",
    ];
    let words = format!("{url} {alt}").to_lowercase();
    WORDS.iter().any(|w| words.contains(w))
}

/// The description as it can stand inside `![…]`.
fn plain(alt: &str) -> String {
    let words = tidy(alt).replace(['[', ']', '\n', '\\', '`'], " ");
    words.trim().chars().take(ALT).collect()
}

/// Put the pictures in order: whole addresses, each once, the furniture left out.
pub fn choose(base: &str, found: Vec<(String, String)>) -> Vec<Picture> {
    let Ok(base) = url::Url::parse(base) else {
        return Vec::new();
    };
    let mut out: Vec<Picture> = Vec::new();
    for (src, alt) in found {
        let alt = plain(&alt);
        let Ok(url) = base.join(&src) else { continue };
        if alt.is_empty()
            || src.is_empty()
            || !matches!(url.scheme(), "http" | "https")
            || furniture(url.as_str(), &alt)
            || out.iter().any(|p| p.url == url.as_str())
        {
            continue;
        }
        out.push(Picture {
            url: url.into(),
            alt,
        });
        if out.len() == MOST {
            break;
        }
    }
    out
}

fn too_small(tag: &str) -> bool {
    ["width", "height"].iter().any(|side| {
        attr(tag, side)
            .and_then(|v| v.trim_end_matches("px").parse::<u32>().ok())
            .is_some_and(|n| n < SMALL)
    })
}

/// The addresses and descriptions of the pictures in `html`, the shared one first.
pub fn find(html: &str, title: &str) -> Vec<(String, String)> {
    let mut shared = Vec::new();
    let mut body = Vec::new();
    for piece in html.split('<').skip(1) {
        let Some(name) = piece.get(..4) else { continue };
        let tag = piece.split('>').next().unwrap_or_default();
        if name.eq_ignore_ascii_case("meta") {
            let is = attr(tag, "property").or_else(|| attr(tag, "name"));
            if matches!(is.as_deref(), Some("og:image" | "twitter:image"))
                && shared.is_empty()
                && let Some(src) = attr(tag, "content")
            {
                shared.push((src, title.to_owned()));
            }
        } else if name.eq_ignore_ascii_case("img ") || name.eq_ignore_ascii_case("img\n") {
            let src = attr(tag, "data-src")
                .or_else(|| attr(tag, "src"))
                .filter(|s| !s.starts_with("data:"));
            if let (Some(src), Some(alt)) = (src, attr(tag, "alt"))
                && !too_small(tag)
            {
                body.push((src, alt));
            }
        }
    }
    shared.append(&mut body);
    shared
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const PAGE: &str = r#"<meta property="og:image" content="/cover.jpg?a=1&amp;b=2">
      <img src="/logo.png" alt="Shop">
      <img class="x" src='data:image/gif;base64,AA' data-src="//cdn.test/lamp.jpg" alt="The [blue] lamp">
      <img src="tiny.jpg" width="40" alt="dot"><img src="no-words.jpg">
      <img src="photo.jpg" width="800" height="600" alt="On a desk"><img src="photo.jpg" alt="again">"#;

    #[test]
    fn the_shared_and_the_described_pictures_are_named_and_furniture_is_not() {
        let got = choose("https://a.test/post/1", find(PAGE, "Lamps"));
        let of = |u: &str, a: &str| Picture {
            url: u.into(),
            alt: a.into(),
        };
        assert_eq!(
            got,
            [
                of("https://a.test/cover.jpg?a=1&b=2", "Lamps"),
                of("https://cdn.test/lamp.jpg", "The  blue  lamp"),
                of("https://a.test/post/photo.jpg", "On a desk"),
            ]
        );
    }

    #[test]
    fn no_more_than_a_few_and_only_from_the_web() {
        let many = (0..9)
            .map(|i| (format!("{i}.jpg"), "x".to_owned()))
            .collect();
        assert_eq!(choose("https://a.test/", many).len(), MOST);
        let odd = vec![("file:///etc/passwd".to_owned(), "x".to_owned())];
        assert!(choose("https://a.test/", odd).is_empty());
    }

    proptest! {
        #[test]
        fn any_page_is_read_without_falling_over(s in "(<|img |meta |src|alt|=|\"|'|>|\\PC){0,60}") {
            for p in choose("https://a.test/", find(&s, "t")) {
                prop_assert!(!p.alt.contains(['[', ']', '\n']));
            }
        }
    }
}
