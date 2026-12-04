//! Tests of fixing the documents a Bot writes.

use std::io::{Cursor, Read, Write};
use std::path::Path;

use anybot_core::TextRule;

use super::*;

fn fixer(user: &str) -> Fixer {
    Fixer {
        rules: vec![TextRule {
            id: 1,
            phase: "reply".into(),
            cond: "simplified".into(),
            param: "*".into(),
            how: "fix".into(),
            replace: String::new(),
            note: String::new(),
        }],
        user: user.into(),
    }
}

fn word(text: &str) -> Vec<u8> {
    let mut z = ::zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = ::zip::write::SimpleFileOptions::default();
    z.start_file("word/document.xml", opt).unwrap();
    let xml = format!(
        r#"<w:document><w:body><w:p><w:r><w:t xml:space="preserve">{text}</w:t></w:r><w:tab/></w:p></w:body></w:document>"#
    );
    z.write_all(xml.as_bytes()).unwrap();
    z.start_file("word/media/pic.png", opt).unwrap();
    z.write_all(b"\x89PNG").unwrap();
    z.finish().unwrap().into_inner()
}

fn read(bytes: &[u8], name: &str) -> Vec<u8> {
    let mut z = ::zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = Vec::new();
    z.by_name(name).unwrap().read_to_end(&mut out).unwrap();
    out
}

// FR-rule-13
#[test]
fn markdown_text_and_word_are_documents_and_code_is_not() {
    assert!(is_text_document(Path::new("a/notes.MD")));
    assert!(is_text_document(Path::new("report.txt")));
    assert!(is_word(Path::new("report.docx")));
    assert!(!is_text_document(Path::new("main.py")));
    assert!(!is_text_document(Path::new("page.html")));
    assert!(!is_word(Path::new("data.json")));
}

// FR-rule-13
#[test]
fn a_word_file_has_its_text_fixed_and_the_rest_kept() {
    let docx = word("这是软件");
    let fixed = fix_word(&docx, &fixer("")).unwrap();
    let xml = String::from_utf8(read(&fixed, "word/document.xml")).unwrap();
    assert!(
        xml.contains("這是軟體") && xml.contains("<w:tab/>"),
        "{xml}"
    );
    assert_eq!(read(&fixed, "word/media/pic.png"), b"\x89PNG");
}

// FR-rule-12, FR-rule-13
#[test]
fn a_file_the_user_wanted_in_simplified_is_left_alone() {
    assert!(fix_word(&word("这是软件"), &fixer("幫我寫簡體文件")).is_none());
    assert!(
        fix_word(&word("這是軟體"), &fixer("")).is_none(),
        "nothing to change"
    );
    assert_eq!(fixer("").text("这是软件"), "這是軟體");
}

#[test]
fn only_text_runs_are_changed_not_tags() {
    let f = |t: &str| t.to_uppercase();
    assert_eq!(
        map_runs(
            "<w:p><w:t>a</w:t><w:tab/><w:tbl/><w:t x='1'>b</w:t></w:p>",
            &f
        ),
        "<w:p><w:t>A</w:t><w:tab/><w:tbl/><w:t x='1'>B</w:t></w:p>"
    );
}
