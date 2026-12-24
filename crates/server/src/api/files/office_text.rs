//! The words of a presentation or text document, page by page, read from its zip without LibreOffice.

use std::io::{Cursor, Read};

use serde::Serialize;
use zip::ZipArchive;

/// Most slides listed.
const MAX_SLIDES: usize = 200;
/// Most lines of one slide.
const MAX_LINES: usize = 60;
/// Most characters of one line.
const MAX_LINE: usize = 300;
/// Most bytes read of one part of the zip.
const MAX_PART: u64 = 20 * 1024 * 1024;

/// One slide (or the whole text of a document): its title and the other lines.
#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct Slide {
    pub title: String,
    pub lines: Vec<String>,
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|e| *e <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let name = &rest[1..end];
        let ch = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            n => n
                .strip_prefix("#x")
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| n.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match ch {
            Some(c) => out.push(c),
            None => out.push_str(&rest[..=end]),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

/// Paragraphs of an XML text, in pages: a new page starts at each `page` tag;
/// a paragraph is whatever text sits between a `para` tag's start and end.
fn paragraphs(xml: &str, page: Option<&str>, para: &[&str]) -> Vec<Vec<String>> {
    let mut pages: Vec<Vec<String>> = vec![Vec::new()];
    let mut cur: Option<String> = None;
    let mut rest = xml;
    while let Some(lt) = rest.find('<') {
        if let Some(p) = cur.as_mut() {
            p.push_str(&unescape(&rest[..lt]));
        }
        rest = &rest[lt + 1..];
        let Some(gt) = rest.find('>') else { break };
        let tag = &rest[..gt];
        rest = &rest[gt + 1..];
        let closing = tag.starts_with('/');
        let name = tag
            .trim_start_matches('/')
            .split([' ', '/', '\n', '\t'])
            .next()
            .unwrap_or("");
        if !closing && page == Some(name) && !tag.ends_with('/') {
            pages.push(Vec::new());
        } else if para.contains(&name) && !tag.ends_with('/') {
            if closing {
                if let Some(p) = cur.take() {
                    let p = p.trim();
                    if !p.is_empty()
                        && let Some(last) = pages.last_mut()
                    {
                        last.push(p.chars().take(MAX_LINE).collect());
                    }
                }
            } else {
                cur = Some(String::new());
            }
        } else if (name == "a:br" || name == "text:line-break")
            && let Some(p) = cur.as_mut()
        {
            p.push(' ');
        }
    }
    pages
}

fn slide(lines: Vec<String>) -> Slide {
    let mut it = lines.into_iter();
    let title = it.next().unwrap_or_default();
    Slide {
        title,
        lines: it.take(MAX_LINES).collect(),
    }
}

fn read_part(zip: &mut ZipArchive<Cursor<&[u8]>>, name: &str) -> Option<String> {
    let mut buf = String::new();
    zip.by_name(name)
        .ok()?
        .take(MAX_PART)
        .read_to_string(&mut buf)
        .ok()?;
    Some(buf)
}

/// `n` of `ppt/slides/slideN.xml`.
fn slide_number(name: &str) -> Option<u32> {
    name.strip_prefix("ppt/slides/slide")?
        .strip_suffix(".xml")?
        .parse()
        .ok()
}

/// The slides of a `.pptx`, `.odp` or the text of an `.odt`; `None` for anything else or unreadable.
pub fn slides(data: &[u8], ext: &str) -> Option<Vec<Slide>> {
    let mut zip = ZipArchive::new(Cursor::new(data)).ok()?;
    let out: Vec<Slide> = match ext {
        "pptx" => {
            let mut parts: Vec<(u32, String)> = zip
                .file_names()
                .filter_map(Result::ok)
                .filter_map(|n| slide_number(&n).map(|k| (k, n.into_owned())))
                .collect();
            parts.sort_unstable();
            parts
                .into_iter()
                .take(MAX_SLIDES)
                .filter_map(|(_, name)| read_part(&mut zip, &name))
                .map(|xml| slide(paragraphs(&xml, None, &["a:p"]).concat()))
                .collect()
        }
        "odp" => {
            let xml = read_part(&mut zip, "content.xml")?;
            paragraphs(&xml, Some("draw:page"), &["text:p", "text:h"])
                .into_iter()
                .skip(1)
                .take(MAX_SLIDES)
                .map(slide)
                .collect()
        }
        "odt" => {
            let xml = read_part(&mut zip, "content.xml")?;
            let lines = paragraphs(&xml, None, &["text:p", "text:h"]).concat();
            vec![slide(lines)]
        }
        _ => return None,
    };
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PPTX: &[u8] = include_bytes!("../../../tests/fixtures/deck.pptx");

    #[test]
    fn a_pptx_lists_every_slide_in_order() {
        let s = slides(PPTX, "pptx").unwrap();
        assert_eq!(s.len(), 3);
        assert_eq!(s[0].title, "Quarterly review");
        assert_eq!(s[0].lines, vec!["Prepared by the AnyBot team"]);
        assert_eq!(s[1].title, "Results & goals");
        assert_eq!(s[1].lines.len(), 2);
        assert_eq!(s[2].title, "Thank you");
    }

    #[test]
    fn entities_and_breaks_are_text() {
        let xml = "<p><a:p><a:r><a:t>a &amp; b &#x41;&lt;</a:t></a:r><a:br/><a:r><a:t>c</a:t></a:r></a:p></p>";
        assert_eq!(
            paragraphs(xml, None, &["a:p"]),
            vec![vec!["a & b A< c".to_owned()]]
        );
    }

    #[test]
    fn pages_split_at_the_page_tag() {
        let xml = "<draw:page a='1'><text:p>one</text:p></draw:page><draw:page><text:h>two</text:h><text:p>x</text:p></draw:page>";
        let p = paragraphs(xml, Some("draw:page"), &["text:p", "text:h"]);
        assert_eq!(p[1], vec!["one"]);
        assert_eq!(p[2], vec!["two", "x"]);
    }

    #[test]
    fn what_is_not_a_zip_or_not_supported_gives_nothing() {
        assert!(slides(b"nope", "pptx").is_none());
        assert!(slides(PPTX, "ppt").is_none());
    }

    /// A document of one part.
    fn odf(xml: &str) -> Vec<u8> {
        use std::io::Write;
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        w.start_file("content.xml", zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(xml.as_bytes()).unwrap();
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn the_words_of_an_odp_come_by_slide_and_of_an_odt_in_one() {
        let xml = "<x><text:p>before</text:p><draw:page n='1'><text:h>One</text:h><text:p>a<text:line-break/>b</text:p>\
                   </draw:page><draw:page/><draw:page n='2'><text:p>Two</text:p><text:p> </text:p><text:p/></draw:page></x>";
        let s = slides(&odf(xml), "odp").unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(
            (s[0].title.as_str(), &s[0].lines),
            ("One", &vec!["a b".to_owned()])
        );
        assert_eq!((s[1].title.as_str(), s[1].lines.len()), ("Two", 0));
        let whole = slides(&odf(xml), "odt").unwrap();
        assert_eq!(whole.len(), 1);
        assert_eq!(whole[0].title, "before");
        assert_eq!(whole[0].lines, ["One", "a b", "Two"]);
        // the document has no such part
        assert!(slides(PPTX, "odt").is_none());
    }

    #[test]
    fn a_sign_that_stands_for_nothing_stays_as_it_is() {
        for (xml, text) in [
            ("a & b", "a & b"),
            ("&nope; &quot;x&quot; &apos;", "&nope; \"x\" '"),
            ("&#65;&#x110000;", "A&#x110000;"),
            ("&far away from any end;", "&far away from any end;"),
        ] {
            assert_eq!(unescape(xml), text);
        }
    }
}
