//! Everything the memory tools say to the model (descriptions and results) and the marks kept in notes.

use anybot_tools::Note;

/// The mark a section starts with (after its heading) once it is no longer true (FR-mem-5).
pub const STALE_MARK: &str = "（以前）";

pub const RECALL: &str = "搜尋記憶（筆記與日誌，最多 12 段）。";
pub const RECALL_NOTES: &[Note] = &[
    Note::plain("標「（以前）」的已過時；引用舊紀錄前先確認。"),
    Note::with(
        &["activity_search"],
        "查原話設 conversation: true，或用 activity_search。",
    ),
];
pub const REMEMBER: &str = "存一筆記憶（同標題附加，無則新建）。";
pub const REMEMBER_NOTES: &[Note] = &[Note::plain(
    "一人／專案／主題一篇；只存長期簡短事實（偏好、決定、現況），更新舊資訊用 mode: replace。",
)];
pub const UPDATE_NOTE: &str = "以段落編號改寫記憶或標為過時。";
pub const UPDATE_NOTE_NOTES: &[Note] = &[Note::plain(
    "只給 text 覆寫；只給 stale: true 標「（以前）」；兩者都給則舊段標過時並接上新段。",
)];
pub const FORGET: &str = "忘掉一篇筆記或一段記憶（只能用編號）。";
pub const FORGET_NOTES: &[Note] = &[];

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

/// The line above a section: its note, numbers, date and age.
pub fn chunk_head(
    note: i64,
    title: &str,
    chunk: i64,
    when: &str,
    age: &str,
    stale: bool,
) -> String {
    let mark = if stale { STALE_MARK } else { "" };
    format!("〔{title}〕筆記 {note}・段落 {chunk}・{when}（{age}）{mark}")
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
    let head = chunk_head(note, title, chunk, when, age, stale);
    format!("{head}\n{text}")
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

/// Most titles named in [`always_left`].
const LEFT_NAMED: usize = 10;

/// Said under the notes of every turn when some did not fit.
pub fn always_left(titles: &[&str]) -> String {
    let named: Vec<String> = titles
        .iter()
        .take(LEFT_NAMED)
        .map(|t| format!("〔{t}〕"))
        .collect();
    let more = if titles.len() > LEFT_NAMED { "等" } else { "" };
    format!(
        "（還有 {} 篇放不下，要用時用 recall 找：{}{more}）",
        titles.len(),
        named.join("、")
    )
}

/// Author written on versions the background work makes (FR-mem-26).
pub const CURATE_AUTHOR: &str = "curate";

pub const CURATE_SYSTEM: &str = "你負責整理一個 Bot 的長期記憶。下面是剛結束的一段對話，以及記憶裡可能相關的段落（每段有編號）。\n\
只記以後還用得到、而且是事實的內容：人的偏好和資料、決定、專案的狀態、約定。寒暄、一次性的問題、猜測都不記。\n\
只回一個 JSON 陣列，沒有要記的就回 []。每一項是下列其中一種：\n\
{\"op\":\"add\",\"title\":\"筆記標題（一個人、專案或主題）\",\"content\":\"要記的內容\",\"kind\":\"person|project|topic\"}\n\
{\"op\":\"update\",\"chunk\":段落編號,\"text\":\"改寫後的整段內容\"}\n\
{\"op\":\"stale\",\"chunk\":段落編號}\n\
已經記過的不要重複記；內容有變就用 update，不再成立就用 stale。內容用繁體中文，要連到別的筆記就寫 [[標題]]。\n\
密碼、金鑰這類秘密的值一律不記。\n\
這幾種東西各有各的去處，不要寫進記憶：\n\
· 事實（電話、偏好、決定）才記進記憶。\n\
· 「一定要／一定不」（一律繁體、不用 emoji、回答要附出處）而且寫得出條件的：不要記，改回\n\
{\"op\":\"rule\",\"when\":\"simplified|emoji|contains|pattern|length|no_source|model\",\"value\":\"積木的值\",\"do\":\"fix|retry|ask|flag\",\"replace\":\"fix 換成什麼（可省略）\",\"why\":\"一句話：他說了什麼\",\"example\":\"那則錯的回答原文\",\"explicit\":他是不是明講「以後一律／不要再」}\n\
一次性的要求不算；同一個根因用同樣的 when、value、do 寫。\n\
· 做事的手法（怎麼在某個網站或程式上做某件事、踩過的坑、使用者糾正的步驟）：不要記，做完的事會另外回頭看、存成技能。\n\
· 動作的安全（能不能刪、寄、付款）：不要記，也不用處理，那是權限閘的事。";

pub fn curate_input(conversation: &str, related: &str) -> String {
    let near = if related.is_empty() {
        "（沒有）"
    } else {
        related
    };
    format!("記憶裡相關的段落：\n{near}\n\n剛結束的對話：\n{conversation}")
}

pub fn curate_related(note: i64, title: &str, chunk: i64, text: &str) -> String {
    format!("〔{title}〕筆記 {note}・段落 {chunk}\n{text}")
}

pub fn curate_user(text: &str) -> String {
    format!("使用者：{text}")
}

pub fn curate_bot(text: &str) -> String {
    format!("Bot：{text}")
}

pub fn curate_notes(text: &str) -> String {
    format!("工作筆記：{text}")
}

pub fn curate_tool_done(name: &str, text: &str) -> String {
    format!("工具（{name}）：{text}")
}

pub fn curate_tool_failed(name: &str, text: &str) -> String {
    format!("工具（{name} 失敗）：{text}")
}

pub fn curate_with_evidence(conversation: &str, evidence: &str) -> String {
    if evidence.trim().is_empty() {
        return conversation.to_owned();
    }
    format!(
        "{conversation}\n\n【本段工作筆記與關鍵工具結果（僅供查證事實，不記一次性細節）】\n{evidence}"
    )
}

pub const JOURNAL_SYSTEM: &str = "你替一個 Bot 寫當天的日誌。下面是這一天新增的對話（使用者和 Bot 說的話），以及當天記進記憶的筆記。\n\
用繁體中文、Markdown 條列寫三件事：做了什麼、決定了什麼、連到哪些筆記（寫成 [[筆記標題]]）。\n\
只寫對話裡有的，不要猜。直接回日誌內容，不要加開場白。";

pub fn journal_input(day: &str, conversation: &str, touched: &[String]) -> String {
    let notes = if touched.is_empty() {
        "（沒有）".to_owned()
    } else {
        touched.join("、")
    };
    format!("日期：{day}\n當天記進記憶的筆記：{notes}\n\n對話：\n{conversation}")
}

pub fn journal_title(day: &str) -> String {
    format!("日誌 {day}")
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
