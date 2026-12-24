//! Turning what a web server sent into text: the character set, the title and
//! the words of an HTML page without its scripts, styles and tags.

pub mod pictures;

/// What was read from a page.
pub struct Fetched {
    /// The final address (filled in by the caller).
    pub url: String,
    /// The page's title, empty when it has none.
    pub title: String,
    /// The readable text.
    pub text: String,
    /// Whether the body was longer than what was read.
    pub too_big: bool,
    /// Whether it was an HTML page (one that may fill itself in with scripts).
    pub html: bool,
    /// The addresses and descriptions of its pictures, as the page wrote them.
    pub pictures: Vec<(String, String)>,
}

/// Whether a `Content-Type` is text we can read.
pub fn is_text(content_type: &str) -> bool {
    let t = content_type.to_lowercase();
    t.starts_with("text/")
        || t.contains("json")
        || t.contains("xml")
        || t.contains("javascript")
        || t.is_empty()
}

fn charset_of_header(content_type: &str) -> Option<String> {
    let lower = content_type.to_lowercase();
    let at = lower.find("charset=")?;
    let rest = &content_type[at + 8..];
    Some(rest.split(';').next()?.trim().trim_matches('"').to_owned())
}

/// The character set a page says it is in, in its first bytes.
fn charset_of_meta(head: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(&head[..head.len().min(2048)]).to_lowercase();
    let at = text.find("charset=")?;
    let rest = &text[at + 8..];
    let rest = rest.trim_start_matches(['"', '\'']);
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .unwrap_or(rest.len());
    Some(rest[..end].to_owned())
}

/// Decode `body`: the header's character set, else the page's own, else UTF-8.
fn decode(body: &[u8], content_type: &str) -> String {
    let label = charset_of_header(content_type).or_else(|| charset_of_meta(body));
    let enc = label
        .and_then(|l| encoding_rs::Encoding::for_label(l.as_bytes()))
        .unwrap_or(encoding_rs::UTF_8);
    enc.decode(body).0.into_owned()
}

fn entity(name: &str) -> Option<char> {
    if let Some(num) = name.strip_prefix('#') {
        let code = match num.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => num.parse().ok()?,
        };
        return char::from_u32(code);
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        _ => return None,
    })
}

/// The text between the tags, with the character references replaced.
fn strip(html: &str) -> (String, String) {
    const BLOCK: &[&str] = &[
        "p",
        "div",
        "br",
        "li",
        "tr",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "section",
        "article",
        "header",
        "footer",
        "table",
        "ul",
        "ol",
        "pre",
        "blockquote",
        "hr",
    ];
    let mut out = String::new();
    let mut title = String::new();
    let (mut skip, mut in_title) = (None::<String>, false);
    let mut rest = html;
    while let Some(lt) = rest.find('<') {
        let (text, tail) = rest.split_at(lt);
        if skip.is_none() {
            if in_title {
                title.push_str(text);
            } else {
                out.push_str(text);
            }
        }
        let Some(gt) = tail.find('>') else {
            rest = "";
            break;
        };
        let tag = tail[1..gt].trim();
        rest = &tail[gt + 1..];
        if let Some(comment) = tail.strip_prefix("<!--") {
            rest = comment.find("-->").map_or("", |e| &comment[e + 3..]);
            continue;
        }
        let closing = tag.starts_with('/');
        let name: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_lowercase();
        match (&skip, closing) {
            (Some(s), true) if *s == name => skip = None,
            (None, false)
                if matches!(name.as_str(), "script" | "style" | "noscript" | "template") =>
            {
                skip = Some(name);
            }
            (None, _) => {
                if name == "title" {
                    in_title = !closing;
                }
                if BLOCK.contains(&name.as_str()) {
                    out.push('\n');
                }
            }
            _ => {}
        }
    }
    if skip.is_none() {
        out.push_str(rest);
    }
    (out, title)
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let tail = &rest[at + 1..];
        let end = tail.find(';').filter(|e| *e <= 10);
        match end.and_then(|e| entity(&tail[..e]).map(|c| (c, e))) {
            Some((c, e)) => {
                out.push(c);
                rest = &tail[e + 1..];
            }
            None => {
                out.push('&');
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}

fn tidy(s: &str) -> String {
    let lines: Vec<String> = s
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    let mut out = String::new();
    let mut blank = 0;
    for l in lines {
        if l.is_empty() {
            blank += 1;
            if blank > 1 || out.is_empty() {
                continue;
            }
        } else {
            blank = 0;
        }
        out.push_str(&l);
        out.push('\n');
    }
    out.trim().to_owned()
}

/// Read a page: plain text stays as it is, HTML loses its markup.
pub fn read(body: &[u8], content_type: &str) -> Fetched {
    let decoded = decode(body, content_type);
    let is_html = content_type.to_lowercase().contains("html") || content_type.is_empty();
    let (text, title) = if is_html {
        let (t, title) = strip(&decoded);
        (tidy(&unescape(&t)), tidy(&unescape(&title)))
    } else {
        (decoded.trim().to_owned(), String::new())
    };
    let pictures = if is_html {
        pictures::find(&decoded, &title)
    } else {
        Vec::new()
    };
    Fetched {
        url: String::new(),
        pictures,
        title,
        text,
        too_big: false,
        html: is_html,
    }
}

#[cfg(test)]
mod tests;
