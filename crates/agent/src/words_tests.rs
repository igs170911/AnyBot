//! Tests of the words written for the model.

use super::*;

#[test]
fn durations_read_in_seconds_then_whole_minutes() {
    assert!(job_ended(3, 0, 59, "x", "").contains("花了 59 秒"));
    assert!(job_ended(3, 0, 61, "x", "").contains("花了 2 分鐘"));
    let with_tail = job_ended(3, 0, 12, "x", "saved /tmp/a.wav");
    assert!(with_tail.contains("最後輸出：\nsaved /tmp/a.wav"));
}

#[test]
fn refusals_for_the_model_are_machine_readable() {
    assert!(several_args(3).contains("\"count\":3"));
    let bad = invalid_arguments("lines", "integer");
    assert!(bad.contains("\"field\":\"lines\"") && bad.contains("\"expected\":\"integer\""));
}

#[test]
fn what_is_switched_off_is_named_with_the_way_to_open_it() {
    assert_eq!(switched_off_section(&[], 5), "");
    let t = switched_off_section(&["files", "screen"], 5);
    assert!(t.contains("檔案與指令、螢幕") && t.contains("(#/manage/bot/5/can)"));
    assert!(!t.contains("瀏覽器"));
}

#[test]
fn running_commands_are_listed_by_number() {
    let t = jobs_running(&[(1, "a".into()), (4, "b c".into())]);
    assert!(t.contains("#1 a、#4 b c"));
}
