//! The LibreOffice jobs: paste what the browser copied, a Chinese heading with bold and a table saved as docx, a sum in Calc.

use std::path::Path;
use std::time::Duration;

use serde_json::json;

use crate::harness::Eval;

const NS: &str = "xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\"";

pub fn blank_text() -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document {NS} office:version=\"1.3\" office:mimetype=\"application/vnd.oasis.opendocument.text\"><office:body><office:text><text:p/></office:text></office:body></office:document>"
    )
}

fn blank_sheet() -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document {NS} office:version=\"1.3\" office:mimetype=\"application/vnd.oasis.opendocument.spreadsheet\"><office:body><office:spreadsheet><table:table table:name=\"Sheet1\"><table:table-row><table:table-cell/></table:table-row></table:table></office:spreadsheet></office:body></office:document>"
    )
}

pub fn any(_: &anybot_tools::ToolOutput) -> Result<(), String> {
    Ok(())
}

pub async fn pause(ms: u64) {
    tokio::time::sleep(Duration::from_millis(ms)).await;
}

fn front_has(want: &'static str) -> impl Fn(&anybot_tools::ToolOutput) -> Result<(), String> {
    move |o| {
        if o.text.contains(want) {
            Ok(())
        } else {
            Err(format!("\"{want}\" is not on the screen"))
        }
    }
}

/// Open `file` in the program `app`, and wait for its window like a person would.
pub async fn open(e: &mut Eval, app: &str, file: &Path, window: &str) {
    let args = json!({"action":"open_app","app":app,"file":file.display().to_string()});
    e.step(&format!("open {app} with a file"), args, any).await;
    e.wait_for("wait for the window", "LibreOffice", 40).await;
    pause(1500).await;
    let out = e.step("look", json!({"action":"screenshot"}), any).await;
    // a first start shows a welcome window: a person closes it
    if out.text.contains("Welcome to LibreOffice") {
        e.step(
            "close the welcome window",
            json!({"action":"key","key":"Escape"}),
            any,
        )
        .await;
        pause(800).await;
    }
    e.wait_for(&format!("wait for {window}"), window, 40).await;
    pause(1500).await;
}

/// A first start shows a welcome window, and a document opened later a tip: a person closes whichever is there.
pub async fn dismiss_noise(e: &mut Eval) {
    let out = e
        .step(
            "look for windows in the way",
            json!({"action":"screenshot"}),
            any,
        )
        .await;
    if out.text.contains("Welcome to LibreOffice") || out.text.contains("Tip of the Day") {
        e.step("close it", json!({"action":"key","key":"Escape"}), any)
            .await;
        pause(800).await;
    }
}

/// Quit LibreOffice; when it asks to save, say no.
pub async fn quit(e: &mut Eval) {
    e.step("quit", json!({"action":"key","key":"ctrl+q"}), any)
        .await;
    pause(1200).await;
    let out = e
        .step("look after quit", json!({"action":"screenshot"}), any)
        .await;
    if out.text.contains("Don’t Save") {
        e.click_text("say don't save", "Don’t Save", false).await;
        pause(800).await;
    } else if out.text.contains("Save Document?") {
        // no element list in this desktop's dialog: the underlined letter of the button
        e.step("say don't save", json!({"action":"key","key":"alt+n"}), any)
            .await;
        pause(800).await;
    }
}

/// Paste what the browser copied into a new document and save it.
pub async fn paste_and_save(e: &mut Eval, copied: &str) {
    let file = e.dir.join("pasted.fodt");
    let _ = std::fs::write(&file, blank_text());
    open(e, "soffice", &file, "LibreOffice Writer").await;
    e.step(
        "go to the end",
        json!({"action":"key","key":"ctrl+End"}),
        any,
    )
    .await;
    e.step("paste", json!({"action":"key","key":"ctrl+v"}), any)
        .await;
    e.step("save", json!({"action":"key","key":"ctrl+s"}), any)
        .await;
    pause(1500).await;
    let saved = std::fs::read_to_string(&file).unwrap_or_default();
    let ok = !copied.trim().is_empty() && saved.contains(copied.trim());
    e.step("look after saving", json!({"action":"screenshot"}), any)
        .await;
    e.mark_last(ok, &format!("file holds the pasted text ({copied}): {ok}"));
    quit(e).await;
}

/// A Chinese heading in bold, a 2x2 table, saved as docx through the Save As dialog.
pub async fn writer(e: &mut Eval) {
    let file = e.dir.join("report.fodt");
    let _ = std::fs::write(&file, blank_text());
    open(e, "soffice", &file, "LibreOffice Writer").await;
    heading_and_table(e).await;
    e.step(
        "save as",
        json!({"action":"key","key":"ctrl+shift+s"}),
        front_has("Save"),
    )
    .await;
    save_as_docx(e).await;
    pause(1500).await;
    let docx = e.dir.join("report.docx");
    let ok = docx_text(&docx).is_some_and(|t| holds_all(&t));
    e.step("look after saving", json!({"action":"screenshot"}), any)
        .await;
    e.mark_last(
        ok,
        &format!("report.docx holds the heading, bold and the table: {ok}"),
    );
    quit(e).await;
}

