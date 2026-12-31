//! Whether an answer hands the work back or puts it off ("I'll stop here", "please run …"): only its last
//! paragraph is read, as in grok-build's stop detector. While a goal is open such an answer is not the end.

use crate::goal_words::{BAIL_THEN, BAIL_WAIT, BAIL_ZH};

/// English beginnings of a line that hands the work back.
const BAIL_EN: &[&str] = &[
    "i can't proceed",
    "i cannot proceed",
    "i can't continue",
    "i cannot continue",
    "i'm unable to",
    "i am unable to",
    "i'm giving up",
    "giving up",
    "stopping here",
    "i'll stop here",
    "i will stop here",
    "paused here",
    "please run",
    "please provide",
    "please install",
    "please do",
    "over to you",
    "let me know when",
    "i'll continue later",
    "i'll check back",
];

/// The last paragraph with words in it (paragraphs are split by an empty line).
pub(crate) fn last_paragraph(text: &str) -> &str {
    text.split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .last()
        .unwrap_or_default()
}

/// 「wait for you … then …」: waiting for the person before going on.
fn waits_for_person(p: &str) -> bool {
    BAIL_WAIT
        .iter()
        .filter_map(|w| p.find(w).map(|i| i + w.len()))
        .any(|i| p.get(i..).is_some_and(|rest| rest.contains(BAIL_THEN)))
}

/// Whether `text` ends by handing the work back to the person or putting it off.
pub(crate) fn bails(text: &str) -> bool {
    let p = last_paragraph(text);
    if BAIL_ZH.iter().any(|w| p.contains(w)) || waits_for_person(p) {
        return true;
    }
    p.lines().any(|l| {
        let l = l.trim().trim_start_matches(['-', '*', ' ']).to_lowercase();
        BAIL_EN.iter().any(|w| l.starts_with(w))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_that_hand_the_work_back_are_found_in_the_last_paragraph() {
        let bail = [
            "改好了首頁。\n\n先到這裡，剩下的明天再說。",
            "登入頁打不開。\n\n請你幫我看一下帳號。",
            "麻煩你把檔案傳給我。",
            "等你確認之後我再繼續。",
            "我沒辦法打開那個網站。",
            "這部分交給你處理。",
            "I can't proceed without the key.",
            "Done with step 1.\n\nStopping here for now.",
            "- Please run `make test` and tell me.",
        ];
        for t in bail {
            assert!(bails(t), "should be a bail: {t}");
        }
        let fine = [
            "兩邊都改好了，截圖在上面。",
            "先到這裡看了首頁。\n\n接著改標題，已經存好並確認過。",
            "等它跑完，我再把表格整理好了附上連結。",
            "The page now shows the new title.",
            "",
        ];
        for t in fine {
            assert!(!bails(t), "should not be a bail: {t}");
        }
    }
}
