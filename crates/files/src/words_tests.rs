//! Tests of the words the file tools say: their wording rules, numbers and the notes' tool names.

use std::collections::HashSet;

use super::*;
use crate::Files;
use crate::tests::rig::rig;

#[test]
fn a_missing_path_without_look_alikes_only_explains_the_work_folder() {
    let t = not_found("a.txt", &[], "/work");
    assert_eq!(
        t,
        "找不到 a.txt。相對路徑從工作資料夾 /work 算起；不確定時先列出資料夾看看。"
    );
}

#[test]
fn one_look_alike_is_offered_and_several_are_listed() {
    let one = not_found("a", &["b".into()], "/w");
    assert!(
        one.contains("你是不是要找 b？") && !one.contains("其他相近的"),
        "{one}"
    );
    let many = not_found("a", &["b".into(), "c".into(), "d".into()], "/w");
    assert!(
        many.contains("你是不是要找 b？其他相近的：c、d。"),
        "{many}"
    );
}

#[test]
fn reading_on_starts_after_the_last_line_shown() {
    assert!(more_lines(100, 1, 50).contains("共 100 行，顯示第 1～50 行；要接著讀用 offset=51"));
}

#[test]
fn a_text_that_was_not_found_names_the_nearest_line_when_there_is_one() {
    assert!(!text_not_found(None).contains("最接近"));
    assert!(text_not_found(Some((12, "let x = 1;"))).ends_with("最接近的是第 12 行：let x = 1;"));
}

#[test]
fn many_matches_list_at_most_five_lines_and_then_dots() {
    assert!(many_found(3, &[1, 2, 3]).contains("第 1、2、3 行）"));
    let t = many_found(7, &[1, 2, 3, 4, 5, 6, 7]);
    assert!(t.contains("出現了 7 次（第 1、2、3、4、5… 行）"), "{t}");
}

#[test]
fn an_edit_mentions_places_only_when_there_were_several() {
    assert_eq!(
        edited("f", 1, 2, 1, "x"),
        "已改 f（+1 −2）。改完的樣子：\nx"
    );
    assert!(edited("f", 1, 2, 3, "x").contains("（+1 −2，換了 3 處）"));
    assert_eq!(created("f", 4), "已新建 f（4 行）");
    assert_eq!(overwritten("f", 1, 2), "已覆寫 f（+1 −2）");
}

#[test]
fn the_background_messages_carry_the_numbers_to_use() {
    let m = moved_to_background(3, 30);
    assert!(
        m.contains("#3") && m.contains("30 秒") && m.contains("編號 3"),
        "{m}"
    );
    assert!(timed_out_full(30, 8).ends_with(&background_full(8)));
    assert!(terminal_opened(2).contains("#2") && terminal_opened(2).contains("編號 2"));
    assert_eq!(job_line(4, STATE_DONE, "ls"), "#4 已結束  ls");
}

#[test]
fn a_cut_notice_points_to_the_stored_output_with_its_offset() {
    let t = cut_notice(500, 21000, 1_000_000_007, 9000);
    assert!(t.contains("省略了 500 字") && t.contains("全部 21000 字"));
    assert!(
        t.contains("#1000000007") && t.contains("id=1000000007、offset=9000"),
        "{t}"
    );
    assert!(cut_notice_unsaved(5).contains("省略 5 字"));
    assert_eq!(
        result_more(10, 20000),
        "\n（還有 10 字，用 offset: 20000 繼續讀）"
    );
}

#[test]
fn tasks_are_described_with_counts_and_tokens() {
    assert_eq!(
        task_line(7, "2026-01-01", "done", "fix"),
        "任務 #7  2026-01-01  done  「fix」"
    );
    assert_eq!(
        task_counts(1, 2, 3, 4, 5, 600),
        "  看了 1、改了 2、執行了 3、送出了 4；失敗 5 步；用了 600 個 token"
    );
}

#[test]
fn small_messages_fill_their_blanks() {
    assert_eq!(too_big(12, 10), "太大了（12 MB），最多讀 10 MB");
    assert_eq!(finished_with(1, 2), "（#1 已結束，結束代碼 2）");
    assert_eq!(exit_code(-1), "結束代碼 -1");
    assert_eq!(sent("a.txt", "5 B"), "已放進聊天：a.txt（5 B）");
    assert!(bad_action("x").ends_with("不是 x"));
    assert_eq!(result_not_found(9), "找不到編號 #9 的結果");
    assert!(kills_anybot("pkill anybot").contains("「pkill anybot」"));
}

#[tokio::test]
async fn every_note_names_only_tools_that_exist_and_has_text() {
    let r = rig("words-notes").await;
    let names: HashSet<String> = Files::new(r.vault.clone())
        .tools()
        .iter()
        .map(|t| t.name().to_owned())
        .collect();
    let notes = [
        READ_FILE_NOTES,
        EDIT_FILE_NOTES,
        LIST_DIR_NOTES,
        SEARCH_NOTES,
        SHELL_NOTES,
        TERMINAL_NOTES,
        SEND_FILE_NOTES,
        ACTIVITY_SEARCH_NOTES,
        VAULT_LIST_NOTES,
        READ_RESULT_NOTES,
    ];
    for list in notes {
        assert!(!list.is_empty());
        for n in list {
            assert!(!n.text.trim().is_empty());
            for need in n.needs {
                assert!(
                    names.contains(*need),
                    "note names a tool that is not there: {need}"
                );
            }
        }
    }
}
