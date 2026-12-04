//! The reply rules on the documents a Bot writes: Markdown, text and Word are fixed, code is not.

use std::io::{Cursor, Read, Write};

use serde_json::json;

use super::rig::rig;

// FR-rule-13
#[tokio::test]
async fn a_markdown_note_is_written_in_traditional_and_code_files_stay() {
    let r = rig("rewrite-edit").await;
    let md = r
        .call(
            "edit_file",
            json!({ "path": "notes.md", "old_text": "", "new_text": "# 软件说明\n这是软件" }),
        )
        .await;
    assert!(!md.is_error, "{}", md.text);
    assert_eq!(
        std::fs::read_to_string(r.path("notes.md")).unwrap(),
        "# 軟體說明\n這是軟體"
    );
    let py = r
        .call(
            "edit_file",
            json!({ "path": "main.py", "old_text": "", "new_text": "print('这是软件')" }),
        )
        .await;
    assert!(!py.is_error, "{}", py.text);
    assert_eq!(
        std::fs::read_to_string(r.path("main.py")).unwrap(),
        "print('这是软件')"
    );
}

// FR-rule-13
#[tokio::test]
async fn a_word_file_is_fixed_when_it_is_handed_over() {
    let r = rig("rewrite-docx").await;
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    z.write_all("<w:p><w:r><w:t>这是软件</w:t></w:r></w:p>".as_bytes())
        .unwrap();
    let bytes = z.finish().unwrap().into_inner();
    std::fs::write(r.path("report.docx"), bytes).unwrap();
    let o = r.call("send_file", json!({ "path": "report.docx" })).await;
    assert!(!o.is_error, "{}", o.text);
    let fixed = std::fs::read(r.path("report.docx")).unwrap();
    let mut a = zip::ZipArchive::new(Cursor::new(fixed)).unwrap();
    let mut xml = String::new();
    a.by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert!(xml.contains("這是軟體"), "{xml}");
}
