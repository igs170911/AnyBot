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