fn holds_all(xml: &str) -> bool {
    ["評測標題", "<w:b/>", "甲", "乙", "丙", "丁"]
        .iter()
        .all(|w| xml.contains(w))
}

async fn heading_and_table(e: &mut Eval) {
    // one character a step, like the table cells: several characters in one `type` lose some of them at random in
    // Writer (the input method is in the way; 80 and 250 ms between characters, and binding the keys first, changed nothing)
    for c in ["評", "測", "標", "題"] {
        e.step(
            "type a heading character",
            json!({"action":"type","text":c}),
            any,
        )
        .await;
    }
    e.step(
        "select the line",
        json!({"action":"key","key":"shift+Home"}),
        any,
    )
    .await;
    e.step("bold", json!({"action":"key","key":"ctrl+b"}), any)
        .await;
    e.step(
        "to the end of the line",
        json!({"action":"key","key":"End"}),
        any,
    )
    .await;
    e.step("bold off", json!({"action":"key","key":"ctrl+b"}), any)
        .await;
    e.step("new line", json!({"action":"key","key":"Return"}), any)
        .await;
    e.step(
        "insert table",
        json!({"action":"key","key":"ctrl+F12"}),
        front_has("Insert Table"),
    )
    .await;
    e.step("accept 2x2", json!({"action":"key","key":"Return"}), any)
        .await;
    pause(800).await;
    for cell in ["甲", "乙", "丙", "丁"] {
        e.step("type a cell", json!({"action":"type","text":cell}), any)
            .await;
        e.step("next cell", json!({"action":"key","key":"Tab"}), any)
            .await;
    }
}

/// The Save As dialog: the name, the file type from the list, Save, and "Use Word 2007-365!" on the question.
async fn save_as_docx(e: &mut Eval) {
    let name = e.dir.join("report.docx").display().to_string();
    e.wait_for("wait for the dialog", "File Chooser|「Save as」", 15)
        .await;
    // the type decides the format (and the extension it adds): the first letters land on "Word 2007 Template", one up is .docx
    e.step(
        "go to the file type",
        json!({"action":"key","key":"alt+t"}),
        any,
    )
    .await;
    e.step(
        "pick Word 2007-365",
        json!({"action":"type","text":"Word 2007"}),
        any,
    )
    .await;
    e.step("one up", json!({"action":"key","key":"Up"}), any)
        .await;
    e.step("look at the type", json!({"action":"screenshot"}), any)
        .await;
    e.step(
        "go to the name field",
        json!({"action":"key","key":"alt+n"}),
        any,
    )
    .await;
    e.step(
        "select the name",
        json!({"action":"key","key":"ctrl+a"}),
        any,
    )
    .await;
    e.step("the path", json!({"action":"type","text":name}), any)
        .await;
    e.step("Save", json!({"action":"key","key":"Return"}), any)
        .await;
    pause(1500).await;
    // LibreOffice's "Non-standard file format" question is switched off in the evaluation's own profile (the harness):
    // cua-driver lists nothing of that dialog, it sits wherever the window is, and its buttons have no key of their own
    e.step("look after Save", json!({"action":"screenshot"}), any)
        .await;
}

/// The text inside a docx (a zip with `word/document.xml`).
fn docx_text(file: &Path) -> Option<String> {
    let bytes = std::fs::read(file).ok()?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    let mut xml = String::new();
    let mut entry = zip.by_name("word/document.xml").ok()?;
    std::io::Read::read_to_string(&mut entry, &mut xml).ok()?;
    Some(xml)
}

/// Three numbers and a SUM in Calc.
pub async fn calc(e: &mut Eval) {
    let file = e.dir.join("sums.fods");
    let _ = std::fs::write(&file, blank_sheet());
    open(e, "localc", &file, "LibreOffice Calc").await;
    for n in ["10", "20", "30"] {
        e.step("type a number", json!({"action":"type","text":n}), any)
            .await;
        e.step("next row", json!({"action":"key","key":"Return"}), any)
            .await;
    }
    e.step(
        "type the sum",
        json!({"action":"type","text":"=SUM(A1:A3)"}),
        any,
    )
    .await;
    e.step("enter", json!({"action":"key","key":"Return"}), any)
        .await;
    e.step("save", json!({"action":"key","key":"ctrl+s"}), any)
        .await;
    pause(1500).await;
    let saved = std::fs::read_to_string(&file).unwrap_or_default();
    let ok = saved.contains("office:value=\"60\"");
    e.step("look at the sheet", json!({"action":"screenshot"}), any)
        .await;
    e.mark_last(ok, &format!("the file holds 60 as the sum: {ok}"));
    quit(e).await;
}
