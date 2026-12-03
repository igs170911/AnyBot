//! Everything the memory tools say to the model (descriptions and results) and the marks kept in notes.

use anybot_tools::Note;

/// The mark a section starts with (after its heading) once it is no longer true (FR-mem-5).
pub const STALE_MARK: &str = "（以前）";

pub const RECALL: &str = "在記憶裡找：筆記和每日日誌，最多回 12 段。";
pub const RECALL_NOTES: &[Note] = &[
    Note::plain("每段附筆記標題、筆記編號和段落編號、日期和出處；標「（以前）」的是已經過時的。"),
    Note::plain("標著多久以前的段落，用之前先確認現在還對不對。"),
    Note::with(
        &["activity_search"],
        "要找原話或做過的事，設 conversation: true 一起查原始對話，或直接用 activity_search。",
    ),
];
pub const REMEMBER: &str = "記一件事：寫進一篇筆記（標題相同就加在那一篇後面，沒有就新建）。";
pub const REMEMBER_NOTES: &[Note] = &[
    Note::plain(
        "一個人、一個專案、一個主題一篇筆記；內文用 Markdown，要連到別的筆記就寫 [[標題]]。",
    ),
    Note::plain("kind 是 person（人）、project（專案）、topic（主題）或 journal（日誌）。"),
    Note::plain(
        "要記的跟現有內容很像時不會直接存，會回報很像的段落：要改寫它用 mode: \"replace\"，另外存用 mode: \"add\"。",
    ),
    Note::plain("密碼、金鑰這類秘密的值不會被記下，請存到秘密裡。"),
];
pub const UPDATE_NOTE: &str = "改寫一段記憶，或把它標成過時（用段落編號）。";
pub const UPDATE_NOTE_NOTES: &[Note] = &[
    Note::plain(
        "只給 text：換成新內容，舊的進版本歷史；只給 stale: true：這一段標成「（以前）」，搜尋分數會降低。",
    ),
    Note::plain(
        "同時給 text 和 stale: true：舊的那段留著並標成「（以前）」，新內容接在後面（例如電話換了）。",
    ),
];
pub const FORGET: &str = "忘掉一篇筆記或一段記憶（只能用編號）。";
pub const FORGET_NOTES: &[Note] = &[Note::plain(
    "整篇筆記放進「最近刪除」，30 天內可以在記憶頁還原；只忘一段時，舊內容留在版本歷史。",
)];

pub const NOTHING_FOUND: &str = "記憶裡沒有找到相關的內容。";

pub fn secret_refused() -> String {
    "這是秘密的值，沒有存。請把它存到秘密裡，記憶裡只寫那個秘密叫什麼。".to_owned()
}

pub fn need(what: &str) -> String {
    format!("缺少 {what}。")
}

pub fn no_such_note(id: i64) -> String {
    format!("沒有編號 {id} 的筆記。")
}

pub fn no_such_chunk(id: i64) -> String {
    format!("沒有編號 {id} 的段落。")
}

pub fn bad_kind(kind: &str) -> String {
    format!("種類 {kind} 不對，要用 person、project、topic 或 journal。")
}

pub fn too_long() -> String {
    "內容太長，請分成幾篇或幾次記。".to_owned()
}

/// One section as the model reads it.
pub fn chunk_line(
    note: i64,
    title: &str,
    chunk: i64,
    when: &str,
    age: &str,
    stale: bool,
    text: &str,
) -> String {
    let mark = if stale { STALE_MARK } else { "" };
    format!("〔{title}〕筆記 {note}・段落 {chunk}・{when}（{age}）{mark}\n{text}")
}

pub fn age(days: i64) -> String {
    match days {
        d if d <= 0 => "今天".to_owned(),
        d => format!("{d} 天前"),
    }
}

pub fn similar_found(note: i64, title: &str, chunk: i64, text: &str) -> String {
    format!(
        "筆記〔{title}〕（編號 {note}）已經有很像的一段（段落 {chunk}）：\n{text}\n\
         還沒有存。要取代它請再叫一次 remember 並設 mode: \"replace\"，另外存請設 mode: \"add\"。"
    )
}

pub fn saved(note: i64, title: &str, chunks: usize, new: bool) -> String {
    let what = if new { "新建了" } else { "更新了" };
    format!("{what}筆記〔{title}〕（編號 {note}），現在有 {chunks} 段。")
}

pub fn updated(chunk: i64, note: i64) -> String {
    format!("改好了，筆記 {note} 的段落現在是 {chunk}。")
}

pub fn marked_stale(chunk: i64) -> String {
    format!("段落 {chunk} 標成過時了。")
}

pub fn forgot_note(id: i64, title: &str) -> String {
    format!("筆記〔{title}〕（編號 {id}）放進最近刪除了，30 天內可以還原。")
}

pub fn forgot_chunk(id: i64) -> String {
    format!("段落 {id} 忘掉了，舊的內容還在版本歷史裡。")
}

pub fn conversation_header() -> &'static str {
    "原始對話："
}

pub fn sources_line(seqs: &[i64]) -> String {
    let list: Vec<String> = seqs.iter().map(|s| format!("#{s}")).collect();
    format!("出處：訊息 {}", list.join("、"))
}

pub fn task_line(id: i64, when: &str, text: &str) -> String {
    let short: String = text.chars().take(120).collect();
    format!("任務 {id}（{when}）：{short}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chunk_line_names_the_note_the_number_the_date_and_how_old_it_is() {
        let l = chunk_line(3, "王小明", 12, "2026-12-03", &age(9), true, "電話 0912");
        assert!(l.starts_with("〔王小明〕筆記 3・段落 12・2026-12-03（9 天前）（以前）"));
        assert_eq!(age(0), "今天");
        assert!(!chunk_line(3, "t", 1, "d", "今天", false, "x").contains(STALE_MARK));
    }

    #[test]
    fn the_similar_report_tells_the_bot_how_to_choose() {
        let r = similar_found(3, "t", 12, "x");
        assert!(r.contains("replace") && r.contains("add") && r.contains("段落 12"));
    }
}
