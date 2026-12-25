//! Tests of the change from simplified to traditional Chinese.

use proptest::prelude::*;

use super::*;

#[test]
fn simplified_becomes_traditional_and_traditional_stays() {
    assert_eq!(to_traditional("开放中文转换"), "開放中文轉換");
    assert!(has_simplified("联系电话"));
    assert!(!has_simplified("聯繫電話 hello"));
    assert_eq!(
        to_taiwan(&to_taiwan("软件")),
        to_taiwan("软件"),
        "twice is the same"
    );
    assert_eq!(to_taiwan("软件"), "軟體");
}

#[test]
fn a_test_that_passed_still_passed() {
    for (said, kept) in [
        ("測試 1 個通過。", "測試 1 個通過。"),
        ("测试全部通过", "測試全部通過"),
        ("cargo test 通過了", "cargo test 通過了"),
        ("通過測試的軟件", "通過測試的軟體"),
        ("沒有通過 3 個", "沒有通過 3 個"),
        ("通过这个软件处理", "透過這個軟體處理"),
    ] {
        assert_eq!(to_taiwan(said), kept);
    }
}

proptest! {
    #[test]
    fn converting_twice_is_the_same(parts in prop::collection::vec(prop_oneof![
        Just("通過"), Just("通过"), Just("测试"), Just("软件"), Just("了"), Just("。"), Just(" "), Just("個"), Just("a"), Just("我"),
    ], 0..8)) {
        let once = to_taiwan(&parts.concat());
        prop_assert_eq!(to_taiwan(&once), once);
    }
}
