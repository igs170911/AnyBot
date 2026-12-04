//! The documents a Bot writes go through the reply rules too (09-2 FR-rule-13): Markdown, plain
//! text and Word files are fixed (an answer in Simplified Chinese becomes Traditional in the
//! file as well); code files and everything else are not touched.

use std::io::{Cursor, Read, Write};
use std::path::Path;

use anybot_core::{Ctx, TextRule, apply};
use anybot_store::{Db, engine_rule};
use anybot_tools::ToolContext;

#[cfg(test)]
mod tests;

/// The reply rules that fix, and the user's last message (a wish for Simplified Chinese stops them).
pub(crate) struct Fixer {
    rules: Vec<TextRule>,
    user: String,
}

impl Fixer {
    /// The rules in force for the Bot of this call.
    pub(crate) async fn load(ctx: &ToolContext) -> Self {
        Self::of(&ctx.db, ctx.bot_id, ctx.thread_id).await
    }

    async fn of(db: &Db, bot: i64, thread: i64) -> Self {
        let rules = db
            .gate_text_rules(bot)
            .await
            .unwrap_or_default()
            .iter()
            .filter(|r| r.hook.phase == "reply" && r.hook.how == "fix")
            .map(engine_rule)
            .collect();
        let user = db
            .last_user_text(thread)
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        Self { rules, user }
    }

    /// `text` as the rules make it.
    pub(crate) fn text(&self, text: &str) -> String {
        if self.rules.is_empty() {
            return text.to_owned();
        }
        let ctx = Ctx {
            user: &self.user,
            unverified: false,
        };
        apply(&self.rules, "reply", text, &ctx).text
    }

    /// Whether any rule could change something.
    fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }
}

fn extension(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// Markdown and plain text: what an editing tool writes is fixed.
pub(crate) fn is_text_document(path: &Path) -> bool {
    matches!(extension(path).as_str(), "md" | "markdown" | "txt" | "text")
}

/// Whether `path` is a Word document.
pub(crate) fn is_word(path: &Path) -> bool {
    extension(path) == "docx"
}

/// `xml` with `f` applied to the text of every `<w:t>` run.
fn map_runs(xml: &str, f: &dyn Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(i) = rest.find("<w:t") {
        let after = &rest[i + 4..];
        // `<w:t>` or `<w:t xml:space=…>`, not `<w:tab/>` or `<w:tbl>`
        let is_run = after.starts_with('>') || after.starts_with(' ');
        let open_end = after.find('>');
        let (Some(end), true) = (open_end, is_run) else {
            out.push_str(&rest[..i + 4]);
            rest = after;
            continue;
        };
        let body_from = i + 4 + end + 1;
        let Some(close) = rest[body_from..].find("</w:t>") else {
            break;
        };
        out.push_str(&rest[..body_from]);
        out.push_str(&f(&rest[body_from..body_from + close]));
        rest = &rest[body_from + close..];
    }
    out.push_str(rest);
    out
}

fn is_word_part(name: &str) -> bool {
    name == "word/document.xml"
        || name == "word/footnotes.xml"
        || name == "word/endnotes.xml"
        || (name.starts_with("word/header") && name.ends_with(".xml"))
        || (name.starts_with("word/footer") && name.ends_with(".xml"))
}

/// The Word file with its text fixed; `None` when nothing changed or it is not a Word file.
pub(crate) fn fix_word(bytes: &[u8], fixer: &Fixer) -> Option<Vec<u8>> {
    if fixer.is_empty() {
        return None;
    }
    let mut zin = ::zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    let mut zout = ::zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = ::zip::write::SimpleFileOptions::default()
        .compression_method(::zip::CompressionMethod::Deflated);
    let mut changed = false;
    for i in 0..zin.len() {
        let mut f = zin.by_index(i).ok()?;
        let name = f.name().ok()?.into_owned();
        if f.is_dir() {
            zout.add_directory(name, opt).ok()?;
            continue;
        }
        let mut data = Vec::new();
        f.read_to_end(&mut data).ok()?;
        if is_word_part(&name)
            && let Ok(xml) = std::str::from_utf8(&data)
        {
            let new = map_runs(xml, &|t| fixer.text(t));
            changed |= new != xml;
            data = new.into_bytes();
        }
        zout.start_file(name, opt).ok()?;
        zout.write_all(&data).ok()?;
    }
    let out = zout.finish().ok()?.into_inner();
    changed.then_some(out)
}

/// Fix a document the Bot is about to hand over, if it is one of the kinds above and lies in
/// the Bot's own work folder (a file of the user's is not touched). Best effort: a file that
/// cannot be read or written is left as it is.
pub(crate) async fn fix_file(ctx: &ToolContext, work: &Path, path: &Path) {
    if !path.starts_with(work) || !(is_text_document(path) || is_word(path)) {
        return;
    }
    let fixer = Fixer::load(ctx).await;
    if fixer.is_empty() {
        return;
    }
    let Ok(bytes) = tokio::fs::read(path).await else {
        return;
    };
    let new = if is_word(path) {
        fix_word(&bytes, &fixer)
    } else {
        let text = String::from_utf8_lossy(&bytes);
        let fixed = fixer.text(&text);
        (fixed != text).then(|| fixed.into_bytes())
    };
    if let Some(new) = new {
        let _ = tokio::fs::write(path, new).await;
    }
}
