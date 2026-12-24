//! Tests of reading a web page's bytes.

use super::*;

#[test]
fn big5_and_gbk_pages_are_decoded_by_header_or_by_meta() {
    let mut body = b"<html><head><title>".to_vec();
    body.extend_from_slice(&[0xA7, 0x41, 0xA6, 0x6E]); // Big5
    body.extend_from_slice(b"</title></head><body><p>");
    body.extend_from_slice(&[0xA7, 0x41, 0xA6, 0x6E]);
    body.extend_from_slice(b"</p></body></html>");
    for header in ["text/html; charset=big5", "text/html"] {
        let mut b = body.clone();
        if header == "text/html" {
            let meta = b"<meta charset=\"big5\">";
            b.splice(6..6, meta.iter().copied());
        }
        let page = read(&b, header);
        assert_eq!(page.title, "你好", "{header}");
        assert_eq!(page.text, "你好", "{header}");
    }
    let gbk = read(&[0xC4, 0xE3, 0xBA, 0xC3], "text/plain; charset=gbk");
    assert_eq!(gbk.text, "你好");
}

#[test]
fn markup_scripts_styles_and_comments_are_dropped_and_entities_read() {
    let html = b"<title>T &amp; U</title><style>p{}</style><script>var x='<p>no</p>'</script><!-- c --><h1>Head</h1><p>a &lt;b&gt; &#65;</p><div>two</div>";
    let page = read(html, "text/html; charset=utf-8");
    assert_eq!(page.title, "T & U");
    assert_eq!(page.text, "Head\n\na <b> A\n\ntwo");
}

#[test]
fn only_text_like_types_are_read() {
    assert!(is_text("text/html; charset=utf-8"));
    assert!(is_text("application/json"));
    assert!(!is_text("image/png"));
    assert!(!is_text("application/zip"));
}

// FR-br-18
#[test]
fn signs_written_as_words_or_numbers_are_read_and_unknown_ones_stay() {
    let text = |html: &str| read(html.as_bytes(), "text/html").text;
    assert_eq!(
        text("<p>&lt;a&gt; &amp; &quot;b&quot; &apos;c&apos;&nbsp;&#65;&#x4E2D;</p>"),
        "<a> & \"b\" 'c' A中"
    );
    for kept in ["AT&T", "&nope; x", "&#xD800; x", "a & b", "&#x110000;"] {
        assert_eq!(text(kept), kept);
    }
    // a page cut off in the middle of a tag
    assert_eq!(text("<p>kept</p><a href=\"/x"), "kept");
}

proptest::proptest! {
    // whatever a server sends, reading it ends and never panics
    #[test]
    fn any_bytes_can_be_read(body in proptest::collection::vec(proptest::num::u8::ANY, 0..300)) {
        for kind in ["text/html", "text/html; charset=big5", "text/plain", ""] {
            read(&body, kind);
        }
    }

    // text put in as it should be comes out as it was
    #[test]
    fn text_with_its_signs_escaped_comes_back(words in "[a-z<>&\"' ]{0,40}") {
        let html = words
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;");
        let want = words.split_whitespace().collect::<Vec<_>>().join(" ");
        proptest::prop_assert_eq!(read(html.as_bytes(), "text/html").text, want);
    }
}
