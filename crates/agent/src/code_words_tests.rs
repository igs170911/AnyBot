//! What the model is told about code says what it must, and no more than fits.

use super::*;

#[test]
fn a_helper_is_told_whether_it_may_change_files() {
    let (look, work) = (
        helper_asked("找 save", false),
        helper_asked("改 save", true),
    );
    assert!(look.starts_with("找 save\n") && look.contains("不能改檔案"));
    assert!(work.starts_with("改 save\n") && !work.contains("不能改檔案"));
}

#[test]
fn long_lists_are_cut_and_counted() {
    let files: Vec<String> = (0..100).map(|i| format!("f{i}.rs")).collect();
    let said = helper_brought(&files);
    assert!(said.contains("100 個檔案") && said.contains("f29.rs…"));
    assert!(!said.contains("f30.rs"));
    assert!(!helper_brought(&[]).contains("已經放進"));
    let errors = type_errors_of("tsc", &["a.ts:1 x".into()], &[], 3);
    assert!(errors.contains("- a.ts:1 x") && errors.contains("還有 3 個"));
    assert!(!errors.contains("其他檔案"));
}
